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
use nuvora_storage::media;
use nuvora_storage::web;
use nuvora_storage::{
    fonts, import_from, CanvasSession, ContainerRef, LoadedSettings, Settings, ImportReport, Language, Library, LoadReport, OpenedSession,
    SavedCanvas, SourceStatus,
};
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::paths;
use crate::transcribe;

/// Résultat de la sauvegarde du dossier de la version Swift au démarrage (`paths::prepare_data_dir`) : en cas
/// d'échec, la bibliothèque n'est pas ouverte (rien n'est écrit dans un dossier qu'on n'a pas pu copier)
pub struct Startup(pub Result<Option<std::path::PathBuf>, String>);

/// La bibliothèque ouverte et le canvas ouvert (un seul de chaque, partagés par toutes les commandes)
#[derive(Default)]
pub struct LibraryState(pub(crate) Mutex<Workspace>);

#[derive(Default)]
pub struct Workspace {
    pub(crate) library: Option<Library>,
    /// Canvas ouvert : son document reste ici pendant qu'on l'utilise (étape 3)
    pub(crate) canvas: Option<CanvasSession>,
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
    if let Some(Err(e)) = app.try_state::<Startup>().map(|s| s.0.clone()) {
        return Err(format!("la copie de sécurité de la bibliothèque a échoué, Nuvora ne l'ouvre pas : {e}"));
    }
    let data_dir = paths::data_dir(app)?;
    let (library, report) = Library::open(&data_dir, language)?;
    let loaded = LibraryLoaded {
        version: app.package_info().version.to_string(),
        core_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: data_dir.display().to_string(),
        index: library.index().clone(),
        report,
        // App publiée : elle travaille déjà dans le dossier Swift, rien à proposer d'importer
        swift: if paths::uses_swift_folder() {
            SourceStatus { path: String::new(), exists: false, canvas_count: 0, folder_count: 0, error: None }
        } else {
            SourceStatus::of(&paths::swift_dir(app)?)
        },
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
pub fn library_set_language(app: AppHandle, state: State<LibraryState>, language: Language) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_language(language))?;
    // La boîte de réception a pu changer de nom : la barre latérale est relue
    let _ = app.emit_to("main", "library-changed", ());
    Ok(())
}

/// Toutes les cartes de tous les canvas, des plus récentes aux plus anciennes (le canvas ouvert est enregistré
/// d'abord, pour que ses dernières cartes y soient)
#[tauri::command]
pub fn library_timeline(state: State<LibraryState>) -> CommandResult<Vec<nuvora_storage::TimelineCard>> {
    let mut guard = lock(&state)?;
    let open = guard.canvas.as_ref().map(|s| s.id());
    if let Some(id) = open {
        flush_if_open(&mut guard, &[id])?;
    }
    let library = guard.library.as_mut().ok_or("bibliothèque pas encore chargée")?;
    Ok(library.timeline())
}

/// Boîte de réception (créée vide si besoin), pour l'afficher toujours dans la barre latérale
#[tauri::command]
pub fn library_ensure_inbox(state: State<LibraryState>) -> CommandResult<LibraryIndex> {
    with_library(&state, |lib| {
        lib.ensure_inbox()?;
        Ok(lib.index().clone())
    })
}

/// Une carte complète, pour l'aperçu de la vue chronologique
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardDetail {
    item: nuvora_core::CanvasItem,
    /// Rendu Markdown d'une note ou d'un texte libre (vide sinon)
    blocks: Vec<MarkdownBlock>,
}

#[tauri::command]
pub fn library_card(app: AppHandle, canvas_id: Id, id: Id) -> CommandResult<Option<CardDetail>> {
    let mut locked = crate::external::lock(&app)?;
    let doc = locked.document(canvas_id)?;
    Ok(doc.item(id).map(|item| CardDetail {
        blocks: match item.kind {
            nuvora_core::ItemKind::Note | nuvora_core::ItemKind::Text => NoteMarkdown::blocks(&item.text),
            _ => Vec::new(),
        },
        item: item.clone(),
    }))
}

