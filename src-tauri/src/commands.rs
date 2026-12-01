//! Commandes Tauri appelées par la page (`src/lib/ipc.ts`). Elles ne font que relayer `nuvora-storage` :
//! toute la logique est dans les crates, testées à part.
//!
//! Les arguments arrivent en camelCase depuis la page (`folderId` → `folder_id`).

use std::sync::Mutex;

use nuvora_core::{CanvasEntry, CanvasFile, Id, ItemColor, LibraryFolder, LibraryIndex};
use nuvora_storage::{
    import_from, ContainerInsert, ContainerRef, ImportReport, Language, Library, LoadReport, OpenedCanvas, SavedCanvas,
    SourceStatus,
};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::paths;

/// La bibliothèque ouverte (une seule, partagée par toutes les commandes)
#[derive(Default)]
pub struct LibraryState(Mutex<Option<Library>>);

type CommandResult<T> = Result<T, String>;

/// Exécute `f` sur la bibliothèque ouverte
fn with_library<T>(state: &State<LibraryState>, f: impl FnOnce(&mut Library) -> CommandResult<T>) -> CommandResult<T> {
    let mut guard = state.0.lock().map_err(|_| "bibliothèque indisponible".to_string())?;
    let library = guard.as_mut().ok_or("bibliothèque pas encore chargée")?;
    f(library)
}

/// Tout ce dont la page a besoin au lancement
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryLoaded {
    version: String,
    core_version: String,
    data_dir: String,
    index: LibraryIndex,
    report: LoadReport,
    /// Bibliothèque de la version Swift (lue sans rien modifier), pour proposer l'import
    swift: SourceStatus,
}

fn load(app: &AppHandle, state: &State<LibraryState>, language: Language) -> CommandResult<LibraryLoaded> {
    let data_dir = paths::data_dir(app)?;
    let (library, report) = Library::open(&data_dir, language)?;
    let loaded = LibraryLoaded {
        version: app.package_info().version.to_string(),
        core_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: data_dir.display().to_string(),
        index: library.index().clone(),
        report,
        swift: SourceStatus::of(&paths::swift_dir(app)?),
    };
    *state.0.lock().map_err(|_| "bibliothèque indisponible")? = Some(library);
    Ok(loaded)
}

/// Ouvre la bibliothèque (au lancement, ou après un import)
#[tauri::command]
pub fn library_load(app: AppHandle, state: State<LibraryState>, language: Language) -> CommandResult<LibraryLoaded> {
    load(&app, &state, language)
}

#[tauri::command]
pub fn library_get(state: State<LibraryState>) -> CommandResult<LibraryIndex> {
    with_library(&state, |lib| Ok(lib.index().clone()))
}

#[tauri::command]
pub fn library_set_language(state: State<LibraryState>, language: Language) -> CommandResult<()> {
    with_library(&state, |lib| {
        lib.set_language(language);
        Ok(())
    })
}

// ── Canvas ───────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn canvas_create(state: State<LibraryState>, name: Option<String>, folder_id: Option<Id>) -> CommandResult<CanvasEntry> {
    with_library(&state, |lib| lib.create_canvas(name, folder_id, Default::default()))
}

#[tauri::command]
pub fn canvas_rename(state: State<LibraryState>, id: Id, name: String) -> CommandResult<()> {
    with_library(&state, |lib| lib.rename_canvas(id, &name))
}

#[tauri::command]
pub fn canvas_move(state: State<LibraryState>, id: Id, folder_id: Option<Id>) -> CommandResult<()> {
    with_library(&state, |lib| lib.move_canvas(id, folder_id))
}

/// La page doit avoir enregistré le canvas avant, s'il est ouvert.
#[tauri::command]
pub fn canvas_duplicate(state: State<LibraryState>, id: Id) -> CommandResult<CanvasEntry> {
    with_library(&state, |lib| lib.duplicate_canvas(id))
}

#[tauri::command]
pub fn canvas_delete(state: State<LibraryState>, id: Id) -> CommandResult<()> {
    with_library(&state, |lib| lib.delete_canvas(id))
}

