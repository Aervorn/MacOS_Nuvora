//! `library.json` illisible : la bibliothèque est reconstruite à partir des canvas présents sur le disque.
//!
//! Ce qui se lit encore dans le fichier abîmé (noms, dossiers, icônes, couleurs, étiquettes) est repris. Un canvas
//! dont la ligne est perdue reçoit un nom tiré de son contenu. Rien n'est modifié dans `Canvases/`.

use std::collections::HashSet;
use std::fs;

use chrono::{DateTime, Utc};
use nuvora_core::library::LibraryTag;
use nuvora_core::{json, CanvasEntry, CanvasFile, Id, LibraryFolder, LibraryIndex, Timestamp};
use serde_json::Value;

use crate::library::Library;

/// Longueur d'un nom tiré du contenu
const NAME_LENGTH: usize = 40;

/// Ce qui se lit encore : chaque objet JSON complet est essayé seul, le reste est sauté
fn salvage(data: &[u8]) -> LibraryIndex {
    let mut index = LibraryIndex::default();
    let mut seen = HashSet::new();
    let mut i = 0;
    while i < data.len() {
        if data[i] != b'{' {
            i += 1;
            continue;
        }
        let mut stream = serde_json::Deserializer::from_slice(&data[i..]).into_iter::<Value>();
        let Some(Ok(value)) = stream.next() else {
            i += 1;
            continue;
        };
        // Objet complet mais qui en contient d'autres (l'index entier, un champ invalide) : on regarde dedans
        let known = take(&mut index, &mut seen, value);
        i += if known { stream.byte_offset().max(1) } else { 1 };
    }
    index.inbox_id = inbox(&String::from_utf8_lossy(data));
    index
}

/// Range un objet dans la liste à laquelle il appartient, reconnu à ses champs (`false` : aucun)
fn take(index: &mut LibraryIndex, seen: &mut HashSet<Id>, value: Value) -> bool {
    let has = |key: &str| value.get(key).is_some();
    if has("id") && has("name") && has("createdAt") {
        let Ok(entry) = serde_json::from_value::<CanvasEntry>(value) else { return false };
        if seen.insert(entry.id) {
            index.canvases.push(entry);
        }
    } else if has("id") && has("name") && has("isExpanded") {
        let Ok(folder) = serde_json::from_value::<LibraryFolder>(value) else { return false };
        if seen.insert(folder.id) {
            index.folders.push(folder);
        }
    } else if has("name") && has("color") {
        let Ok(tag) = serde_json::from_value::<LibraryTag>(value) else { return false };
        if !index.tags.iter().any(|t| t.name == tag.name) {
            index.tags.push(tag);
        }
    } else {
        return false;
    }
    true
}

/// Identifiant de la boîte de réception
fn inbox(text: &str) -> Option<Id> {
    let (_, after) = text.split_once("\"inboxID\"")?;
    after.split('"').nth(1)?.parse().ok()
}

impl Library {
    /// Reconstruit l'index à partir du contenu abîmé de `library.json` et du dossier `Canvases/`.
    /// Un canvas lui-même illisible est gardé dans la liste : son fichier n'est pas touché.
    pub(crate) fn rebuild_index(&mut self, damaged: &[u8]) {
        self.index = salvage(damaged);
        // Un dossier perdu laisserait ses canvas et ses sous-dossiers invisibles : ils reviennent à la racine
        let folders: HashSet<Id> = self.index.folders.iter().map(|f| f.id).collect();
        let lost = |id: Option<Id>| id.is_some_and(|f| !folders.contains(&f));
        for folder in &mut self.index.folders {
            if lost(folder.parent_id) {
                folder.parent_id = None;
            }
        }
        for canvas in &mut self.index.canvases {
            if lost(canvas.folder_id) {
                canvas.folder_id = None;
            }
        }

        let known: HashSet<Id> = self.index.canvases.iter().map(|c| c.id).collect();
        let mut found: Vec<Id> = fs::read_dir(self.canvases_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .filter(|id| !known.contains(id) && self.canvas_file(*id).is_file())
            .collect();
        found.sort();
        for id in found {
            let entry = self.entry_from_disk(id);
            self.index.canvases.push(entry);
        }
    }

    /// Entrée d'un canvas dont il ne reste que le dossier
    fn entry_from_disk(&self, id: Id) -> CanvasEntry {
        let path = self.canvas_file(id);
        let file = fs::read(&path).ok().and_then(|d| json::from_slice::<CanvasFile>(&d).ok());
        let modified = fs::metadata(&path)
            .and_then(|m| m.modified())
            .map(|t| Timestamp::from_datetime(DateTime::<Utc>::from(t)))
            .unwrap_or_default();
        let items = file.as_ref().map(|f| f.document.items.as_slice()).unwrap_or_default();
        let title = items.iter().find_map(|i| i.display_title()).map(|t| t.trim().chars().take(NAME_LENGTH).collect::<String>());
        let base = title.filter(|t| !t.is_empty()).unwrap_or_else(|| self.language.pick("Canvas retrouvé", "Recovered Canvas").to_string());
        let mut entry = CanvasEntry::new(&self.unique_canvas_name(&base, None), None);
        entry.id = id;
        entry.created_at = items.iter().map(|i| i.created_at).min().unwrap_or(modified);
        entry.modified_at = modified;
        entry.card_count = file.map(|f| f.document.card_count() as i64);
        entry
    }
}
