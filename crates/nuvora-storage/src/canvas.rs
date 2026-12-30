//! Ouverture et enregistrement d'un canvas (porté de la partie « enregistrement » de `CanvasStore.swift`
//! et de `LibraryStore.openSelected`).

use std::fs;
use std::path::Path;

use nuvora_core::{json, CanvasEdit, CanvasEntry, CanvasFile, EditOutcome, Id};
use serde::Serialize;

use crate::fsutil::{move_to_trash, write_atomic};
use crate::library::Library;
use crate::{shared, Result};

/// Canvas ouvert, prêt à afficher
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OpenedCanvas {
    pub entry: CanvasEntry,
    pub file: CanvasFile,
    /// Fichiers d'`assets/` mis à la corbeille parce que plus aucun élément ne les utilise
    pub pruned_assets: Vec<String>,
    /// Conteneurs partagés mis à jour depuis un autre canvas (déjà enregistré)
    pub pulled_shared: usize,
}

/// Version publiée d'un conteneur partagé, à reporter dans le document de l'interface
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SharedStamp {
    #[serde(rename = "itemID")]
    pub item_id: Id,
    pub stamp: String,
}

/// Résultat d'un enregistrement
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SavedCanvas {
    /// Entrée de la bibliothèque à jour (date, nombre de cartes)
    pub entry: CanvasEntry,
    /// Conteneurs partagés dont la version a changé à la publication
    pub shared_stamps: Vec<SharedStamp>,
}

impl Library {
    /// Ouvre un canvas. Un fichier illisible n'est **pas** ouvert (erreur), pour ne jamais être écrasé par un
    /// canvas vide.
    ///
    /// À l'ouverture : nettoyage des fichiers inutilisés, puis chaque conteneur partagé reçoit la dernière
    /// version publiée ; si quelque chose a changé, le canvas est enregistré tout de suite.
    pub fn open_canvas(&mut self, id: Id) -> Result<OpenedCanvas> {
        let entry = self.index.canvas(id).cloned().ok_or("canvas introuvable dans la bibliothèque")?;
        let data = fs::read(self.canvas_file(id)).map_err(|e| format!("Ce canvas ne peut pas être ouvert : {e}"))?;
        let mut file: CanvasFile =
            json::from_slice(&data).map_err(|e| format!("Ce canvas ne peut pas être ouvert : {e}"))?;

        let assets = self.assets_dir(id);
        let _ = fs::create_dir_all(&assets);
        let pruned_assets = prune_orphan_assets(&assets, &file, move_to_trash);

        // Deux conteneurs du canvas synchronisés sur le même contenu (dupliqués avant la 0.5.1) : le premier le
        // reste, les autres deviennent indépendants, sinon ils se videraient l'un l'autre
        let mut seen = std::collections::HashSet::new();
        let twins: Vec<Id> = file
            .document
            .items
            .iter()
            .filter(|i| i.is_container() && i.shared_id.is_some_and(|s| !seen.insert(s)))
            .map(|i| i.id)
            .collect();
        for &twin in &twins {
            file.document.make_independent(twin);
        }

        let shared_dir = self.shared_dir();
        let mut pulled = 0;
        let containers: Vec<(Id, Id, Option<String>)> = file
            .document
            .items
            .iter()
            .filter(|i| i.is_container())
            .filter_map(|i| i.shared_id.map(|s| (i.id, s, i.shared_stamp.clone())))
            .collect();
        for (item_id, shared_id, stamp) in containers {
            let Some(published) = shared::read(&shared_dir, shared_id) else { continue };
            if Some(&published.stamp) == stamp.as_ref() {
                continue;
            }
            shared::copy_assets(&published.content.referenced_assets(), &shared::assets_dir(&shared_dir), &assets);
            file.document.apply_shared(&published.content, item_id);
            if let Some(item) = file.document.item_mut(item_id) {
                item.shared_stamp = Some(published.stamp.clone());
            }
            pulled += 1;
        }

        let card_count = file.document.card_count() as i64;
        let entry = if pulled > 0 || !twins.is_empty() {
            let data = json::to_vec(&file).map_err(|e| e.to_string())?;
            write_atomic(&self.canvas_file(id), &data)?;
            self.touch(id, card_count)?
        } else if entry.card_count != Some(card_count) {
            // Canvas d'avant le comptage des cartes
            let updated = self.index.canvases.iter_mut().find(|c| c.id == id).map(|c| {
                c.card_count = Some(card_count);
                c.clone()
            });
            self.save_index()?;
            updated.unwrap_or(entry)
        } else {
            entry
        };
        Ok(OpenedCanvas { entry, file, pruned_assets, pulled_shared: pulled })
    }

