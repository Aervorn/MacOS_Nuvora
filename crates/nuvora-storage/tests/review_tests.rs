//! Tests de la revue de décembre 2026 (0.5.1).

use std::fs;
use std::path::Path;

use nuvora_core::{json, CanvasDocument, CanvasEdit, CanvasFile, CanvasItem, Id, ItemKind, Rect, Viewport};
use nuvora_storage::{Language, Library};

fn open(dir: &Path) -> Library {
    Library::open(dir, Language::Fr).unwrap().0
}

fn read_file(lib: &Library, id: Id) -> CanvasFile {
    json::from_slice(&fs::read(lib.canvas_file(id)).unwrap()).unwrap()
}

/// Un conteneur (0, 0, 400 × 300) avec une note dedans
fn with_container() -> (CanvasDocument, Id) {
    let mut container = CanvasItem::new(ItemKind::Container, Rect::new(0.0, 0.0, 400.0, 300.0));
    container.text = "Courses".into();
    let id = container.id;
    let mut note = CanvasItem::new(ItemKind::Note, Rect::new(40.0, 80.0, 120.0, 60.0));
    note.text = "du pain".into();
    note.parent_id = Some(id);
    (CanvasDocument { items: vec![container, note], connections: Vec::new() }, id)
}

/// Dupliquer un conteneur synchronisé donne une copie indépendante : à la réouverture, l'original garde son contenu
#[test]
fn duplicating_a_synced_container_keeps_both_contents() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let (doc, container) = with_container();
    let a = lib.create_canvas(Some("A".into()), None, doc).unwrap();
    let b = lib.create_canvas(Some("B".into()), None, CanvasDocument::default()).unwrap();
    lib.prepare_container_insert(a.id, container, b.id, true).unwrap();

    let (mut session, _) = lib.open_session(a.id).unwrap();
    session.apply(&CanvasEdit::Duplicate { ids: vec![container] }, None);
    lib.save_session(&mut session).unwrap();
    // Le contenu change dans une copie puis l'autre : publications, puis relecture
    let (session, _) = lib.open_session(a.id).unwrap();
    let doc = &session.file().document;
    let containers: Vec<_> = doc.items.iter().filter(|i| i.is_container()).collect();
    assert_eq!(containers.len(), 2);
    for c in containers {
        assert_eq!(doc.children(c.id).len(), 1, "le conteneur {} a perdu son contenu", c.id);
    }
}

/// Canvas d'avant la 0.5.1, avec deux conteneurs synchronisés sur le même contenu : aucun n'est vidé à l'ouverture
#[test]
fn an_old_canvas_with_two_containers_on_the_same_content_keeps_both() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let (doc, container) = with_container();
    let a = lib.create_canvas(Some("A".into()), None, doc).unwrap();
    let b = lib.create_canvas(Some("B".into()), None, CanvasDocument::default()).unwrap();
    let shared = lib.prepare_container_insert(a.id, container, b.id, true).unwrap().shared_id;

    let mut file = read_file(&lib, a.id);
    let copies = file.document.duplicate(&[container].into(), nuvora_core::geometry::Size::new(24.0, 24.0));
    let copy = copies.into_iter().next().unwrap();
    file.document.item_mut(copy).unwrap().shared_id = shared; // comme avant la 0.5.1
    lib.save_canvas(a.id, file, true).unwrap();

    let doc = lib.open_canvas(a.id).unwrap().file.document;
    assert_eq!(doc.children(container).len(), 1);
    assert_eq!(doc.children(copy).len(), 1);
    assert_eq!(doc.item(container).unwrap().shared_id, shared);
    assert_eq!(doc.item(copy).unwrap().shared_id, None);
}

/// La transcription d'une note vocale (une seule ligne) se voit dans la chronologie
#[test]
fn timeline_shows_the_transcript_of_a_voice_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let mut voice = CanvasItem::new(ItemKind::Voice, Rect::new(0.0, 0.0, 300.0, 150.0));
    voice.transcript = Some("Penser à rappeler le garage.".into());
    let doc = CanvasDocument { items: vec![voice], connections: Vec::new() };
    lib.create_canvas(Some("Voix".into()), None, doc).unwrap();
    let card = lib.timeline().into_iter().find(|c| c.kind == ItemKind::Voice).unwrap();
    assert_eq!(card.excerpt, "Penser à rappeler le garage.");
}

