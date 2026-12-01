//! Emplacement des données.
//!
//! Décision du 30/11/2026 : pendant la migration, la version Tauri écrit dans `Nuvora-dev/` et ne fait
//! que **lire** le dossier de la version Swift (`Nuvora/`). À la sortie de la 0.2.0, elle reprendra
//! `Nuvora/` (même format), avec une sauvegarde horodatée au premier lancement.
//!
//! Le chemin est fixé ici : par défaut, Tauri utiliserait un dossier nommé d'après l'identifiant
//! (`io.github.aervorn.nuvora`), où la version Swift n'a rien.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// Dossier de travail de la version Tauri (à remplacer par `SWIFT_FOLDER` à la sortie de la 0.2.0)
pub const DATA_FOLDER: &str = "Nuvora-dev";

/// Dossier de la version Swift, jamais modifié pendant la migration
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
