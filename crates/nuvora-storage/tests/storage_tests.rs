//! Tests du stockage sur des dossiers temporaires : rien ne touche aux vraies données.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use nuvora_core::{json, CanvasDocument, CanvasFile, CanvasItem, Id, ItemKind, Rect};
use nuvora_storage::{fsutil, import_from, Language, Library, SourceStatus};

fn open(dir: &Path) -> Library {
    Library::open(dir, Language::Fr).unwrap().0
}

fn note(text: &str, x: f64) -> CanvasItem {
    let mut item = CanvasItem::new(ItemKind::Note, Rect::new(x, 0.0, 100.0, 60.0));
    item.text = text.into();
    item
}

fn read_file(lib: &Library, id: Id) -> CanvasFile {
    json::from_slice(&fs::read(lib.canvas_file(id)).unwrap()).unwrap()
}

#[test]
fn first_launch_creates_the_welcome_canvas() {
    let dir = tempfile::tempdir().unwrap();
    let (lib, report) = Library::open(dir.path(), Language::Fr).unwrap();
    assert!(report.welcome_created);
    assert_eq!(lib.index().canvases.len(), 1);
    let entry = &lib.index().canvases[0];
    assert_eq!(entry.name, "Bienvenue");
    assert_eq!(entry.card_count, Some(4));
    let file = read_file(&lib, entry.id);
    assert_eq!(file.document.items.len(), 5); // 4 notes + le conteneur « Pour commencer »
    assert_eq!(file.document.connections.len(), 3);
    assert!(file.viewport.is_none()); // jamais ouvert : la vue s'ajustera au contenu
    assert!(lib.index_path().exists());

    // Deuxième lancement : rien de recréé
    let (lib, report) = Library::open(dir.path(), Language::En).unwrap();
    assert!(!report.welcome_created);
    assert_eq!(lib.index().canvases.len(), 1);
}

#[test]
fn welcome_canvas_in_english() {
    let dir = tempfile::tempdir().unwrap();
    let lib = Library::open(dir.path(), Language::En).unwrap().0;
    let entry = &lib.index().canvases[0];
    assert_eq!(entry.name, "Welcome");
    let file = read_file(&lib, entry.id);
    assert!(file.document.items.iter().any(|i| i.text == "Getting started"));
}

#[test]
fn unreadable_library_is_set_aside_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("library.json"), b"{ pas du json").unwrap();
    let (lib, report) = Library::open(dir.path(), Language::Fr).unwrap();
    let aside = report.set_aside.expect("fichier mis de côté");
    assert_eq!(fs::read(dir.path().join(&aside)).unwrap(), b"{ pas du json");
    assert!(report.welcome_created);
    assert_eq!(lib.index().canvases.len(), 1);
}

#[test]
fn canvases_whose_folder_disappeared_leave_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let gone = lib.create_canvas(Some("Disparu".into()), None, CanvasDocument::default()).unwrap();
    fs::remove_dir_all(lib.canvas_dir(gone.id)).unwrap();
    let (lib, report) = Library::open(dir.path(), Language::Fr).unwrap();
    assert_eq!(report.missing_canvases, vec!["Disparu".to_string()]);
    assert!(lib.index().canvas(gone.id).is_none());
}

