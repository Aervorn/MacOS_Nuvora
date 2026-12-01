//! Import de la bibliothèque de la version Swift (`Nuvora/`) dans le dossier de travail de la version Tauri
//! (`Nuvora-dev/`) pendant la migration.
//!
//! Le dossier source n'est **jamais modifié** : on ne fait que le lire et copier ses fichiers.

use std::fs;
use std::path::Path;

use nuvora_core::{json, LibraryIndex};
use serde::Serialize;

use crate::fsutil::{copy_dir, has_visible_entries, move_to_trash, write_atomic};
use crate::Result;

/// Ce que contient le dossier de la version Swift
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SourceStatus {
    pub path: String,
    pub exists: bool,
    pub canvas_count: usize,
    pub folder_count: usize,
    /// `library.json` existe mais ne se lit pas
    pub error: Option<String>,
}

impl SourceStatus {
    pub fn of(source: &Path) -> SourceStatus {
        let mut status = SourceStatus {
            path: source.display().to_string(),
            exists: source.join("library.json").exists(),
            canvas_count: 0,
            folder_count: 0,
            error: None,
        };
        if status.exists {
            match fs::read(source.join("library.json")).map_err(|e| e.to_string()).and_then(|d| {
                json::from_slice::<LibraryIndex>(&d).map_err(|e| e.to_string())
            }) {
                Ok(index) => {
                    status.canvas_count = index.canvases.len();
                    status.folder_count = index.folders.len();
                }
                Err(e) => status.error = Some(e),
            }
        }
        status
    }
}

/// Résultat d'un import
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub canvas_count: usize,
    pub folder_count: usize,
    /// L'ancien contenu du dossier de destination a été mis à la corbeille
    pub replaced: bool,
}

/// Copie `library.json`, `Canvases/`, `Shared/` et `Icons/` de `source` vers `destination`.
///
/// Si `destination` contient déjà des données, il faut `replace = true` : elles partent d'abord à la
/// corbeille (récupérables). La bibliothèque doit être rouverte ensuite.
pub fn import_from(source: &Path, destination: &Path, replace: bool) -> Result<ImportReport> {
    let status = SourceStatus::of(source);
    if !status.exists {
        return Err(format!("aucune bibliothèque dans {}", source.display()));
    }
    if let Some(error) = status.error {
        return Err(format!("library.json de la version Swift illisible : {error}"));
    }
    if source == destination {
        return Err("la source et la destination sont le même dossier".into());
    }
    let replaced = has_visible_entries(destination);
    // Les réglages de la version Tauri ne font pas partie de la bibliothèque : ils restent
    let settings = fs::read(destination.join("settings.json")).ok();
    if replaced {
        if !replace {
            return Err("le dossier de destination contient déjà des données".into());
        }
        move_to_trash(destination)?;
    }
    fs::create_dir_all(destination).map_err(|e| format!("{} : {e}", destination.display()))?;
    if let Some(settings) = settings {
        write_atomic(&destination.join("settings.json"), &settings)?;
    }
    for dir in ["Canvases", "Shared", "Icons"] {
        if source.join(dir).is_dir() {
            copy_dir(&source.join(dir), &destination.join(dir))?;
        }
    }
    // library.json en dernier : tant qu'il n'est pas là, un import interrompu n'est pas pris pour une
    // bibliothèque complète
    let index = fs::read(source.join("library.json")).map_err(|e| e.to_string())?;
    write_atomic(&destination.join("library.json"), &index)?;
    Ok(ImportReport { canvas_count: status.canvas_count, folder_count: status.folder_count, replaced })
}
