//! Commandes Tauri appelées par la page (`src/lib/ipc.ts`). Elles ne font que relayer `nuvora-storage` :
//! toute la logique est dans les crates, testées à part.
//!
//! Les arguments arrivent en camelCase depuis la page (`folderId` → `folder_id`).

use std::sync::Mutex;

use nuvora_core::markdown::{Edit as MarkdownEdit, NoteMarkdown, TextRange};
use nuvora_core::{
    MarkdownBlock,
    CanvasEdit, CanvasEntry, CanvasScene, EditOutcome, HistoryState, Id, InspectTarget, Inspection, ItemColor, LibraryFolder,
    LibraryIndex, Viewport,
};
use nuvora_storage::files::{self, FileViewer};
use nuvora_storage::{
    fonts, import_from, CanvasSession, ContainerRef, LoadedSettings, Settings, ImportReport, Language, Library, LoadReport, OpenedSession,
    SavedCanvas, SourceStatus,
};
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, State};

use crate::paths;

/// La bibliothèque ouverte et le canvas ouvert (un seul de chaque, partagés par toutes les commandes)
#[derive(Default)]
pub struct LibraryState(Mutex<Workspace>);

#[derive(Default)]
pub struct Workspace {
    library: Option<Library>,
    /// Canvas ouvert : son document reste ici pendant qu'on l'utilise (étape 3)
    canvas: Option<CanvasSession>,
}

type CommandResult<T> = Result<T, String>;

fn lock<'a>(state: &'a State<LibraryState>) -> CommandResult<std::sync::MutexGuard<'a, Workspace>> {
    state.0.lock().map_err(|_| "bibliothèque indisponible".to_string())
}

/// Exécute `f` sur la bibliothèque ouverte
fn with_library<T>(state: &State<LibraryState>, f: impl FnOnce(&mut Library) -> CommandResult<T>) -> CommandResult<T> {
    let mut guard = lock(state)?;
    let library = guard.library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    f(library)
}

/// Exécute `f` sur le canvas ouvert, qui doit être `id` (la page a pu changer de canvas entre-temps)
fn with_canvas<T>(
    state: &State<LibraryState>,
    id: Id,
    f: impl FnOnce(&mut Library, &mut CanvasSession) -> CommandResult<T>,
) -> CommandResult<T> {
    let mut guard = lock(state)?;
    let Workspace { library, canvas } = &mut *guard;
    let library = library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    let session = canvas.as_mut().filter(|s| s.id() == id).ok_or("ce canvas n'est plus ouvert")?;
    f(library, session)
}

/// Avant de lire un canvas sur le disque (dupliquer, copier un conteneur), y écrire le canvas ouvert
fn flush_if_open(workspace: &mut Workspace, ids: &[Id]) -> CommandResult<()> {
    let Workspace { library, canvas } = workspace;
    if let (Some(library), Some(session)) = (library.as_mut(), canvas.as_mut()) {
        if ids.contains(&session.id()) {
            library.save_session(session)?;
        }
    }
    Ok(())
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
    *lock(state)? = Workspace { library: Some(library), canvas: None };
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

/// Le canvas ouvert est d'abord enregistré, pour que la copie ait son dernier état.
#[tauri::command]
pub fn canvas_duplicate(state: State<LibraryState>, id: Id) -> CommandResult<CanvasEntry> {
    flush_if_open(&mut *lock(&state)?, &[id])?;
    with_library(&state, |lib| lib.duplicate_canvas(id))
}

#[tauri::command]
pub fn canvas_delete(state: State<LibraryState>, id: Id) -> CommandResult<()> {
    let mut guard = lock(&state)?;
    let library = guard.library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    library.delete_canvas(id)?;
    // Plus rien à enregistrer pour ce canvas
    if guard.canvas.as_ref().is_some_and(|s| s.id() == id) {
        guard.canvas = None;
    }
    Ok(())
}

#[tauri::command]
pub fn canvas_set_icon(state: State<LibraryState>, id: Id, icon: Option<String>) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_canvas_icon(id, icon))
}