#[test]
fn canvas_life_cycle() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let folder = lib.create_folder(None, None).unwrap();
    assert_eq!(folder.name, "Nouveau dossier");
    let a = lib.create_canvas(None, Some(folder.id), CanvasDocument::default()).unwrap();
    let b = lib.create_canvas(None, Some(folder.id), CanvasDocument::default()).unwrap();
    assert_eq!((a.name.as_str(), b.name.as_str()), ("Nouveau canvas", "Nouveau canvas 2"));

    lib.rename_canvas(a.id, "  Cuisine  ").unwrap();
    lib.rename_canvas(a.id, "   ").unwrap(); // nom vide : ignoré
    assert_eq!(lib.index().canvas(a.id).unwrap().name, "Cuisine");

    fs::write(lib.assets_dir(a.id).join("photo.png"), b"png").unwrap();
    let copy = lib.duplicate_canvas(a.id).unwrap();
    assert_eq!(copy.name, "Cuisine (copie)");
    assert_eq!(fs::read(lib.assets_dir(copy.id).join("photo.png")).unwrap(), b"png");

    lib.move_canvas(copy.id, None).unwrap();
    assert_eq!(lib.index().canvas(copy.id).unwrap().folder_id, None);

    lib.delete_canvas(b.id).unwrap();
    assert!(!lib.canvas_dir(b.id).exists());
    assert!(lib.index().canvas(b.id).is_none());

    // Tout est bien dans library.json
    let reopened = open(dir.path());
    assert_eq!(reopened.index(), lib.index());
}

#[test]
fn folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let root = lib.create_folder(Some("Projets".into()), None).unwrap();
    let child = lib.create_folder(Some("Maison".into()), Some(root.id)).unwrap();
    assert!(lib.move_folder(root.id, Some(child.id)).is_err());
    assert!(lib.move_folder(root.id, Some(root.id)).is_err());
    lib.set_folder_expanded(root.id, false).unwrap();
    let canvas = lib.create_canvas(None, Some(child.id), CanvasDocument::default()).unwrap();
    // Créer dans un sous-dossier ne rouvre que ce sous-dossier
    assert!(!lib.index().folder(root.id).unwrap().is_expanded);
    assert_eq!(lib.canvas_count_in_tree(root.id), 1);

    lib.delete_folder(root.id).unwrap();
    assert!(lib.index().folders.is_empty());
    assert!(lib.index().canvas(canvas.id).is_none());
    assert!(!lib.canvas_dir(canvas.id).exists());
}

#[test]
fn unreadable_canvas_is_not_opened_and_not_touched() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let id = lib.index().canvases[0].id;
    fs::write(lib.canvas_file(id), b"abime").unwrap();
    let error = lib.open_canvas(id).unwrap_err();
    assert!(error.contains("ne peut pas être ouvert"));
    assert_eq!(fs::read(lib.canvas_file(id)).unwrap(), b"abime");
}

#[test]
fn opening_prunes_unused_assets() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let mut doc = CanvasDocument::default();
    let mut image = CanvasItem::new(ItemKind::Image, Rect::new(0.0, 0.0, 100.0, 100.0));
    image.asset = Some("used.png".into());
    doc.items.push(image);
    let entry = lib.create_canvas(None, None, doc).unwrap();
    let assets = lib.assets_dir(entry.id);
    for name in ["used.png", "orphan.png", ".DS_Store"] {
        fs::write(assets.join(name), b"x").unwrap();
    }
    let opened = lib.open_canvas(entry.id).unwrap();
    assert_eq!(opened.pruned_assets, vec!["orphan.png".to_string()]);
    assert!(assets.join("used.png").exists());
    assert!(assets.join(".DS_Store").exists());
    assert!(!assets.join("orphan.png").exists());
}

#[test]
fn saving_updates_the_library_only_when_content_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let entry = lib.create_canvas(None, None, CanvasDocument::default()).unwrap();
    let mut file = lib.open_canvas(entry.id).unwrap().file;

    // Seule la vue a bougé : pas de nouvelle date
    file.viewport = Some(nuvora_core::Viewport { offset_x: 10.0, offset_y: 20.0, zoom: 2.0 });
    let saved = lib.save_canvas(entry.id, file.clone(), false).unwrap();
    assert_eq!(saved.entry.modified_at, entry.modified_at);
    assert_eq!(read_file(&lib, entry.id).viewport.unwrap().zoom, 2.0);

    file.document.items.push(note("Bonjour", 0.0));
    let saved = lib.save_canvas(entry.id, file.clone(), true).unwrap();
    assert_eq!(saved.entry.card_count, Some(1));
    assert_eq!(read_file(&lib, entry.id).document.items[0].text, "Bonjour");

    // Aucun fichier temporaire ne traîne après les écritures atomiques
    let leftovers: Vec<_> = fs::read_dir(lib.canvas_dir(entry.id))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());

    // Canvas supprimé entre-temps : rien n'est écrit
    lib.delete_canvas(entry.id).unwrap();
    assert!(lib.save_canvas(entry.id, file, true).is_err());
    assert!(!lib.canvas_dir(entry.id).exists());
}

