//! Modifications faites sur le canvas ouvert (étape 3b) : la page anime le geste, puis envoie le résultat
//! ici à la fin. Portage des parties « fin du geste » de `CanvasStore.swift` (`releaseItem`, `nudge`,
//! `endResize`, `connect`, `delete`, `toggleCollapse`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;
use crate::ids::Id;
use crate::model::{CanvasDocument, ItemColor, LinkDirection, LinkStyle, CONTAINER_HEADER_HEIGHT};

/// Marge laissée autour d'un élément quand un conteneur s'agrandit pour l'accueillir (Swift : 16)
pub const GROW_PADDING: f64 = 16.0;

/// Une modification du canvas, envoyée par la page.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CanvasEdit {
    /// Déplace des éléments (et tout ce qu'ils contiennent), puis les range dans le conteneur où tombe leur
    /// centre ; les conteneurs d'arrivée s'agrandissent au besoin. Sert au glisser et aux flèches du clavier.
    Move { ids: Vec<Id>, dx: f64, dy: f64 },
    /// Nouveau cadre d'un élément. Les tailles minimales sont imposées ici aussi ; un conteneur accueille
    /// ensuite les voisins qui sont maintenant dedans et laisse sortir les autres.
    Resize { id: Id, frame: Rect },
    /// Relie deux éléments (pas de doublon, pas de boucle)
    Connect { from: Id, to: Id, direction: LinkDirection, style: LinkStyle, color: ItemColor },
    /// Supprime des éléments, leur contenu et leurs liens
    Delete { ids: Vec<Id> },
    DeleteConnection { id: Id },
    /// Réduit ou développe un conteneur
    ToggleCollapse { id: Id },
}

/// Ce que la page doit savoir après une modification, en plus de la nouvelle scène
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditOutcome {
    /// Le document a changé (sinon rien à enregistrer)
    pub changed: bool,
    /// Lien créé, à sélectionner
    pub created_link: Option<Id>,
}

impl CanvasDocument {
    /// Applique une modification.
    pub fn apply(&mut self, edit: &CanvasEdit) -> EditOutcome {
        let before = self.clone();
        let mut outcome = EditOutcome::default();
        match edit {
            CanvasEdit::Move { ids, dx, dy } => self.move_items(&ids.iter().copied().collect(), *dx, *dy),
            CanvasEdit::Resize { id, frame } => self.resize_item(*id, *frame),
            CanvasEdit::Connect { from, to, direction, style, color } => {
                if let Some(link) = self.connect(*from, *to, *direction) {
                    if let Some(created) = self.connections.iter_mut().find(|c| c.id == link.id) {
                        created.style = *style;
                        created.color = *color;
                    }
                    outcome.created_link = Some(link.id);
                }
            }
            CanvasEdit::Delete { ids } => self.remove(&ids.iter().copied().collect()),
            CanvasEdit::DeleteConnection { id } => self.connections.retain(|c| c.id != *id),
            CanvasEdit::ToggleCollapse { id } => self.toggle_collapse(*id),
        }
        outcome.changed = *self != before;
        outcome
    }

    /// Déplacement (`releaseItem` et `nudge` en Swift)
    fn move_items(&mut self, ids: &HashSet<Id>, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let roots = self.top_level(&ids.iter().copied().filter(|&id| self.item(id).is_some()).collect());
        let mut moving = roots.clone();
        for &root in &roots {
            moving.extend(self.descendants(root));
        }
        for item in self.items.iter_mut().filter(|i| moving.contains(&i.id)) {
            item.frame = item.frame.offset_by(dx, dy);
        }
        self.recompute_parents(&roots);
        // Ordre stable : les conteneurs grandissent de la même façon d'une fois sur l'autre
        let mut ordered: Vec<Id> = roots.into_iter().collect();
        ordered.sort();
        for root in ordered {
            self.grow_containers(root, GROW_PADDING);
        }
    }

    /// Redimensionnement (`resizeItem` + `endResize` en Swift)
    fn resize_item(&mut self, id: Id, frame: Rect) {
        let Some(i) = self.index_of(id) else { return };
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return;
        }
        let item = &self.items[i];
        let minimum = item.minimum_size();
        let mut frame = frame;
        frame.width = frame.width.max(minimum.width);
        frame.height = frame.height.max(minimum.height);
        if item.is_container() && item.collapsed {
            frame.height = CONTAINER_HEADER_HEIGHT;
        }
        self.items[i].frame = frame;
        self.grow_containers(id, GROW_PADDING);
        self.refresh_membership(id);
    }
}