#[tauri::command]
pub fn canvas_set_color(state: State<LibraryState>, id: Id, color: Option<ItemColor>) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_canvas_color(id, color))
}

/// À la sortie de l'app (⌘Q) : le canvas ouvert est enregistré une dernière fois. La page enregistre déjà
/// la vue 600 ms après chaque mouvement et à la fermeture de la fenêtre ; ceci couvre le reste.
pub fn save_on_exit(state: &LibraryState) {
    let Ok(mut guard) = state.0.lock() else { return };
    let Workspace { library, canvas } = &mut *guard;
    if let (Some(library), Some(session)) = (library.as_mut(), canvas.as_mut()) {
        if let Err(e) = library.save_session(session) {
            eprintln!("Nuvora : canvas non enregistré à la sortie : {e}");
        }
    }
}

/// Ouvre un canvas : il devient le canvas ouvert (le précédent doit avoir été enregistré par la page).
/// Un canvas illisible n'est pas ouvert, et le canvas ouvert est alors fermé.
#[tauri::command]
pub fn canvas_open(state: State<LibraryState>, id: Id) -> CommandResult<OpenedSession> {
    let mut guard = lock(&state)?;
    guard.canvas = None;
    let library = guard.library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    let (session, opened) = library.open_session(id)?;
    guard.canvas = Some(session);
    Ok(opened)
}

/// Scène à dessiner du canvas ouvert
#[tauri::command]
pub fn canvas_scene(state: State<LibraryState>, id: Id) -> CommandResult<CanvasScene> {
    with_canvas(&state, id, |_, session| Ok(session.scene()))
}

/// Enregistre le canvas ouvert avec la position de la vue que la page envoie (peu après le dernier
/// mouvement ou la dernière modification, et avant de changer de canvas). Le contenu n'est réécrit dans la
/// bibliothèque (date, nombre de cartes) que s'il a changé.
#[tauri::command]
pub fn canvas_save(state: State<LibraryState>, id: Id, viewport: Viewport) -> CommandResult<SavedCanvas> {
    with_canvas(&state, id, |lib, session| {
        session.set_viewport(viewport)?;
        lib.save_session(session)
    })
}

/// Modification du canvas ouvert, à la fin d'un geste ; renvoie la nouvelle scène. Les modifications d'un
/// même `group` (saisie d'un texte…) ne font qu'une entrée dans l'historique.
#[tauri::command]
pub fn canvas_edit(state: State<LibraryState>, id: Id, edit: CanvasEdit, group: Option<String>) -> CommandResult<Edited> {
    with_canvas(&state, id, |_, session| {
        let outcome = session.apply(&edit, group.as_deref());
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
    })
}

/// ⌘Z sur le canvas ouvert
#[tauri::command]
pub fn canvas_undo(state: State<LibraryState>, id: Id) -> CommandResult<Edited> {
    with_canvas(&state, id, |_, session| {
        let undone = session.undo();
        let outcome = EditOutcome { changed: undone.is_some(), ..Default::default() };
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone })
    })
}

/// ⇧⌘Z sur le canvas ouvert
#[tauri::command]
pub fn canvas_redo(state: State<LibraryState>, id: Id) -> CommandResult<Edited> {
    with_canvas(&state, id, |_, session| {
        let redone = session.redo();
        let outcome = EditOutcome { changed: redone.is_some(), ..Default::default() };
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: redone })
    })
}