/// Parcours complet d'un conteneur synchronisé entre deux canvas, comme dans l'app Swift.
#[test]
fn shared_container_between_two_canvases() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());

    // Canvas A : un conteneur avec une note et une image
    let mut doc_a = CanvasDocument::default();
    let (n1, mut img) = (note("Idée", 20.0), CanvasItem::new(ItemKind::Image, Rect::new(150.0, 60.0, 80.0, 60.0)));
    img.asset = Some("plan.png".into());
    doc_a.items = vec![n1.clone(), img.clone()];
    let box_a = doc_a.group(&HashSet::from([n1.id, img.id]), "Cuisine", 24.0).unwrap();
    let a = lib.create_canvas(Some("A".into()), None, doc_a).unwrap();
    fs::write(lib.assets_dir(a.id).join("plan.png"), b"png").unwrap();
    let b = lib.create_canvas(Some("B".into()), None, CanvasDocument::default()).unwrap();

    // Ajout synchronisé dans B : A devient partagé, le contenu est publié
    let insert = lib.prepare_container_insert(a.id, box_a, b.id, true).unwrap();
    let shared_id = insert.shared_id.unwrap();
    let file_a = read_file(&lib, a.id);
    assert_eq!(file_a.document.item(box_a).unwrap().shared_id, Some(shared_id));
    assert!(lib.shared_dir().join(format!("{shared_id}.json")).exists());
    assert!(lib.shared_dir().join("assets/plan.png").exists());
    assert!(lib.assets_dir(b.id).join("plan.png").exists());

    // Ce que fera l'interface : insérer le conteneur dans B, puis enregistrer
    let mut file_b = lib.open_canvas(b.id).unwrap().file;
    let mut box_b = CanvasItem::new(ItemKind::Container, Rect::new(1000.0, 0.0, insert.content.width, insert.content.height));
    box_b.shared_id = insert.shared_id;
    box_b.shared_stamp = insert.stamp.clone();
    let box_b_id = box_b.id;
    file_b.document.items.push(box_b);
    file_b.document.apply_shared(&insert.content, box_b_id);
    lib.save_canvas(b.id, file_b, true).unwrap();
    assert_eq!(lib.all_containers(None).iter().filter(|c| c.shared_id == Some(shared_id)).count(), 1);
    assert_eq!(lib.all_containers(None)[0].canvas_count, 2);
    assert_eq!(lib.canvases_sharing(shared_id).len(), 2);

    // On modifie la note dans A et on enregistre : nouvelle version publiée
    let mut file_a = lib.open_canvas(a.id).unwrap().file;
    file_a.document.item_mut(n1.id).unwrap().text = "Idée modifiée".into();
    let saved = lib.save_canvas(a.id, file_a, true).unwrap();
    assert_eq!(saved.shared_stamps.len(), 1);

    // À l'ouverture de B, le conteneur reçoit la nouvelle version, et B est enregistré
    let opened = lib.open_canvas(b.id).unwrap();
    assert_eq!(opened.pulled_shared, 1);
    assert_eq!(opened.file.document.item(n1.id).unwrap().text, "Idée modifiée");
    assert_eq!(read_file(&lib, b.id).document.item(n1.id).unwrap().text, "Idée modifiée");
    // Rouvrir sans changement ne refait rien
    assert_eq!(lib.open_canvas(b.id).unwrap().pulled_shared, 0);

    // Copie indépendante : nouveaux identifiants, pas de partage
    let copy = lib.prepare_container_insert(a.id, box_a, b.id, false).unwrap();
    assert!(copy.shared_id.is_none());
    assert!(copy.content.items.iter().all(|i| i.id != n1.id));
}