/// Annuler une modification faite avant la fin d'une transcription ne perd pas la transcription
#[test]
fn undo_keeps_what_arrived_silently() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let voice = CanvasItem::new(ItemKind::Voice, Rect::new(0.0, 0.0, 300.0, 150.0));
    let id = voice.id;
    let entry = lib.create_canvas(Some("Voix".into()), None, CanvasDocument { items: vec![voice], connections: Vec::new() }).unwrap();
    let (mut session, _) = lib.open_session(entry.id).unwrap();
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 50.0, dy: 0.0 }, None);
    session.apply(&CanvasEdit::SetTranscript { id, transcript: "bonjour".into() }, None);
    session.undo().unwrap();
    let item = session.file().document.item(id).unwrap();
    assert_eq!(item.frame.x, 0.0);
    assert_eq!(item.transcript.as_deref(), Some("bonjour"));
}

/// Étiquettes réécrites par Obsidian (une par ligne) : gardées à la réimportation
#[test]
fn import_reads_tags_written_one_per_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(&dir.path().join("lib"));
    let source = dir.path().join("Notes");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("idée.md"), "---\ntags:\n  - maison\n  - \"à faire\"\nalias: x\n---\n\n# Idée\ntexte\n").unwrap();
    // Une note qui porte le nom du dossier est une note comme une autre
    fs::write(source.join("Notes.md"), "# Notes\nune vraie note\n").unwrap();
    let entry = lib.import_markdown(&source, None).unwrap();
    let doc = read_file(&lib, entry.id).document;
    assert_eq!(doc.items.len(), 2);
    let idea = doc.items.iter().find(|i| i.text.contains("Idée")).unwrap();
    assert_eq!(idea.tags, vec!["maison".to_string(), "à faire".to_string()]);
}

/// Un enregistrement raté garde le canvas « à enregistrer »
#[test]
fn a_failed_save_can_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let (doc, container) = with_container();
    let entry = lib.create_canvas(Some("A".into()), None, doc).unwrap();
    let (mut session, _) = lib.open_session(entry.id).unwrap();
    session.set_viewport(Viewport { offset_x: 0.0, offset_y: 0.0, zoom: 1.0 }).unwrap();
    session.apply(&CanvasEdit::Rename { id: container, name: "Marché".into() }, None);
    let folder = lib.canvas_dir(entry.id);
    let away = dir.path().join("ailleurs");
    fs::rename(&folder, &away).unwrap();
    fs::write(&folder, b"").unwrap(); // un fichier à la place du dossier : l'écriture échoue
    assert!(lib.save_session(&mut session).is_err());
    assert!(session.is_dirty());
    fs::remove_file(&folder).unwrap();
    fs::rename(&away, &folder).unwrap();
    lib.save_session(&mut session).unwrap();
    assert_eq!(read_file(&lib, entry.id).document.item(container).unwrap().text, "Marché");
}

/// La boîte de réception prend le nom de la langue choisie, tout de suite et au lancement, sauf si on l'a renommée
#[test]
fn the_inbox_name_follows_the_language() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let inbox = lib.ensure_inbox().unwrap();
    let name = |lib: &Library| lib.index().canvas(inbox).unwrap().name.clone();
    assert_eq!(name(&lib), "Boîte de réception");
    lib.set_language(Language::En).unwrap();
    assert_eq!(name(&lib), "Inbox");
    // Au lancement, dans l'autre langue
    let mut lib = Library::open(dir.path(), Language::Fr).unwrap().0;
    assert_eq!(name(&lib), "Boîte de réception");
    // Renommée : on n'y touche plus
    lib.rename_canvas(inbox, "À trier").unwrap();
    lib.set_language(Language::En).unwrap();
    assert_eq!(name(&lib), "À trier");
}