/// Fin d'un geste continu : la suite fera une nouvelle entrée dans l'historique
#[tauri::command]
pub fn canvas_end_group(state: State<LibraryState>, id: Id) -> CommandResult<()> {
    with_canvas(&state, id, |_, session| {
        session.close_group();
        Ok(())
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edited {
    scene: CanvasScene,
    outcome: EditOutcome,
    history: HistoryState,
    /// Modification annulée ou rétablie (`canvas_undo`, `canvas_redo`)
    undone: Option<String>,
}

/// Panneau de détails : un élément ou un lien du canvas ouvert (`None` : il n'existe plus)
#[tauri::command]
pub fn canvas_inspect(state: State<LibraryState>, id: Id, target: InspectTarget) -> CommandResult<Option<Inspection>> {
    with_canvas(&state, id, |lib, session| {
        let mut inspection = session.file().document.inspect(target);
        if let Some(Inspection::Item(item)) = inspection.as_mut() {
            // Canvas où l'élément apparaît : ceux qui partagent son conteneur, sinon le canvas ouvert
            let sharing = item.shared_id.map(|s| lib.canvases_sharing(s)).unwrap_or_default();
            item.canvases = if sharing.is_empty() {
                lib.index().canvases.iter().filter(|c| c.id == id).cloned().collect()
            } else {
                sharing
            };
        }
        Ok(inspection)
    })
}

/// Rendu Markdown d'un texte (aperçu de l'éditeur complet)
#[tauri::command]
pub fn markdown_blocks(text: String) -> Vec<MarkdownBlock> {
    NoteMarkdown::blocks(&text)
}

/// Mise en forme de la barre Markdown : nouveau texte et sélection à rétablir (en unités UTF-16, comme
/// `selectionStart` / `selectionEnd` d'un champ de texte)
#[tauri::command]
pub fn markdown_apply(edit: MarkdownEdit, text: String, selection: TextRange, placeholder: String) -> Formatted {
    let (text, selection) = NoteMarkdown::apply(&edit, &text, selection, &placeholder);
    Formatted { text, selection }
}

#[derive(Serialize)]
pub struct Formatted {
    text: String,
    selection: TextRange,
}

/// Ferme le canvas ouvert (aucun canvas sélectionné)
#[tauri::command]
pub fn canvas_close(state: State<LibraryState>) -> CommandResult<()> {
    lock(&state)?.canvas = None;
    Ok(())
}

/// Développement seulement (refusée dans l'app empaquetée) : crée un canvas d'environ `count` éléments
/// pour tester la fluidité
#[tauri::command]
pub fn dev_create_stress_canvas(state: State<LibraryState>, count: usize) -> CommandResult<CanvasEntry> {
    if !cfg!(debug_assertions) {
        return Err("réservé au développement".into());
    }
    with_library(&state, |lib| {
        let name = format!("Test {count} éléments");
        lib.create_canvas(Some(name), None, nuvora_storage::dev::stress_document(count))
    })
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

/// Le canvas ouvert est d'abord enregistré s'il est l'un des deux.
/// Ajoute au canvas ouvert (`target`) un conteneur d'un autre canvas, centré sur (`center_x`, `center_y`) :
/// synchronisé avec l'original (`linked`) ou copie indépendante. Les deux canvas sont enregistrés d'abord
/// s'ils sont ouverts ; le contenu ne passe pas par la page.
#[tauri::command]
pub fn container_insert(
    state: State<LibraryState>,
    source_canvas: Id,
    container: Id,
    target: Id,
    linked: bool,
    center_x: f64,
    center_y: f64,
) -> CommandResult<Edited> {
    let mut guard = lock(&state)?;
    flush_if_open(&mut *guard, &[source_canvas, target])?;
    let Workspace { library, canvas } = &mut *guard;
    let library = library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    let session = canvas.as_mut().filter(|s| s.id() == target).ok_or("ce canvas n'est plus ouvert")?;
    let insert = library.prepare_container_insert(source_canvas, container, target, linked)?;
    let edit = CanvasEdit::InsertContainer {
        center_x,
        center_y,
        content: insert.content,
        shared_id: insert.shared_id,
        stamp: insert.stamp,
    };
    let outcome = session.apply(&edit, None);
    Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
}

/// Image choisie comme icône d'un canvas : copiée dans le dossier des icônes. Renvoie son nom.
#[tauri::command]
pub fn canvas_import_icon(state: State<LibraryState>, id: Id, path: String) -> CommandResult<String> {
    with_library(&state, |lib| lib.import_canvas_icon(id, std::path::Path::new(&path)))
}

/// Contenu d'une image d'icône (`file:<nom>`), en octets bruts
#[tauri::command]
pub fn library_icon(state: State<LibraryState>, name: String) -> CommandResult<Response> {
    let path = with_library(&state, |lib| lib.icon_path(&name).ok_or_else(|| format!("icône introuvable : {name}")))?;
    std::fs::read(&path).map(Response::new).map_err(|e| format!("{} : {e}", path.display()))
}

// ── Réglages (étape 5d) ──────────────────────────────────────────────────────

/// Réglages en cours (`settings.json`), gardés ici pour les commandes qui en dépendent (afficher un fichier)
#[derive(Default)]
pub struct SettingsState(Mutex<Settings>);

fn settings(state: &State<SettingsState>) -> Settings {
    state.0.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Lit les réglages (au lancement, avant d'afficher la page). Au premier lancement, ceux de la version Swift.
#[tauri::command]
pub fn settings_load(app: AppHandle, state: State<SettingsState>) -> CommandResult<LoadedSettings> {
    let loaded = Settings::load(&paths::data_dir(&app)?, Some(&paths::swift_prefs(&app)?))?;
    *state.0.lock().map_err(|_| "réglages indisponibles")? = loaded.settings.clone();
    Ok(loaded)
}

/// Enregistre tous les réglages (la page envoie l'ensemble après chaque changement)
#[tauri::command]
pub fn settings_save(app: AppHandle, state: State<SettingsState>, settings: Settings) -> CommandResult<()> {
    settings.save(&paths::data_dir(&app)?)?;
    *state.0.lock().map_err(|_| "réglages indisponibles")? = settings;
    Ok(())
}

/// Familles de polices installées sur le Mac
#[tauri::command]
pub async fn font_families(app: AppHandle) -> CommandResult<Vec<String>> {
    let dirs = fonts::font_dirs(&paths::home_dir(&app)?);
    // Quelques centaines de fichiers : hors du fil principal
    tauri::async_runtime::spawn_blocking(move || fonts::families(&dirs)).await.map_err(|e| e.to_string())
}

/// App qui montre les fichiers, pour les réglages et les libellés « Afficher dans … »
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileManagerInfo {
    /// App utilisée avec les réglages actuels (« Finder », « Path Finder »…)
    name: String,
    /// Remplaçant du Finder déclaré dans macOS (`None` : aucun)
    detected: Option<String>,
}

/// Nom d'une app d'après son identifiant (Spotlight), sinon l'identifiant lui-même
fn bundle_name(id: &str) -> String {
    std::process::Command::new("/usr/bin/mdfind")
        .arg(format!("kMDItemCFBundleIdentifier == '{}'", id.replace('\'', "")))
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.lines().next().map(|line| files::app_name(std::path::Path::new(line))))
        .unwrap_or_else(|| id.to_string())
}

#[tauri::command]
pub fn file_manager_info(app: AppHandle, state: State<SettingsState>) -> CommandResult<FileManagerInfo> {
    let global = paths::global_prefs(&app)?;
    let detected = files::detected_viewer(&global).map(|id| bundle_name(&id));
    let name = match files::viewer(&settings(&state), &global) {
        FileViewer::Finder => "Finder".to_string(),
        FileViewer::App(path) => files::app_name(&path),
        FileViewer::Bundle(id) => bundle_name(&id),
    };
    Ok(FileManagerInfo { name, detected })
}

/// Montre un fichier ou un dossier dans le Finder, ou dans l'app qui le remplace (`FileManagerApp.reveal`).
/// Si l'autre app échoue, le Finder prend le relais.
#[tauri::command]
pub fn reveal_path(app: AppHandle, state: State<SettingsState>, path: String) -> CommandResult<()> {
    let target = std::path::PathBuf::from(&path);
    let viewer = files::viewer(&settings(&state), &paths::global_prefs(&app)?);
    let open = |viewer: &FileViewer| {
        std::process::Command::new("/usr/bin/open").args(files::open_arguments(viewer, &target)).status().is_ok_and(|s| s.success())
    };
    if open(&viewer) || (viewer != FileViewer::Finder && open(&FileViewer::Finder)) {
        Ok(())
    } else {
        Err(format!("impossible d'afficher {path}"))
    }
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
    // Fermer la bibliothèque (et le canvas ouvert) pendant la copie
    *lock(&state)? = Workspace::default();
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