#[test]
fn search_ignores_case_and_accents() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let mut doc = CanvasDocument::default();
    doc.items.push(note("Penser au plan de travail en CHÊNE", 0.0));
    lib.create_canvas(Some("Rénovation".into()), None, doc).unwrap();
    lib.create_canvas(Some("Vacances".into()), None, CanvasDocument::default()).unwrap();
    let names = |r: Vec<nuvora_core::CanvasEntry>| r.into_iter().map(|e| e.name).collect::<Vec<_>>();
    assert_eq!(names(lib.search("chene")), ["Rénovation"]);
    assert_eq!(names(lib.search("RENOV")), ["Rénovation"]);
    assert!(lib.search("   ").is_empty());
}

#[test]
fn import_from_swift_never_modifies_the_source() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    // Une « bibliothèque Swift »
    let mut swift = open(source.path());
    swift.create_folder(Some("Projets".into()), None).unwrap();
    let entry = swift.index().canvases[0].clone();
    fs::write(swift.assets_dir(entry.id).join("voix.m4a"), b"aac").unwrap();
    drop(swift);
    let before = snapshot(source.path());

    let status = SourceStatus::of(source.path());
    assert_eq!((status.canvas_count, status.folder_count), (1, 1));

    // La destination a déjà son canvas d'accueil : il faut confirmer le remplacement
    let dest = destination.path().join("Nuvora-dev");
    let _ = open(&dest);
    fs::write(dest.join("settings.json"), br#"{"theme":"rose"}"#).unwrap();
    assert!(import_from(source.path(), &dest, false).is_err());
    let report = import_from(source.path(), &dest, true).unwrap();
    assert!(report.replaced);
    // Les réglages de la version Tauri restent
    assert_eq!(fs::read(dest.join("settings.json")).unwrap(), br#"{"theme":"rose"}"#);
    assert_eq!(report.canvas_count, 1);

    let imported = open(&dest);
    assert_eq!(imported.index().canvases[0].id, entry.id);
    assert!(imported.assets_dir(entry.id).join("voix.m4a").exists());
    assert_eq!(snapshot(source.path()), before, "la source ne doit pas changer");
    assert!(import_from(&dest, &dest, true).is_err());
}

#[test]
fn copy_dir_refuses_to_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("a/sous")).unwrap();
    fs::write(dir.path().join("a/sous/f.txt"), b"1").unwrap();
    fsutil::copy_dir(&dir.path().join("a"), &dir.path().join("b")).unwrap();
    assert_eq!(fs::read(dir.path().join("b/sous/f.txt")).unwrap(), b"1");
    assert!(fsutil::copy_dir(&dir.path().join("a"), &dir.path().join("b")).is_err());
}

