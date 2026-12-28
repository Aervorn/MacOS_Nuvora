//! Opérations sur le contenu d'un canvas, sans interface (porté de `DocumentOps.swift`).

use std::collections::{HashMap, HashSet};

use crate::geometry::{Point, Rect, Size};
use crate::ids::{Id, Timestamp};
use crate::model::{CanvasDocument, CanvasItem, Connection, ItemKind, LinkDirection, CONTAINER_HEADER_HEIGHT};

/// Ordre d'affichage : conteneurs (du plus extérieur au plus intérieur) puis les autres éléments.
#[derive(Clone, Debug, Default)]
pub struct RenderOrder {
    pub containers: Vec<CanvasItem>,
    pub items: Vec<CanvasItem>,
}

impl CanvasDocument {
    // ── Recherche ────────────────────────────────────────────────────────────

    pub fn index_of(&self, id: Id) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    pub fn item(&self, id: Id) -> Option<&CanvasItem> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: Id) -> Option<&mut CanvasItem> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Dictionnaire id → position dans `items`
    pub fn index_by_id(&self) -> HashMap<Id, usize> {
        self.items.iter().enumerate().map(|(i, item)| (item.id, i)).collect()
    }

    /// Enfants directs d'un conteneur
    pub fn children(&self, id: Id) -> Vec<&CanvasItem> {
        self.items.iter().filter(|i| i.parent_id == Some(id)).collect()
    }

    /// Tous les éléments contenus, à toutes les profondeurs
    pub fn descendants(&self, id: Id) -> HashSet<Id> {
        let mut by_parent: HashMap<Id, Vec<Id>> = HashMap::new();
        for item in &self.items {
            if let Some(parent) = item.parent_id {
                by_parent.entry(parent).or_default().push(item.id);
            }
        }
        let mut result = HashSet::new();
        let mut queue = vec![id];
        while let Some(current) = queue.pop() {
            for &child in by_parent.get(&current).map(Vec::as_slice).unwrap_or(&[]) {
                if !result.contains(&child) && child != id {
                    result.insert(child);
                    queue.push(child);
                }
            }
        }
        result
    }

    /// Conteneurs qui englobent l'élément, du plus proche au plus lointain (protégé contre les boucles)
    pub fn ancestors(&self, id: Id) -> Vec<Id> {
        let lookup = self.index_by_id();
        let parent_of = |x: Id| lookup.get(&x).and_then(|&i| self.items[i].parent_id);
        let mut result = Vec::new();
        let mut current = parent_of(id);
        while let Some(parent) = current {
            if result.contains(&parent) || parent == id {
                break;
            }
            result.push(parent);
            current = parent_of(parent);
        }
        result
    }

    pub fn depth(&self, id: Id) -> usize {
        self.ancestors(id).len()
    }

    /// Éléments masqués parce qu'un de leurs conteneurs est réduit
    pub fn hidden_ids(&self) -> HashSet<Id> {
        let mut hidden = HashSet::new();
        for item in self.items.iter().filter(|i| i.is_container() && i.collapsed) {
            hidden.extend(self.descendants(item.id));
        }
        hidden
    }

    /// Élément affiché à la place d'un élément masqué : son conteneur réduit le plus extérieur.
    pub fn visible_endpoint(&self, id: Id, hidden: &HashSet<Id>) -> Id {
        if !hidden.contains(&id) {
            return id;
        }
        self.ancestors(id).into_iter().rev().find(|a| !hidden.contains(a)).unwrap_or(id)
    }

    /// Ordre d'affichage : les conteneurs d'abord (du plus extérieur au plus intérieur), puis les autres.
    pub fn render_order(&self, hidden: &HashSet<Id>) -> RenderOrder {
        let visible: Vec<&CanvasItem> = self.items.iter().filter(|i| !hidden.contains(&i.id)).collect();
        let mut ranked: Vec<(&CanvasItem, usize)> =
            visible.iter().filter(|i| i.is_container()).map(|c| (*c, self.depth(c.id))).collect();
        ranked.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.z_index.total_cmp(&b.0.z_index)));
        let mut others: Vec<&CanvasItem> = visible.into_iter().filter(|i| !i.is_container()).collect();
        // Les surligneurs restent au-dessus de tout, entre eux dans leur ordre
        others.sort_by(|a, b| a.is_highlight().cmp(&b.is_highlight()).then(a.z_index.total_cmp(&b.z_index)));
        RenderOrder {
            containers: ranked.into_iter().map(|(i, _)| i.clone()).collect(),
            items: others.into_iter().cloned().collect(),
        }
    }

    pub fn max_z(&self) -> f64 {
        self.items.iter().map(|i| i.z_index).reduce(f64::max).unwrap_or(0.0)
    }

    pub fn min_z(&self) -> f64 {
        self.items.iter().map(|i| i.z_index).reduce(f64::min).unwrap_or(0.0)
    }

    /// Rectangle qui englobe les éléments donnés (tous les éléments visibles si `None`)
    pub fn bounds(&self, ids: Option<&HashSet<Id>>) -> Option<Rect> {
        let hidden = self.hidden_ids();
        self.items
            .iter()
            .filter(|i| match ids {
                Some(ids) => ids.contains(&i.id),
                None => !hidden.contains(&i.id),
            })
            .map(|i| i.frame)
            .reduce(|a, b| a.union(&b))
    }

    // ── Conteneurs ───────────────────────────────────────────────────────────

    /// Conteneur le plus intérieur (développé, visible) qui contient le point, hors exclusions.
    /// À profondeur égale, le plus petit l'emporte ; à égalité parfaite, le premier dans `items`.
    pub fn innermost_container(&self, point: Point, excluded: &HashSet<Id>, hidden: &HashSet<Id>) -> Option<Id> {
        let mut best: Option<(&CanvasItem, usize)> = None;
        for c in self.items.iter().filter(|c| {
            c.is_container()
                && !c.collapsed
                && !excluded.contains(&c.id)
                && !hidden.contains(&c.id)
                && c.frame.contains_point(point)
        }) {
            let depth = self.depth(c.id);
            // Comme `max(by:)` de Swift : on ne remplace que si strictement « plus grand »
            let better = match best {
                None => true,
                Some((b, bd)) => {
                    if bd != depth {
                        bd < depth
                    } else {
                        b.frame.width * b.frame.height > c.frame.width * c.frame.height
                    }
                }
            };
            if better {
                best = Some((c, depth));
            }
        }
        best.map(|(c, _)| c.id)
    }

    /// Range chaque élément donné dans le conteneur où se trouve son centre (ou le sort de tout conteneur).
    pub fn recompute_parents(&mut self, ids: &HashSet<Id>) {
        let hidden = self.hidden_ids();
        for &id in ids {
            let Some(i) = self.index_of(id) else { continue };
            if hidden.contains(&id) {
                continue;
            }
            let mut excluded = self.descendants(id);
            excluded.insert(id);
            let center = self.items[i].frame.center();
            self.items[i].parent_id = self.innermost_container(center, &excluded, &hidden);
        }
    }

    /// Après le redimensionnement d'un conteneur : il accueille les voisins qui sont maintenant dedans,
    /// et laisse sortir ceux qui n'y sont plus.
    pub fn refresh_membership(&mut self, id: Id) {
        let Some(container) = self.item(id).cloned() else { return };
        if !container.is_container() || container.collapsed {
            return;
        }
        let hidden = self.hidden_ids();
        let mut excluded = self.descendants(id);
        excluded.insert(id);
        excluded.extend(self.ancestors(id));
        let mut moving: HashSet<Id> = self
            .items
            .iter()
            .filter(|i| {
                !excluded.contains(&i.id)
                    && !hidden.contains(&i.id)
                    && i.parent_id == container.parent_id
                    && container.frame.contains_point(i.frame.center())
            })
            .map(|i| i.id)
            .collect();
        moving.extend(
            self.children(id).into_iter().filter(|c| !container.frame.contains_point(c.frame.center())).map(|c| c.id),
        );
        self.recompute_parents(&moving);
    }

    /// Agrandit les conteneurs qui englobent l'élément pour qu'il n'en déborde pas, en remontant jusqu'au
    /// conteneur le plus extérieur (Swift : marge de 16).
    pub fn grow_containers(&mut self, id: Id, padding: f64) {
        let mut current = id;
        for ancestor in self.ancestors(id) {
            let (Some(ci), Some(child)) = (self.index_of(ancestor), self.item(current).map(|c| c.frame)) else {
                break;
            };
            if self.items[ci].collapsed {
                break;
            }
            let container = self.items[ci].frame;
            let min_x = container.min_x().min(child.min_x() - padding);
            let min_y = container.min_y().min(child.min_y() - padding - CONTAINER_HEADER_HEIGHT);
            let max_x = container.max_x().max(child.max_x() + padding);
            let max_y = container.max_y().max(child.max_y() + padding);
            let grown = Rect::new(min_x, min_y, max_x - min_x, max_y - min_y);
            if grown == container {
                break;
            }
            self.items[ci].frame = grown;
            current = ancestor;
        }
    }

    /// Nombre de conteneurs
    pub fn container_count(&self) -> usize {
        self.items.iter().filter(|i| i.is_container()).count()
    }

    /// Nombre de cartes (tous les éléments sauf les conteneurs), affiché dans la barre latérale
    pub fn card_count(&self) -> usize {
        self.items.iter().filter(|i| !i.is_container() && !i.is_highlight()).count()
    }

    /// Tout le texte du canvas, pour la recherche : notes, titres, transcriptions, noms de fichiers,
    /// adresses et titres des liens web, libellés des liens.
    pub fn search_text(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        let mut tags: Vec<String> = Vec::new();
        for item in &self.items {
            parts.push(&item.text);
            // Étiquettes : trouvées par « essai » comme par « #essai »
            tags.extend(item.tags.iter().map(|t| format!("#{t}")));
            for value in [&item.transcript, &item.original_name, &item.url].into_iter().flatten() {
                parts.push(value);
            }
            if let Some(title) = item.preview.as_ref().and_then(|p| p.title.as_ref()) {
                parts.push(title);
            }
        }
        for link in &self.connections {
            if !link.label.is_empty() {
                parts.push(&link.label);
            }
        }
        parts.extend(tags.iter().map(String::as_str));
        parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
    }

    /// Réduit ou développe un conteneur. La position du contenu ne change pas.
    pub fn toggle_collapse(&mut self, id: Id) {
        let Some(i) = self.index_of(id) else { return };
        let item = &mut self.items[i];
        if !item.is_container() {
            return;
        }
        if item.collapsed {
            item.frame.height = item.expanded_height.unwrap_or(240.0).max(CONTAINER_HEADER_HEIGHT);
            item.collapsed = false;
        } else {
            item.expanded_height = Some(item.frame.height);
            item.frame.height = CONTAINER_HEADER_HEIGHT;
            item.collapsed = true;
        }
    }

    /// Crée un conteneur autour des éléments donnés (Swift : marge de 24). Renvoie son identifiant.
    pub fn group(&mut self, ids: &HashSet<Id>, title: &str, padding: f64) -> Option<Id> {
        let roots = self.top_level(ids);
        let bounds = self.bounds(Some(&roots))?;
        let parents: HashSet<Option<Id>> = roots.iter().filter_map(|&r| self.item(r)).map(|i| i.parent_id).collect();
        let all_inside = roots.iter().all(|&r| self.item(r).and_then(|i| i.parent_id).is_some());
        let common_parent = if parents.len() == 1 && all_inside { parents.into_iter().next().flatten() } else { None };
        let frame = Rect::new(
            bounds.min_x() - padding,
            bounds.min_y() - padding - CONTAINER_HEADER_HEIGHT,
            bounds.width + padding * 2.0,
            bounds.height + padding * 2.0 + CONTAINER_HEADER_HEIGHT,
        );
        let mut container = CanvasItem::new(ItemKind::Container, frame);
        container.parent_id = common_parent;
        container.z_index = self.max_z() + 1.0;
        container.text = title.to_string();
        let container_id = container.id;
        self.items.push(container);
        for item in self.items.iter_mut().filter(|i| roots.contains(&i.id)) {
            item.parent_id = Some(container_id);
        }
        Some(container_id)
    }

    /// Supprime un conteneur en gardant son contenu (ses liens disparaissent).
    pub fn ungroup(&mut self, id: Id) {
        let Some(container) = self.item(id).cloned() else { return };
        if !container.is_container() {
            return;
        }
        if container.collapsed {
            self.toggle_collapse(id);
        }
        for item in self.items.iter_mut().filter(|i| i.parent_id == Some(id)) {
            item.parent_id = container.parent_id;
        }
        self.items.retain(|i| i.id != id);
        self.connections.retain(|c| c.from != id && c.to != id);
    }

    /// Éléments de la liste qui ne sont pas déjà contenus dans un autre élément de la liste.
    pub fn top_level(&self, ids: &HashSet<Id>) -> HashSet<Id> {
        ids.iter().copied().filter(|&id| !self.ancestors(id).iter().any(|a| ids.contains(a))).collect()
    }

    // ── Modifications ────────────────────────────────────────────────────────

    /// Supprime des éléments, leur contenu et leurs liens.
    pub fn remove(&mut self, ids: &HashSet<Id>) {
        let mut all = ids.clone();
        for &id in ids {
            all.extend(self.descendants(id));
        }
        self.items.retain(|i| !all.contains(&i.id));
        self.connections.retain(|c| !all.contains(&c.from) && !all.contains(&c.to));
    }

    /// Duplique des éléments (avec leur contenu et les liens entre eux), décalés (Swift : 24 × 24). La copie d'un
    /// conteneur synchronisé ne l'est plus.
    /// Renvoie les nouveaux identifiants des éléments de premier niveau.
    pub fn duplicate(&mut self, ids: &HashSet<Id>, offset: Size) -> HashSet<Id> {
        let roots = self.top_level(ids);
        let mut all = roots.clone();
        for &id in &roots {
            all.extend(self.descendants(id));
        }
        let mapping: HashMap<Id, Id> = all.iter().map(|&id| (id, Id::new())).collect();
        let (top, bottom) = (self.max_z(), self.min_z());
        let copies: Vec<CanvasItem> = self
            .items
            .iter()
            .filter(|i| all.contains(&i.id))
            .map(|original| {
                let mut copy = original.clone();
                copy.id = mapping[&original.id];
                copy.frame = original.frame.offset_by(offset.width, offset.height);
                copy.parent_id = original.parent_id.map(|p| mapping.get(&p).copied().unwrap_or(p));
                copy.z_index = top + 1.0 + original.z_index - bottom;
                copy.created_at = Timestamp::now();
                // Deux conteneurs synchronisés sur le même contenu dans un seul canvas se videraient l'un l'autre
                // (`apply_shared` reconnaît les éléments par leur identifiant) : la copie est indépendante
                copy.shared_id = None;
                copy.shared_stamp = None;
                copy
            })
            .collect();
        self.items.extend(copies);
        let links: Vec<Connection> = self
            .connections
            .iter()
            .filter(|l| all.contains(&l.from) && all.contains(&l.to))
            .map(|l| Connection { id: Id::new(), from: mapping[&l.from], to: mapping[&l.to], ..l.clone() })
            .collect();
        self.connections.extend(links);
        roots.iter().map(|r| mapping[r]).collect()
    }

    /// Un conteneur ne suit plus les autres canvas, et son contenu prend de nouveaux identifiants : la version
    /// publiée, qui reconnaît les éléments par leur identifiant, ne peut plus le lui reprendre. Les liens suivent.
    pub fn make_independent(&mut self, id: Id) {
        let mapping: HashMap<Id, Id> = self.descendants(id).into_iter().map(|d| (d, Id::new())).collect();
        for item in &mut self.items {
            if item.id == id {
                item.shared_id = None;
                item.shared_stamp = None;
            }
            item.id = mapping.get(&item.id).copied().unwrap_or(item.id);
            item.parent_id = item.parent_id.map(|p| mapping.get(&p).copied().unwrap_or(p));
        }
        for link in &mut self.connections {
            link.from = mapping.get(&link.from).copied().unwrap_or(link.from);
            link.to = mapping.get(&link.to).copied().unwrap_or(link.to);
        }
    }

    /// Une partie du document : les éléments donnés, leur contenu, et les liens entre eux (pour les envoyer dans
    /// un autre canvas). Les éléments dont le conteneur n'est pas repris sont posés à la racine.
    pub fn extract(&self, ids: &HashSet<Id>) -> CanvasDocument {
        let roots = self.top_level(ids);
        let mut all = roots.clone();
        for &id in &roots {
            all.extend(self.descendants(id));
        }
        let items = self
            .items
            .iter()
            .filter(|i| all.contains(&i.id))
            .map(|i| {
                let mut item = i.clone();
                item.parent_id = item.parent_id.filter(|p| all.contains(p));
                item
            })
            .collect();
        let connections = self.connections.iter().filter(|l| all.contains(&l.from) && all.contains(&l.to)).cloned().collect();
        CanvasDocument { items, connections }
    }

    /// Colle une partie d'un autre document (`extract`) avec de nouveaux identifiants, au premier plan, en gardant
    /// sa disposition : son coin haut gauche en (`x`, `y`), sinon sous le contenu existant. Les dates de création
    /// sont gardées ; un conteneur partagé collé devient une copie indépendante. Renvoie les éléments racines.
    pub fn paste(&mut self, content: &CanvasDocument, at: Option<(f64, f64)>) -> Vec<Id> {
        let Some(bounds) = content.bounds(None) else { return Vec::new() };
        let (x, y) = at.unwrap_or_else(|| match self.bounds(None) {
            Some(b) => (b.x, b.max_y() + 60.0),
            None => (0.0, 0.0),
        });
        let (dx, dy) = (x - bounds.x, y - bounds.y);
        let mapping: HashMap<Id, Id> = content.items.iter().map(|i| (i.id, Id::new())).collect();
        let (top, bottom) = (self.max_z(), content.min_z());
        let mut roots = Vec::new();
        for original in &content.items {
            let mut item = original.clone();
            item.id = mapping[&original.id];
            item.frame = original.frame.offset_by(dx, dy);
            item.parent_id = original.parent_id.and_then(|p| mapping.get(&p).copied());
            item.z_index = top + 1.0 + original.z_index - bottom;
            item.shared_id = None;
            item.shared_stamp = None;
            if item.parent_id.is_none() {
                roots.push(item.id);
            }
            self.items.push(item);
        }
        let links: Vec<Connection> = content
            .connections
            .iter()
            .filter_map(|l| {
                let (from, to) = (*mapping.get(&l.from)?, *mapping.get(&l.to)?);
                Some(Connection { id: Id::new(), from, to, ..l.clone() })
            })
            .collect();
        self.connections.extend(links);
        roots
    }

    pub fn bring_to_front(&mut self, ids: &HashSet<Id>) {
        let mut z = self.max_z();
        for item in self.items.iter_mut().filter(|i| ids.contains(&i.id)) {
            z += 1.0;
            item.z_index = z;
        }
    }

    pub fn send_to_back(&mut self, ids: &HashSet<Id>) {
        let mut z = self.min_z();
        for item in self.items.iter_mut().rev().filter(|i| ids.contains(&i.id)) {
            z -= 1.0;
            item.z_index = z;
        }
    }

    /// Relie deux éléments. Pas de doublon (dans un sens comme dans l'autre) ni de lien d'un élément vers
    /// lui-même. Renvoie le lien créé.
    pub fn connect(&mut self, from: Id, to: Id, direction: LinkDirection) -> Option<Connection> {
        // Un surligneur n'a pas de lien
        let linkable = |id| self.item(id).is_some_and(|i| !i.is_highlight());
        if from == to || !linkable(from) || !linkable(to) {
            return None;
        }
        if self.connections.iter().any(|c| (c.from == from && c.to == to) || (c.from == to && c.to == from)) {
            return None;
        }
        let link = Connection::new(from, to, direction);
        self.connections.push(link.clone());
        Some(link)
    }

    /// Fichiers référencés par au moins un élément
    pub fn referenced_assets(&self) -> HashSet<String> {
        self.items.iter().flat_map(|i| i.referenced_assets()).collect()
    }
}
