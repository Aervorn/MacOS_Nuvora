//! L'app qui montre les fichiers : le Finder, ou celle qui le remplace (Bloom, Path Finder, ForkLift…)
//! (`FileManagerApp` en Swift). Ici, seulement le choix de l'app ; l'ouverture (`open`) est faite par l'app
//! Tauri.

use std::path::{Path, PathBuf};

use crate::settings::{FileManagerMode, Settings};

/// Identifiant du Finder
pub const FINDER_ID: &str = "com.apple.finder";

/// App à utiliser pour montrer un fichier
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FileViewer {
    Finder,
    /// App choisie dans les réglages (chemin du `.app`)
    App(PathBuf),
    /// Remplaçant du Finder déclaré dans macOS (identifiant de l'app)
    Bundle(String),
}

/// Remplaçant du Finder déclaré dans macOS : le réglage global `NSFileViewer`
/// (`~/Library/Preferences/.GlobalPreferences.plist`). `None` : le Finder.
///
/// Écart avec la version Swift : elle regardait aussi l'app qui ouvre les dossiers
/// (`NSWorkspace.urlForApplication(toOpen: .folder)`), que seul AppKit connaît.
pub fn detected_viewer(global_prefs: &Path) -> Option<String> {
    let plist::Value::Dictionary(prefs) = plist::Value::from_file(global_prefs).ok()? else { return None };
    let id = prefs.get("NSFileViewer")?.as_string()?.trim();
    (!id.is_empty() && !id.eq_ignore_ascii_case(FINDER_ID)).then(|| id.to_string())
}

/// App choisie par les réglages (`FileManagerApp.appURL`) : une app choisie qui n'existe plus redonne le Finder
pub fn viewer(settings: &Settings, global_prefs: &Path) -> FileViewer {
    match settings.file_manager {
        FileManagerMode::Finder => FileViewer::Finder,
        FileManagerMode::Custom => {
            let path = PathBuf::from(&settings.file_manager_path);
            if settings.file_manager_path.is_empty() || !path.exists() {
                FileViewer::Finder
            } else {
                FileViewer::App(path)
            }
        }
        FileManagerMode::Auto => detected_viewer(global_prefs).map(FileViewer::Bundle).unwrap_or(FileViewer::Finder),
    }
}

/// Nom affiché d'une app (`/Applications/Path Finder.app` → « Path Finder »)
pub fn app_name(path: &Path) -> String {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string()
}

/// Arguments de `/usr/bin/open` pour montrer `target` (`FileManagerApp.reveal`) : le Finder le sélectionne ;
/// une autre app ouvre le dossier qui le contient.
pub fn open_arguments(viewer: &FileViewer, target: &Path) -> Vec<String> {
    let folder = if target.is_dir() { target.to_path_buf() } else { target.parent().unwrap_or(target).to_path_buf() };
    let folder = folder.display().to_string();
    match viewer {
        FileViewer::Finder => vec!["-R".into(), target.display().to_string()],
        FileViewer::App(app) => vec!["-a".into(), app.display().to_string(), folder],
        FileViewer::Bundle(id) => vec!["-b".into(), id.clone(), folder],
    }
}
