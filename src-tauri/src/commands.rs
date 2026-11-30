//! Commandes Tauri appelées par la page (`src/lib/ipc.ts`).

use std::cmp::Ordering;

use nuvora_core::library::standard_compare;
use nuvora_core::{json, LibraryIndex};
use serde::Serialize;
use tauri::AppHandle;

use crate::paths;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSummary {
    id: String,
    name: String,
    folder_path: Vec<String>,
    card_count: Option<i64>,
    modified_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    source: String,
    folder_count: usize,
    canvases: Vec<CanvasSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    core_version: String,
    data_dir: String,
    swift_library: Option<LibrarySummary>,
    swift_library_error: Option<String>,
}

/// Informations de démarrage, et lecture **sans modification** de la bibliothèque de la version Swift :
/// c'est le premier essai du cœur Rust sur de vraies données.
#[tauri::command]
pub fn app_info(app: AppHandle) -> Result<AppInfo, String> {
    let data_dir = paths::data_dir(&app)?;
    let swift_dir = paths::swift_dir(&app)?;
    let library_file = swift_dir.join("library.json");

    let (swift_library, swift_library_error) = match std::fs::read(&library_file) {
        Err(_) => (None, None),
        Ok(bytes) => match json::from_slice::<LibraryIndex>(&bytes) {
            Ok(index) => (Some(summarize(&index, &swift_dir.display().to_string())), None),
            Err(e) => (None, Some(e.to_string())),
        },
    };

    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        core_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: data_dir.display().to_string(),
        swift_library,
        swift_library_error,
    })
}

fn summarize(index: &LibraryIndex, source: &str) -> LibrarySummary {
    let mut canvases: Vec<CanvasSummary> = index
        .canvases
        .iter()
        .map(|c| CanvasSummary {
            id: c.id.to_string(),
            name: c.name.clone(),
            folder_path: index.path(c.folder_id).iter().map(|f| f.name.clone()).collect(),
            card_count: c.card_count,
            modified_at: c.modified_at.iso8601(),
        })
        .collect();
    canvases.sort_by(|a, b| compare_paths(&a.folder_path, &b.folder_path).then_with(|| standard_compare(&a.name, &b.name)));
    LibrarySummary { source: source.to_string(), folder_count: index.folders.len(), canvases }
}

fn compare_paths(a: &[String], b: &[String]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        let order = standard_compare(x, y);
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}
