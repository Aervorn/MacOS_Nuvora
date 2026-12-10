//! Ce que la page dessine d'un canvas : éléments visibles dans l'ordre d'affichage, liens à tracer,
//! résumé des conteneurs réduits (porté de `visibleLayers`, `visibleConnections` de `CanvasStore.swift` et
//! de `CollapsedSummary` dans `ItemContents.swift`).
//!
//! Le document reste dans Rust ; la page reçoit cette scène, déjà triée, et n'a plus qu'à la dessiner.
//! Le tri des éléments qui sont dans la vue (culling) se fait dans la page, à chaque image.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::geometry::Rect;
use crate::ids::Id;
use crate::markdown::{MarkdownBlock, NoteMarkdown};
use crate::model::{CanvasDocument, CanvasItem, Connection, ItemKind, LinkSide};

/// Lien à dessiner, avec les cadres de ses deux extrémités visibles.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisibleConnection {
    pub link: Connection,
    /// Extrémités affichées (un élément masqué est remplacé par son conteneur réduit)
    #[serde(rename = "fromID")]
    pub from_id: Id,
    #[serde(rename = "toID")]
    pub to_id: Id,
    pub from: Rect,
    pub to: Rect,
    /// Côtés choisis à la main, quand l'extrémité affichée est bien l'élément relié (replié sur un conteneur
    /// réduit, le côté est de nouveau calculé)
    pub from_side: Option<LinkSide>,
    pub to_side: Option<LinkSide>,
}

/// Contenu d'un conteneur réduit, affiché dans son en-tête : « 📝 🖼 4 éléments ».
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollapsedSummary {
    #[serde(rename = "containerID")]
    pub container_id: Id,
    pub count: usize,
    /// Types présents, dans l'ordre de `ItemKind::ALL`
    pub kinds: Vec<ItemKind>,
}

/// Tout ce que la page dessine d'un canvas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasScene {
    /// Conteneurs visibles, du plus extérieur au plus intérieur (dessinés sous les liens)
    pub containers: Vec<CanvasItem>,
    /// Autres éléments visibles, du plus bas au plus haut (dessinés sur les liens)
    pub items: Vec<CanvasItem>,
    pub connections: Vec<VisibleConnection>,
    pub collapsed: Vec<CollapsedSummary>,
    /// Rectangle qui englobe tout le contenu visible (`None` : canvas vide)
    pub bounds: Option<Rect>,
    pub card_count: usize,
    pub container_count: usize,
    /// Rendu des notes et textes libres visibles qui ont du texte : blocs Markdown (titres, listes, tâches…)
    pub notes: BTreeMap<Id, Vec<MarkdownBlock>>,
}

impl CanvasDocument {
    /// Liens à dessiner. Un élément masqué (dans un conteneur réduit) est remplacé par ce conteneur ;
    /// plusieurs liens repliés sur les mêmes extrémités ne donnent qu'un trait, et un lien replié sur
    /// lui-même disparaît.
    pub fn visible_connections(&self, hidden: &HashSet<Id>) -> Vec<VisibleConnection> {
        let lookup = self.index_by_id();
        let mut seen: HashSet<(Id, Id)> = HashSet::new();
        let mut result = Vec::new();
        for link in &self.connections {
            let a = self.visible_endpoint(link.from, hidden);
            let b = self.visible_endpoint(link.to, hidden);
            if a == b || hidden.contains(&a) || hidden.contains(&b) {
                continue;
            }
            let (Some(&ia), Some(&ib)) = (lookup.get(&a), lookup.get(&b)) else { continue };
            if a != link.from || b != link.to {
                // Clé sans ordre, comme `[a, b].sorted()` en Swift
                let key = (a.min(b), a.max(b));
                if !seen.insert(key) {
                    continue;
                }
            }
            result.push(VisibleConnection {
                link: link.clone(),
                from_id: a,
                to_id: b,
                from_side: if a == link.from { link.from_side } else { None },
                to_side: if b == link.to { link.to_side } else { None },
                from: self.items[ia].frame,
                to: self.items[ib].frame,
            });
        }
        result
    }

    /// Résumé d'un conteneur : nombre d'éléments contenus (à toutes les profondeurs) et leurs types.
    pub fn collapsed_summary(&self, id: Id) -> CollapsedSummary {
        let descendants = self.descendants(id);
        let contents: Vec<&CanvasItem> = self.items.iter().filter(|i| descendants.contains(&i.id) && !i.is_highlight()).collect();
        let kinds = ItemKind::ALL.into_iter().filter(|k| contents.iter().any(|i| i.kind == *k)).collect();
        CollapsedSummary { container_id: id, count: contents.len(), kinds }
    }

    /// La scène complète, à envoyer à la page.
    pub fn scene(&self) -> CanvasScene {
        let hidden = self.hidden_ids();
        let order = self.render_order(&hidden);
        let collapsed = order
            .containers
            .iter()
            .filter(|c| c.collapsed)
            .map(|c| self.collapsed_summary(c.id))
            .collect();
        let notes = order
            .items
            .iter()
            .filter(|i| matches!(i.kind, ItemKind::Note | ItemKind::Text) && !i.text.is_empty())
            .map(|i| (i.id, NoteMarkdown::blocks(&i.text)))
            .collect();
        CanvasScene {
            notes,
            connections: self.visible_connections(&hidden),
            collapsed,
            bounds: self.bounds(None),
            card_count: self.card_count(),
            container_count: self.container_count(),
            containers: order.containers,
            items: order.items,
        }
    }
}