    /// Lit un canvas sur le disque, sans rien modifier (capture, MCP)
    pub fn read_canvas(&self, id: Id) -> Result<CanvasFile> {
        self.index.canvas(id).ok_or("canvas introuvable dans la bibliothèque")?;
        let data = fs::read(self.canvas_file(id)).map_err(|e| format!("lecture du canvas impossible : {e}"))?;
        json::from_slice(&data).map_err(|e| format!("canvas illisible : {e}"))
    }

    /// Applique des modifications à un canvas qui n'est pas ouvert (capture rapide, MCP), puis l'enregistre
    /// s'il a changé. Un canvas illisible n'est pas touché.
    pub fn edit_closed_canvas(&mut self, id: Id, edits: &[CanvasEdit]) -> Result<Vec<EditOutcome>> {
        let mut file = self.read_canvas(id)?;
        let outcomes: Vec<EditOutcome> = edits.iter().map(|e| file.document.apply(e)).collect();
        if outcomes.iter().any(|o| o.changed) {
            self.save_canvas(id, file, true)?;
        }
        Ok(outcomes)
    }

    /// Enregistre un canvas : publie ses conteneurs partagés, écrit `canvas.json` de façon atomique, puis
    /// (si le contenu a changé, et pas seulement la vue) met à jour la date et le nombre de cartes.
    ///
    /// Refusé si le canvas n'est plus dans la bibliothèque (supprimé entre-temps) : rien n'est écrit.
    pub fn save_canvas(&mut self, id: Id, mut file: CanvasFile, content_changed: bool) -> Result<SavedCanvas> {
        let entry = self.index.canvas(id).cloned().ok_or("canvas supprimé : rien n'est enregistré")?;
        let shared_dir = self.shared_dir();
        let assets = self.assets_dir(id);
        let mut shared_stamps = Vec::new();

        let containers: Vec<(Id, Id, Option<String>)> = file
            .document
            .items
            .iter()
            .filter(|i| i.is_container())
            .filter_map(|i| i.shared_id.map(|s| (i.id, s, i.shared_stamp.clone())))
            .collect();
        for (item_id, shared_id, old_stamp) in containers {
            let Some(content) = file.document.shared_content(item_id) else { continue };
            let stamp = shared::write(&shared_dir, shared_id, &content)?;
            shared::copy_assets(&content.referenced_assets(), &assets, &shared::assets_dir(&shared_dir));
            if old_stamp.as_ref() != Some(&stamp) {
                if let Some(item) = file.document.item_mut(item_id) {
                    item.shared_stamp = Some(stamp.clone());
                }
                shared_stamps.push(SharedStamp { item_id, stamp });
            }
        }

        file.version = CanvasFile::CURRENT_VERSION;
        let data = json::to_vec(&file).map_err(|e| e.to_string())?;
        write_atomic(&self.canvas_file(id), &data)?;
        let entry = if content_changed { self.touch(id, file.document.card_count() as i64)? } else { entry };
        Ok(SavedCanvas { entry, shared_stamps })
    }
}

/// Met à la corbeille (`trash`) les fichiers d'`assets/` que plus aucun élément n'utilise (ceux des éléments supprimés).
/// Les fichiers cachés (`.DS_Store`…) sont laissés, comme un fichier que la corbeille refuse : jamais de
/// suppression définitive.
fn prune_orphan_assets(assets: &Path, file: &CanvasFile, trash: impl Fn(&Path) -> Result<()>) -> Vec<String> {
    let used = file.document.referenced_assets();
    let Ok(entries) = fs::read_dir(assets) else { return Vec::new() };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || used.contains(&name) || !entry.path().is_file() {
            continue;
        }
        if trash(&entry.path()).is_ok() {
            removed.push(name);
        }
    }
    removed.sort();
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use nuvora_core::{CanvasDocument, CanvasItem, ItemKind, Rect};
    use std::cell::RefCell;

    #[test]
    fn unused_assets_go_to_the_trash_and_stay_if_it_refuses() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = CanvasDocument::default();
        let mut image = CanvasItem::new(ItemKind::Image, Rect::new(0.0, 0.0, 10.0, 10.0));
        image.asset = Some("used.png".into());
        doc.items.push(image);
        let file = CanvasFile::new(doc, None);
        for name in ["used.png", "orphan.png", "orphan.mov", ".DS_Store"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }

        // Corbeille indisponible : tout reste sur le disque
        assert!(prune_orphan_assets(dir.path(), &file, |_| Err("refus".into())).is_empty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);

        // Seuls les fichiers inutilisés passent par la corbeille, et rien d'autre ne les supprime
        let trashed = RefCell::new(Vec::new());
        let removed = prune_orphan_assets(dir.path(), &file, |path| {
            trashed.borrow_mut().push(path.file_name().unwrap().to_string_lossy().to_string());
            Ok(())
        });
        assert_eq!(removed, ["orphan.mov", "orphan.png"]);
        trashed.borrow_mut().sort();
        assert_eq!(*trashed.borrow(), removed);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
    }
}
