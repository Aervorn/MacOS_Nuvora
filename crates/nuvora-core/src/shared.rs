//! Conteneurs partagés entre plusieurs canvas (porté de `SharedContainers.swift`).
//!
//! Chaque canvas garde sa copie ; `Shared/<sharedID>.json` contient la dernière version publiée.
//! Synchronisation à l'enregistrement (publication) et à l'ouverture (relecture) d'un canvas, sans fusion :
//! la dernière version enregistrée gagne.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::ids::{Id, Timestamp};
use crate::model::{CanvasDocument, CanvasItem, Connection, ItemColor};

/// Contenu d'un conteneur partagé, indépendant de sa position : les éléments sont placés par rapport au
/// coin du conteneur.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SharedContent {
    pub title: String,
    #[serde(default, deserialize_with = "lenient_color")]
    pub color: ItemColor,
    pub width: f64,
    /// Hauteur du conteneur développé
    pub height: f64,
    /// Éléments contenus ; `parentID` est absent pour ceux posés directement dans le conteneur
    pub items: Vec<CanvasItem>,
    /// Liens entre les éléments contenus
    pub connections: Vec<Connection>,
}

fn lenient_color<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<ItemColor, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

impl SharedContent {
    pub fn referenced_assets(&self) -> HashSet<String> {
        self.items.iter().flat_map(|i| i.referenced_assets()).collect()
    }

    /// Copie indépendante : mêmes éléments, nouveaux identifiants, plus aucun partage.
    pub fn detached_copy(&self) -> SharedContent {
        let mapping: HashMap<Id, Id> = self.items.iter().map(|i| (i.id, Id::new())).collect();
        let mut copy = self.clone();
        for (target, original) in copy.items.iter_mut().zip(&self.items) {
            target.id = mapping.get(&original.id).copied().unwrap_or_default();
            target.parent_id = original.parent_id.and_then(|p| mapping.get(&p).copied());
            target.shared_id = None;
            target.shared_stamp = None;
            target.created_at = Timestamp::now();
        }
        copy.connections = self
            .connections
            .iter()
            .filter_map(|link| {
                let from = *mapping.get(&link.from)?;
                let to = *mapping.get(&link.to)?;
                Some(Connection { id: Id::new(), from, to, ..link.clone() })
            })
            .collect();
        copy
    }
}

/// Fichier `Shared/<identifiant>.json` : la dernière version du contenu d'un conteneur partagé.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SharedFile {
    pub stamp: String,
    pub content: SharedContent,
}

/// Arrondi au centième, comme Swift, pour que deux publications d'un même contenu soient identiques.
fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

impl CanvasDocument {
    /// Contenu d'un conteneur, prêt à être partagé ou copié.
    pub fn shared_content(&self, id: Id) -> Option<SharedContent> {
        let container = self.item(id).filter(|c| c.is_container())?;
        let inside = self.descendants(id);
        let origin = container.frame.origin();

        let mut contents: Vec<CanvasItem> = self.items.iter().filter(|i| inside.contains(&i.id)).cloned().collect();
        contents.sort_by_key(|i| i.id.uuid_string());
        for item in &mut contents {
            let f = item.frame;
            item.frame = crate::geometry::Rect::new(
                rounded(f.min_x() - origin.x),
                rounded(f.min_y() - origin.y),
                rounded(f.width),
                rounded(f.height),
            );
            if item.parent_id == Some(id) {
                item.parent_id = None;
            }
        }
        let mut links: Vec<Connection> = self
            .connections
            .iter()
            .filter(|l| inside.contains(&l.from) && inside.contains(&l.to))
            .cloned()
            .collect();
        links.sort_by_key(|l| l.id.uuid_string());
        let height = if container.collapsed {
            container.expanded_height.unwrap_or(container.frame.height)
        } else {
            container.frame.height
        };
        Some(SharedContent {
            title: container.text.clone(),
            color: container.color,
            width: rounded(container.frame.width),
            height: rounded(height),
            items: contents,
            connections: links,
        })
    }

    /// Remplace le contenu d'un conteneur par un contenu partagé (la position du conteneur ne change pas).
    /// Les liens venus de l'extérieur vers des éléments qui existent toujours sont gardés.
    pub fn apply_shared(&mut self, content: &SharedContent, id: Id) {
        if self.index_of(id).is_none() {
            return;
        }
        let old = self.descendants(id);
        let kept: HashSet<Id> = content.items.iter().map(|i| i.id).collect();
        self.items.retain(|i| !(old.contains(&i.id) || (kept.contains(&i.id) && i.id != id)));
        self.connections.retain(|link| {
            let from_old = old.contains(&link.from);
            let to_old = old.contains(&link.to);
            !((from_old && to_old) || (from_old && !kept.contains(&link.from)) || (to_old && !kept.contains(&link.to)))
        });
        let Some(ci) = self.index_of(id) else { return };
        let container = &mut self.items[ci];
        container.text = content.title.clone();
        container.color = content.color;
        container.frame.width = content.width;
        if container.collapsed {
            container.expanded_height = Some(content.height);
        } else {
            container.frame.height = content.height;
        }
        let origin = container.frame.origin();
        for item in &content.items {
            let mut item = item.clone();
            item.frame = item.frame.offset_by(origin.x, origin.y);
            if item.parent_id.is_none() {
                item.parent_id = Some(id);
            }
            self.items.push(item);
        }
        self.connections.extend(content.connections.iter().cloned());
    }
}