/// Liste de (chemin, contenu) de tous les fichiers d'un dossier
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                out.push((p.strip_prefix(base).unwrap().display().to_string(), fs::read(&p).unwrap()));
            }
        }
    }
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// Étape 3 : le canvas ouvert reste dans Rust ; la page reçoit la scène et n'envoie plus que la vue.
#[test]
fn session_keeps_the_document_and_saves_the_view() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let doc = CanvasDocument { items: vec![note("Un", 0.0), note("Deux", 300.0)], connections: Vec::new() };
    let entry = lib.create_canvas(None, None, doc).unwrap();

    let (mut session, view) = lib.open_session(entry.id).unwrap();
    assert_eq!(session.id(), entry.id);
    assert_eq!(view.scene.items.len(), 2);
    assert_eq!(view.scene.card_count, 2);
    assert!(view.viewport.is_none(), "jamais ouvert : la page cadre le contenu");

    // Valeurs incohérentes refusées, zoom ramené dans les limites
    let bad = nuvora_core::Viewport { offset_x: f64::NAN, offset_y: 0.0, zoom: 1.0 };
    assert!(session.set_viewport(bad).is_err());
    assert!(session.set_viewport(nuvora_core::Viewport { offset_x: 0.0, offset_y: 0.0, zoom: 0.0 }).is_err());
    session.set_viewport(nuvora_core::Viewport { offset_x: 12.0, offset_y: -40.0, zoom: 9.0 }).unwrap();

    assert!(!session.is_dirty());
    let saved = lib.save_session(&mut session).unwrap();
    assert_eq!(saved.entry.modified_at, entry.modified_at, "seule la vue a changé");
    let file = read_file(&lib, entry.id);
    let viewport = file.viewport.unwrap();
    assert_eq!((viewport.offset_x, viewport.offset_y, viewport.zoom), (12.0, -40.0, 4.0));
    assert_eq!(file.document, session.file().document);

    // Rouvert : la vue est celle enregistrée
    let (_, view) = lib.open_session(entry.id).unwrap();
    assert_eq!(view.viewport.unwrap().zoom, 4.0);

    // Une modification : le contenu est enregistré et la bibliothèque mise à jour
    let first = session.file().document.items[0].id;
    let outcome = session.apply(&nuvora_core::CanvasEdit::Delete { ids: vec![first] }, None);
    assert!(outcome.changed && session.is_dirty());
    std::thread::sleep(std::time::Duration::from_millis(1100)); // dates à la seconde
    let saved = lib.save_session(&mut session).unwrap();
    assert!(!session.is_dirty());
    assert_eq!(saved.entry.card_count, Some(1));
    assert_ne!(saved.entry.modified_at, entry.modified_at);
    assert_eq!(read_file(&lib, entry.id).document.items.len(), 1);

    // Canvas supprimé : la session ne réécrit rien
    lib.delete_canvas(entry.id).unwrap();
    assert!(lib.save_session(&mut session).is_err());
    assert!(!lib.canvas_dir(entry.id).exists());
}

#[test]
fn stress_canvas_round_trips_through_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let doc = nuvora_storage::dev::stress_document(500);
    let count = doc.items.len();
    let entry = lib.create_canvas(Some("Test 500".into()), None, doc).unwrap();
    let (session, view) = lib.open_session(entry.id).unwrap();
    assert_eq!(session.file().document.items.len(), count);
    assert!(view.scene.connections.len() > 100);
}

/// Étape 4a : annuler / rétablir dans la session, un geste continu ne fait qu'une entrée
#[test]
fn session_undo_redo_and_groups() {
    use nuvora_core::CanvasEdit;
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let doc = CanvasDocument { items: vec![note("Un", 0.0)], connections: Vec::new() };
    let entry = lib.create_canvas(None, None, doc).unwrap();
    let (mut session, _) = lib.open_session(entry.id).unwrap();
    let id = session.file().document.items[0].id;
    let x = |s: &nuvora_storage::CanvasSession| s.file().document.items[0].frame.x;

    assert_eq!(session.history().undo, None);
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 10.0, dy: 0.0 }, None);
    // Trois petits déplacements du même geste : une seule entrée
    for _ in 0..3 {
        session.apply(&CanvasEdit::Move { ids: vec![id], dx: 1.0, dy: 0.0 }, Some("geste"));
    }
    assert_eq!(x(&session), 13.0);
    assert_eq!(session.history().undo.as_deref(), Some("move"));
    assert_eq!(session.undo().as_deref(), Some("move"));
    assert_eq!(x(&session), 10.0);
    assert_eq!(session.undo().as_deref(), Some("move"));
    assert_eq!(x(&session), 0.0);
    assert_eq!(session.undo(), None);
    assert_eq!(session.history().redo.as_deref(), Some("move"));
    session.redo();
    session.redo();
    assert_eq!(x(&session), 13.0);
    assert!(session.redo().is_none());

    // Annulé puis enregistré : le fichier suit
    session.undo();
    lib.save_session(&mut session).unwrap();
    assert_eq!(read_file(&lib, entry.id).document.items[0].frame.x, 10.0);

    // Une modification nouvelle efface ce qui pouvait être rétabli
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 0.0, dy: 5.0 }, None);
    assert_eq!(session.history().redo, None);
    // Une modification sans effet n'entre pas dans l'historique
    session.undo();
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 0.0, dy: 0.0 }, None);
    assert_eq!(session.history().redo.as_deref(), Some("move"));
}