/// Envoie des éléments du canvas `source` dans le canvas `target`, avec leur contenu, les liens entre eux et leurs
/// fichiers (« Envoyer vers », « Copier vers ») ; `copy` : ils restent aussi dans `source`. Collés sous le contenu
/// de `target`. Renvoie le nombre d'éléments envoyés (racines).
#[tauri::command]
pub fn canvas_send_items(app: AppHandle, source: Id, ids: Vec<Id>, target: Id, copy: bool) -> CommandResult<usize> {
    if source == target {
        return Err("c'est déjà ce canvas".into());
    }
    let mut locked = crate::external::lock(&app)?;
    locked.library().index().canvas(target).ok_or("canvas de destination introuvable")?;
    let content = locked.document(source)?.extract(&ids.iter().copied().collect());
    if content.items.is_empty() {
        return Ok(0);
    }
    let assets: std::collections::HashSet<String> = content.items.iter().flat_map(|i| i.referenced_assets()).collect();
    let (from, to) = (locked.library().assets_dir(source), locked.library().assets_dir(target));
    let _ = std::fs::create_dir_all(&to);
    // Rien n'est retiré du canvas de départ si un fichier n'est pas arrivé
    let failed = nuvora_storage::shared::copy_assets(&assets, &from, &to);
    if let Some(name) = failed.first() {
        return Err(format!("copie de {name} impossible : rien n'a été envoyé"));
    }
    let sent = locked.edit(target, &[CanvasEdit::Paste { content }])?.remove(0).select.map(|s| s.len()).unwrap_or(0);
    if !copy && sent > 0 {
        locked.edit(source, &[CanvasEdit::Delete { ids }])?;
    }
    Ok(sent)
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

/// Exporte un canvas en dossier Markdown dans `destination` (le canvas ouvert est d'abord enregistré).
/// Renvoie le chemin du dossier créé.
#[tauri::command]
pub fn canvas_export_markdown(state: State<LibraryState>, id: Id, destination: String) -> CommandResult<String> {
    flush_if_open(&mut *lock(&state)?, &[id])?;
    with_library(&state, |lib| lib.export_markdown(id, std::path::Path::new(&destination)).map(|p| p.display().to_string()))
}

/// Importe un dossier Markdown comme nouveau canvas
#[tauri::command]
pub fn canvas_import_markdown(state: State<LibraryState>, path: String, folder_id: Option<Id>) -> CommandResult<CanvasEntry> {
    with_library(&state, |lib| lib.import_markdown(std::path::Path::new(&path), folder_id))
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

/// Scène et historique du canvas ouvert, relus après une modification venue d'ailleurs (capture, MCP)
#[tauri::command]
pub fn canvas_refresh(state: State<LibraryState>, id: Id) -> CommandResult<Edited> {
    with_canvas(&state, id, |_, session| {
        let outcome = EditOutcome { changed: false, ..Default::default() };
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

/// Étiquettes posées pour la première fois : inscrites dans la bibliothèque, avec leur couleur d'office
#[tauri::command]
pub fn library_register_tags(state: State<LibraryState>, names: Vec<String>) -> CommandResult<()> {
    with_library(&state, |lib| lib.register_tags(&names))
}

/// Couleur d'une étiquette, pour toute la bibliothèque
#[tauri::command]
pub fn library_set_tag_color(state: State<LibraryState>, name: String, color: ItemColor) -> CommandResult<()> {
    with_library(&state, |lib| lib.set_tag_color(&name, color))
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
    flush_if_open(&mut guard, &[source_canvas, target])?;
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

// ── Fichiers (étape 6a) ──────────────────────────────────────────────────────

/// Résultat d'un import : la nouvelle scène, et les fichiers qui n'ont pas pu être copiés
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    #[serde(flatten)]
    edited: Edited,
    failed: Vec<String>,
}

/// Pose les fichiers copiés dans le canvas ouvert, à partir de ce point (28 points de décalage entre deux), en
/// une seule entrée d'historique
fn place_files(session: &mut CanvasSession, files: &[media::ImportedFile], center_x: f64, center_y: f64) -> EditOutcome {
    let group = format!("import-{}", Id::new());
    let mut created = Vec::new();
    let mut outcome = EditOutcome::default();
    for (file, (x, y)) in files.iter().zip(media::import_positions(center_x, center_y, files.len())) {
        let result = session.apply(&file.edit(x, y), Some(&group));
        outcome.changed |= result.changed;
        created.extend(result.created_item);
    }
    session.close_group();
    // Le dernier importé est sélectionné comme un élément créé ; les autres avec lui
    outcome.created_item = created.last().copied();
    outcome.select = (created.len() > 1).then_some(created);
    outcome
}

/// Importe des fichiers (dialogue, dépôt depuis le Finder) : copiés dans le canvas, qui reste complet même si
/// l'original bouge (`importFiles` en Swift)
#[tauri::command]
pub fn canvas_import_files(
    state: State<LibraryState>,
    id: Id,
    paths: Vec<String>,
    center_x: f64,
    center_y: f64,
) -> CommandResult<Imported> {
    with_canvas(&state, id, |lib, session| {
        let sources: Vec<std::path::PathBuf> = paths.iter().map(std::path::PathBuf::from).collect();
        let (files, failed) = media::import_files(&lib.assets_dir(id), &sources);
        let outcome = place_files(session, &files, center_x, center_y);
        Ok(Imported { edited: Edited { scene: session.scene(), outcome, history: session.history(), undone: None }, failed })
    })
}

/// Fichier collé ou déposé depuis une autre app, sans chemin (une image copiée, une capture d'écran) : ses
/// octets arrivent tels quels ; le canvas, le nom et le point dans les en-têtes `x-canvas`, `x-name` (encodé
/// comme une adresse), `x-center-x` et `x-center-y`.
#[tauri::command]
pub fn canvas_import_data(state: State<LibraryState>, request: tauri::ipc::Request<'_>) -> CommandResult<Edited> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("le contenu du fichier doit arriver en octets".into());
    };
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let id: Id = header("x-canvas").parse().map_err(|_| "canvas inconnu")?;
    let name = media::percent_decode(&header("x-name"));
    let center_x: f64 = header("x-center-x").parse().map_err(|_| "position manquante")?;
    let center_y: f64 = header("x-center-y").parse().map_err(|_| "position manquante")?;
    with_canvas(&state, id, |lib, session| {
        let file = media::import_data(&lib.assets_dir(id), &name, data)?;
        let outcome = place_files(session, std::slice::from_ref(&file), center_x, center_y);
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
    })
}

/// Aperçu d'un lien web (`refreshPreview` en Swift) : la page est lue par `curl` sans bloquer le canvas, puis
/// l'aperçu est posé sur le lien s'il a encore cette adresse (hors historique). `None` : le canvas a été fermé
/// entre-temps ; ses images d'aperçu seront supprimées à sa prochaine ouverture, comme les autres fichiers
/// inutilisés.
#[tauri::command]
pub async fn canvas_link_preview(state: State<'_, LibraryState>, id: Id, item: Id, url: String) -> CommandResult<Option<Edited>> {
    let assets = with_canvas(&state, id, |lib, _| Ok(lib.assets_dir(id)))?;
    let address = url.clone();
    let preview = tauri::async_runtime::spawn_blocking(move || web::fetch_preview(&address, &assets))
        .await
        .map_err(|e| e.to_string())?;
    let applied = with_canvas(&state, id, |_, session| {
        let outcome = session.apply(&CanvasEdit::SetLinkPreview { id: item, url, preview }, None);
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
    });
    Ok(applied.ok())
}

/// Note vocale enregistrée par la page (`addRecording` en Swift) : l'audio arrive en octets (AAC, `.m4a`) ; le
/// canvas, la durée en secondes et le point dans les en-têtes `x-canvas`, `x-duration`, `x-center-x` et `x-center-y`
#[tauri::command]
pub fn canvas_add_recording(state: State<LibraryState>, request: tauri::ipc::Request<'_>) -> CommandResult<Edited> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("l'enregistrement doit arriver en octets".into());
    };
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let id: Id = header("x-canvas").parse().map_err(|_| "canvas inconnu")?;
    let duration: f64 = header("x-duration").parse().unwrap_or(0.0);
    let center_x: f64 = header("x-center-x").parse().map_err(|_| "position manquante")?;
    let center_y: f64 = header("x-center-y").parse().map_err(|_| "position manquante")?;
    with_canvas(&state, id, |lib, session| {
        let file = media::import_recording(&lib.assets_dir(id), data, duration)?;
        let outcome = place_files(session, std::slice::from_ref(&file), center_x, center_y);
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
    })
}

/// Transcrit une note vocale sur le Mac (`transcribe` en Swift), dans la langue des réglages, sans bloquer le
/// canvas ; la transcription est posée hors historique. Erreur : un code (`denied`, `unavailable`,
/// `onDeviceUnsupported`, `empty`) que la page traduit, ou le message de macOS. `None` : canvas fermé entre-temps.
#[tauri::command]
pub async fn canvas_transcribe(
    state: State<'_, LibraryState>,
    settings_state: State<'_, SettingsState>,
    id: Id,
    item: Id,
) -> CommandResult<Option<Edited>> {
    let path = with_canvas(&state, id, |lib, session| {
        let asset = session.file().document.item(item).and_then(|i| i.asset.clone()).ok_or("note vocale introuvable")?;
        Ok(lib.assets_dir(id).join(asset))
    })?;
    let choice = settings(&settings_state).transcription_locale;
    let locale = (!choice.is_empty() && choice != "system").then_some(choice);
    let transcript = tauri::async_runtime::spawn_blocking(move || transcribe::transcribe(&path, locale.as_deref()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.code())?;
    let applied = with_canvas(&state, id, |_, session| {
        let outcome = session.apply(&CanvasEdit::SetTranscript { id: item, transcript }, None);
        Ok(Edited { scene: session.scene(), outcome, history: session.history(), undone: None })
    });
    Ok(applied.ok())
}

/// Contenu d'un fichier du canvas ouvert, en octets (la page décode l'audio d'une note vocale pour sa forme d'onde).
/// Seulement un nom de fichier d'`assets/`, sans chemin.
#[tauri::command]
pub fn canvas_asset_bytes(state: State<LibraryState>, id: Id, asset: String) -> CommandResult<Response> {
    if asset.is_empty() || asset.contains(['/', '\\']) || asset.starts_with('.') {
        return Err(format!("nom de fichier refusé : {asset}"));
    }
    let path = with_canvas(&state, id, |lib, _| Ok(lib.assets_dir(id).join(&asset)))?;
    std::fs::read(&path).map(Response::new).map_err(|e| format!("{} : {e}", path.display()))
}

/// Ouvre Réglages Système sur l'autorisation du micro (`microphone`) ou de la reconnaissance vocale (`speech`)
#[tauri::command]
pub fn open_privacy_settings(pane: String) -> CommandResult<()> {
    let anchor = match pane.as_str() {
        "microphone" => "Privacy_Microphone",
        "speech" => "Privacy_SpeechRecognition",
        "accessibility" => "Privacy_Accessibility",
        "automation" => "Privacy_Automation",
        _ => return Err(format!("réglage inconnu : {pane}")),
    };
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{anchor}");
    let ok = std::process::Command::new("/usr/bin/open").arg(&url).status().is_ok_and(|s| s.success());
    ok.then_some(()).ok_or_else(|| "impossible d'ouvrir Réglages Système".into())
}

/// Texte du presse-papiers (fenêtre « Ajouter un lien » : proposé s'il contient une adresse). Lu par `pbpaste`
/// pour éviter la bulle « Coller » que WebKit montre quand la page lit le presse-papiers elle-même.
#[tauri::command]
pub fn clipboard_text() -> CommandResult<String> {
    let output = std::process::Command::new("/usr/bin/pbpaste").output().map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Ouvre un fichier avec l'app par défaut
#[tauri::command]
pub fn open_path(path: String) -> CommandResult<()> {
    let ok = std::process::Command::new("/usr/bin/open").arg(&path).status().is_ok_and(|s| s.success());
    ok.then_some(()).ok_or_else(|| format!("impossible d'ouvrir {path}"))
}

/// Aperçu rapide de macOS (`qlmanage -p`), pour les documents que la page ne sait pas montrer
#[tauri::command]
pub fn quick_look(path: String) -> CommandResult<()> {
    std::process::Command::new("/usr/bin/qlmanage")
        .args(["-p", &path])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Enregistre une copie d'un fichier ailleurs (`exportFile`) ; le fichier visé est remplacé
#[tauri::command]
pub fn export_file(from: String, to: String) -> CommandResult<()> {
    let target = std::path::Path::new(&to);
    if target.is_dir() {
        return Err(format!("{to} est un dossier"));
    }
    nuvora_storage::fsutil::copy_atomic(std::path::Path::new(&from), target)
}

/// Miniature d'un document (première page d'un PDF, d'un fichier Word, Keynote…) par Quick Look, au plus
/// `size` pixels de côté ; gardée dans le cache tant que le fichier ne change pas. `None` : pas de miniature.
#[tauri::command]
pub async fn media_thumbnail(app: AppHandle, path: String, size: u32) -> CommandResult<Option<String>> {
    let size = size.clamp(64, 2048);
    let out = paths::thumbnails_dir(&app)?.join(size.to_string());
    tauri::async_runtime::spawn_blocking(move || -> CommandResult<Option<String>> {
        let source = std::path::PathBuf::from(&path);
        let name = source.file_name().and_then(|n| n.to_str()).ok_or("chemin sans nom")?.to_string();
        let thumbnail = out.join(format!("{name}.png"));
        let modified = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if thumbnail.exists() && modified(&thumbnail) >= modified(&source) {
            return Ok(Some(thumbnail.display().to_string()));
        }
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let made = std::process::Command::new("/usr/bin/qlmanage")
            .args(["-t", "-s", &size.to_string(), "-o"])
            .arg(&out)
            .arg(&source)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        Ok((made && thumbnail.exists()).then(|| thumbnail.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ── Réglages (étape 5d) ──────────────────────────────────────────────────────

/// Réglages en cours (`settings.json`), gardés ici pour les commandes qui en dépendent (afficher un fichier)
#[derive(Default)]
pub struct SettingsState(pub(crate) Mutex<Settings>);

fn settings(state: &State<SettingsState>) -> Settings {
    state.0.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Lit les réglages (au lancement, avant d'afficher la page). Au premier lancement, ceux de la version Swift.
#[tauri::command]
pub fn settings_load(app: AppHandle, state: State<SettingsState>) -> CommandResult<LoadedSettings> {
    let loaded = Settings::load(&paths::data_dir(&app)?, Some(&paths::swift_prefs(&app)?))?;
    *state.0.lock().map_err(|_| "réglages indisponibles")? = loaded.settings.clone();
    crate::capture::sync(&app, &loaded.settings);
    crate::mcp::sync(&app, &loaded.settings);
    Ok(loaded)
}

/// Enregistre tous les réglages (la page envoie l'ensemble après chaque changement)
#[tauri::command]
pub fn settings_save(app: AppHandle, state: State<SettingsState>, settings: Settings) -> CommandResult<()> {
    settings.save(&paths::data_dir(&app)?)?;
    crate::capture::sync(&app, &settings);
    crate::mcp::sync(&app, &settings);
    // La fenêtre de capture reste chargée (masquée) : langue, thème et police y suivent aussi
    let _ = app.emit_to("capture", "settings-changed", &settings);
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