#[tauri::command]
pub fn canvas_set_icon(state: State<LibraryState>, id: Id, icon: Option<String>) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_canvas_icon(id, icon))
}

#[tauri::command]
pub fn canvas_set_color(state: State<LibraryState>, id: Id, color: Option<ItemColor>) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_canvas_color(id, color))
}

#[tauri::command]
pub fn canvas_open(state: State<LibraryState>, id: Id) -> CommandResult<OpenedCanvas> {
    with_library(&state, |lib| lib.open_canvas(id))
}

#[tauri::command]
pub fn canvas_save(state: State<LibraryState>, id: Id, file: CanvasFile, content_changed: bool) -> CommandResult<SavedCanvas> {
    with_library(&state, |lib| lib.save_canvas(id, file, content_changed))
}

// ── Dossiers ─────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn folder_create(state: State<LibraryState>, name: Option<String>, parent_id: Option<Id>) -> CommandResult<LibraryFolder> {
    with_library(&state, |lib| lib.create_folder(name, parent_id))
}

#[tauri::command]
pub fn folder_rename(state: State<LibraryState>, id: Id, name: String) -> CommandResult<()> {
    with_library(&state, |lib| lib.rename_folder(id, &name))
}

#[tauri::command]
pub fn folder_move(state: State<LibraryState>, id: Id, parent_id: Option<Id>) -> CommandResult<()> {
    with_library(&state, |lib| lib.move_folder(id, parent_id))
}

#[tauri::command]
pub fn folder_set_expanded(state: State<LibraryState>, id: Id, expanded: bool) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_folder_expanded(id, expanded))
}

#[tauri::command]
pub fn folder_canvas_count(state: State<LibraryState>, id: Id) -> CommandResult<usize> {
    with_library(&state, |lib| Ok(lib.canvas_count_in_tree(id)))
}

#[tauri::command]
pub fn folder_delete(state: State<LibraryState>, id: Id) -> CommandResult<()> {
    with_library(&state, |lib| lib.delete_folder(id))
}

// ── Recherche et conteneurs ──────────────────────────────────────────────────

#[tauri::command]
pub fn library_search(state: State<LibraryState>, query: String) -> CommandResult<Vec<CanvasEntry>> {
    with_library(&state, |lib| Ok(lib.search(&query)))
}

#[tauri::command]
pub fn library_containers(state: State<LibraryState>, selected: Option<Id>) -> CommandResult<Vec<ContainerRef>> {
    with_library(&state, |lib| Ok(lib.all_containers(selected)))
}

#[tauri::command]
pub fn library_canvases_sharing(state: State<LibraryState>, shared_id: Id) -> CommandResult<Vec<CanvasEntry>> {
    with_library(&state, |lib| Ok(lib.canvases_sharing(shared_id)))
}

/// La page doit avoir enregistré les deux canvas avant.
#[tauri::command]
pub fn container_prepare_insert(
    state: State<LibraryState>,
    source_canvas: Id,
    container: Id,
    target: Id,
    linked: bool,
) -> CommandResult<ContainerInsert> {
    with_library(&state, |lib| lib.prepare_container_insert(source_canvas, container, target, linked))
}

// ── Migration ────────────────────────────────────────────────────────────────

/// Copie la bibliothèque de la version Swift (jamais modifiée) dans le dossier de travail, puis la rouvre.
/// `replace` : l'ancien contenu du dossier de travail part à la corbeille.
#[tauri::command]
pub fn swift_import(
    app: AppHandle,
    state: State<LibraryState>,
    replace: bool,
    language: Language,
) -> CommandResult<SwiftImported> {
    // Fermer la bibliothèque pendant la copie
    *state.0.lock().map_err(|_| "bibliothèque indisponible")? = None;
    let result = import_from(&paths::swift_dir(&app)?, &paths::data_dir(&app)?, replace);
    // Rouvrir dans tous les cas, même si l'import a échoué
    let loaded = load(&app, &state, language)?;
    Ok(SwiftImported { report: result?, library: loaded })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwiftImported {
    report: ImportReport,
    library: LibraryLoaded,
}