#[test]
fn a_group_brought_back_to_its_start_leaves_no_entry() {
    use nuvora_core::CanvasEdit;
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let doc = CanvasDocument { items: vec![note("Un", 0.0)], connections: Vec::new() };
    let entry = lib.create_canvas(None, None, doc).unwrap();
    let (mut session, _) = lib.open_session(entry.id).unwrap();
    let id = session.file().document.items[0].id;
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 5.0, dy: 0.0 }, Some("g"));
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: -5.0, dy: 0.0 }, Some("g"));
    assert_eq!(session.history().undo, None);
    // Groupe fermé : le même nom ouvre une nouvelle entrée
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 5.0, dy: 0.0 }, Some("g"));
    session.close_group();
    session.apply(&CanvasEdit::Move { ids: vec![id], dx: 5.0, dy: 0.0 }, Some("g"));
    session.undo();
    assert_eq!(session.file().document.items[0].frame.x, 5.0);
}

#[test]
fn an_image_chosen_as_icon_is_copied_into_icons() {
    let dir = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let canvas = lib.create_canvas(Some("Maison".into()), None, CanvasDocument::default()).unwrap();
    let picture = elsewhere.path().join("Logo.PNG");
    fs::write(&picture, b"png").unwrap();

    let name = lib.import_canvas_icon(canvas.id, &picture).unwrap();
    assert!(name.ends_with(".png"));
    assert_eq!(lib.index().canvases.iter().find(|c| c.id == canvas.id).unwrap().icon, Some(format!("file:{name}")));
    assert_eq!(fs::read(lib.icon_path(&name).unwrap()).unwrap(), b"png");
    assert!(picture.exists()); // l'original reste où il est

    // Pas d'autre fichier que ceux d'`Icons/`, pas d'autre format que des images
    assert!(lib.icon_path("../library.json").is_none());
    assert!(lib.icon_path("absente.png").is_none());
    let text = elsewhere.path().join("notes.txt");
    fs::write(&text, b"texte").unwrap();
    assert!(lib.import_canvas_icon(canvas.id, &text).is_err());
}

#[test]
fn timeline_lists_every_card_newest_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut lib = open(dir.path());
    let mut doc = CanvasDocument::default();
    let mut old = note("# Ancienne\nDétail **important**\n- [ ] à faire", 0.0);
    old.created_at = nuvora_core::Timestamp::from_datetime(chrono::DateTime::from_timestamp(1_700_000_000, 0).unwrap());
    let recent = note("# Récente", 200.0);
    doc.items = vec![old.clone(), recent.clone(), CanvasItem::new(ItemKind::Container, Rect::new(0.0, 0.0, 10.0, 10.0))];
    let entry = lib.create_canvas(Some("Chrono".into()), None, doc).unwrap();
    let cards: Vec<_> = lib.timeline().into_iter().filter(|c| c.canvas_id == entry.id).collect();
    assert_eq!(cards.len(), 2); // pas le conteneur
    assert_eq!(cards[0].id, recent.id);
    assert_eq!(cards[1].title.as_deref(), Some("Ancienne"));
    assert_eq!(cards[1].excerpt, "Détail important · à faire");
}
