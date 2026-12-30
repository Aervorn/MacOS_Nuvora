//! `library.json` abîmé : la bibliothèque est reconstruite à partir des canvas du disque.

use std::fs;
use std::path::Path;

use nuvora_core::{CanvasDocument, CanvasItem, Id, ItemColor, ItemKind, Rect};
use nuvora_storage::{Language, Library, LoadReport};

fn with_note(text: &str) -> CanvasDocument {
    let mut doc = CanvasDocument::default();
    let mut note = CanvasItem::new(ItemKind::Note, Rect::new(0.0, 0.0, 100.0, 60.0));
    note.text = text.into();
    doc.items.push(note);
    doc
}

struct Ids {
    folder: Id,
    sub: Id,
    plan: Id,
    ideas: Id,
    inbox: Id,
}

/// « Travail › 2026 » avec le canvas « Plan », « Idées » à la racine, et la boîte de réception
fn library(dir: &Path) -> Ids {
    let mut lib = Library::open(dir, Language::Fr).unwrap().0;
    let welcome = lib.index().canvases[0].id;
    let folder = lib.create_folder(Some("Travail".into()), None).unwrap().id;
    let sub = lib.create_folder(Some("2026".into()), Some(folder)).unwrap().id;
    let plan = lib.create_canvas(Some("Plan".into()), Some(sub), with_note("# Étapes\nla suite")).unwrap().id;
    let ideas = lib.create_canvas(Some("Idées {à trier}".into()), None, with_note("Une idée")).unwrap().id;
    lib.set_canvas_icon(plan, Some("star".into())).unwrap();
    lib.set_tag_color("urgent", ItemColor::Red).unwrap();
    let inbox = lib.ensure_inbox().unwrap();
    lib.delete_canvas(welcome).unwrap();
    Ids { folder, sub, plan, ideas, inbox }
}

/// Abîme `library.json`, rouvre, et vérifie que l'original est gardé et que rien n'a bougé dans les canvas
fn reopen_damaged(dir: &Path, ids: &Ids, damage: impl Fn(Vec<u8>) -> Vec<u8>) -> (Library, LoadReport) {
    let path = dir.join("library.json");
    let damaged = damage(fs::read(&path).unwrap());
    fs::write(&path, &damaged).unwrap();
    let canvas = |id: Id| fs::read(dir.join("Canvases").join(id.to_string()).join("canvas.json")).unwrap();
    let before = [canvas(ids.plan), canvas(ids.ideas)];
    let (lib, report) = Library::open(dir, Language::Fr).unwrap();
    assert_eq!(fs::read(dir.join(report.set_aside.as_ref().expect("fichier mis de côté"))).unwrap(), damaged);
    assert_eq!([canvas(ids.plan), canvas(ids.ideas)], before);
    assert!(!report.welcome_created);
    assert!(report.missing_canvases.is_empty());
    assert_eq!(report.rebuilt_canvases, 3);
    // Déjà enregistrée : le lancement suivant est ordinaire, et identique
    let (again, second) = Library::open(dir, Language::Fr).unwrap();
    assert!(second.set_aside.is_none());
    assert_eq!(second.rebuilt_canvases, 0);
    assert_eq!(again.index(), lib.index());
    (lib, report)
}

#[test]
fn nothing_readable_every_canvas_comes_back_named_after_its_content() {
    for damage in [|_: Vec<u8>| Vec::new(), |d: Vec<u8>| vec![0; d.len()], |_: Vec<u8>| b"{ pas du json".to_vec()] {
        let dir = tempfile::tempdir().unwrap();
        let ids = library(dir.path());
        let (lib, _) = reopen_damaged(dir.path(), &ids, damage);
        let plan = lib.index().canvas(ids.plan).unwrap();
        assert_eq!((plan.name.as_str(), plan.folder_id, plan.card_count), ("Étapes", None, Some(1)));
        assert_eq!(lib.index().canvas(ids.ideas).unwrap().name, "Une idée");
        // Boîte de réception vide : rien d'où tirer un nom
        assert_eq!(lib.index().canvas(ids.inbox).unwrap().name, "Canvas retrouvé");
    }
}

#[test]
fn a_cut_file_keeps_the_names_and_hides_no_canvas() {
    let dir = tempfile::tempdir().unwrap();
    let ids = library(dir.path());
    // Coupé avant la liste des dossiers : les canvas gardent leur nom et reviennent à la racine
    let (lib, _) = reopen_damaged(dir.path(), &ids, |data| {
        let cut = String::from_utf8(data).unwrap();
        cut.as_bytes()[..cut.find("\"folders\"").unwrap()].to_vec()
    });
    let plan = lib.index().canvas(ids.plan).unwrap();
    assert_eq!((plan.name.as_str(), plan.folder_id, plan.icon.as_deref()), ("Plan", None, Some("star")));
    assert_eq!(lib.index().canvas(ids.ideas).unwrap().name, "Idées {à trier}");
}

#[test]
fn one_bad_entry_does_not_lose_the_folders_tags_and_inbox() {
    let dir = tempfile::tempdir().unwrap();
    let ids = library(dir.path());
    // Date invalide sur « Idées » : le JSON est correct, mais l'index entier est refusé
    let (lib, _) = reopen_damaged(dir.path(), &ids, |data| {
        let mut value: serde_json::Value = serde_json::from_slice(&data).unwrap();
        for canvas in value["canvases"].as_array_mut().unwrap() {
            if canvas["id"] == ids.ideas.to_string() {
                canvas["createdAt"] = "hier".into();
            }
        }
        serde_json::to_vec_pretty(&value).unwrap()
    });
    let index = lib.index();
    assert_eq!(index.canvas(ids.plan).unwrap().folder_id, Some(ids.sub));
    assert_eq!(index.folder(ids.sub).unwrap().parent_id, Some(ids.folder));
    assert_eq!(index.folder(ids.folder).unwrap().name, "Travail");
    assert_eq!((index.tags[0].name.as_str(), index.tags[0].color), ("urgent", ItemColor::Red));
    assert_eq!(index.inbox_id, Some(ids.inbox));
    assert_eq!(index.canvas(ids.ideas).unwrap().name, "Une idée");
}

#[test]
fn an_unreadable_canvas_stays_in_the_rebuilt_list() {
    let dir = tempfile::tempdir().unwrap();
    let ids = library(dir.path());
    let file = dir.path().join("Canvases").join(ids.plan.to_string()).join("canvas.json");
    fs::write(&file, b"abime").unwrap();
    let (lib, _) = reopen_damaged(dir.path(), &ids, |_| Vec::new());
    let plan = lib.index().canvas(ids.plan).unwrap();
    assert!(plan.name.starts_with("Canvas retrouvé"));
    assert_eq!(plan.card_count, None);
    assert_eq!(fs::read(&file).unwrap(), b"abime");
}
