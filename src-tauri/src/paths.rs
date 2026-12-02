//! Emplacement des données.
//!
//! Décision du 30/11/2026, appliquée à la 0.2.0 : la version publiée (`tauri build`) reprend le dossier de la
//! version Swift (`Nuvora/`, même format), après une copie complète datée au premier lancement
//! (`nuvora_storage::backup`, dans `Nuvora (sauvegardes)/`). En développement (`tauri dev`), elle garde
//! `Nuvora-dev/` et ne fait que **lire** `Nuvora/` (bandeau d'import).
//!
//! Le chemin est fixé ici : par défaut, Tauri utiliserait un dossier nommé d'après l'identifiant
//! (`io.github.aervorn.nuvora`), où la version Swift n'a rien.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// Dossier de travail : celui de la version Swift dans l'app publiée, `Nuvora-dev` en développement
pub const DATA_FOLDER: &str = if cfg!(debug_assertions) { "Nuvora-dev" } else { SWIFT_FOLDER };

/// Copies du dossier de la version Swift, faites au premier lancement de l'app publiée
pub const BACKUP_FOLDER: &str = "Nuvora (sauvegardes)";

/// Dossier de la version Swift
pub const SWIFT_FOLDER: &str = "Nuvora";

/// `~/Library/Application Support`
fn application_support(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().data_dir().map_err(|e| e.to_string())
}

pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(application_support(app)?.join(DATA_FOLDER))
}

pub fn swift_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(application_support(app)?.join(SWIFT_FOLDER))
}

/// L'app travaille dans le dossier de la version Swift (app publiée) : rien à importer
pub fn uses_swift_folder() -> bool {
    DATA_FOLDER == SWIFT_FOLDER
}

/// Avant toute lecture : au premier lancement de l'app publiée, copie datée du dossier de la version Swift.
/// Renvoie le dossier de la copie s'il y en a eu une.
pub fn prepare_data_dir(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    if !uses_swift_folder() {
        return Ok(None);
    }
    let backups = application_support(app)?.join(BACKUP_FOLDER);
    nuvora_storage::backup::backup_before_first_open(&data_dir(app)?, &backups, &nuvora_storage::backup::stamp_now())
}

/// `~/Library/Preferences`
fn preferences(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().home_dir().map_err(|e| e.to_string())?.join("Library/Preferences"))
}

/// Préférences de la version Swift (`UserDefaults`), lues au premier lancement pour reprendre ses réglages
pub fn swift_prefs(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(preferences(app)?.join("io.github.aervorn.nuvora.plist"))
}

/// Préférences globales de macOS (`NSFileViewer` : remplaçant du Finder)
pub fn global_prefs(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(preferences(app)?.join(".GlobalPreferences.plist"))
}

pub fn home_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().home_dir().map_err(|e| e.to_string())
}

/// Miniatures des documents (Quick Look), recréées au besoin : `~/Library/Caches/io.github.aervorn.nuvora/thumbnails`
pub fn thumbnails_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("thumbnails"))
}
