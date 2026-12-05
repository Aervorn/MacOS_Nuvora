//! Export et import d'un canvas en dossier Markdown (décembre 2026).

use std::fs;

use nuvora_core::{json, CanvasDocument, CanvasFile, CanvasItem, ItemKind, Rect};
use nuvora_storage::markdown_io::{card_markdown, file_stem, split_front_matter};
use nuvora_storage::{Language, Library};

fn note(text: &str, x: f64) -> CanvasItem {
    let mut item = CanvasItem::new(ItemKind::Note, Rect::new(x, 0.0, 100.0, 60.0));
    item.text = text.into();
    item
}

#[test]
fn file_names_are_safe_and_front_matter_reads_back() {
    assert_eq!(file_stem("Idées : 2026/12 #1"), "Idées 2026 12 1");
    assert_eq!(file_stem("   "), "Sans titre");
    let mut item = note("# Courses\n- [ ] Pain", 0.0);
    item.tags = vec!["maison".into(), "à faire".into()];
    let md = card_markdown(&item);
    let (fields, body) = split_front_matter(&md);
    assert_eq!(fields["type"], "note");
    assert_eq!(fields["nuvora-id"], item.id.to_string());
    assert_eq!(fields["tags"], r#"["maison", "à faire"]"#);
    assert_eq!(body, "# Courses\n- [ ] Pain\n");
}

#[test]
fn export_then_import_keeps_the_layout_and_takes_edits_from_markdown() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let (mut lib, _) = Library::open(dir.path(), Language::Fr).unwrap();
    let mut doc = CanvasDocument::default();
    let mut container = CanvasItem::new(ItemKind::Container, Rect::new(-20.0, -60.0, 400.0, 200.0));
    container.text = "Projet".into();
    let (a, b) = (note("# Idée A", 0.0), note("# Idée B", 200.0));
    doc.items = vec![container.clone(), a.clone(), b.clone()];
    let ids = doc.items.iter().map(|i| i.id).collect();
    doc.recompute_parents(&ids);
    doc.connect(a.id, b.id, nuvora_core::LinkDirection::Forward);
    let entry = lib.create_canvas(Some("Mon canvas".into()), None, doc).unwrap();

    let folder = lib.export_markdown(entry.id, out.path()).unwrap();
    assert_eq!(folder.file_name().unwrap(), "Mon canvas");
    let overview = fs::read_to_string(folder.join("Mon canvas.md")).unwrap();
    assert!(overview.contains("## Projet"));
    assert!(overview.contains("[[cartes/Idée A|Idée A]] → [[cartes/Idée B|Idée B]]"));
    // Deuxième export : un autre dossier, rien d'écrasé
    assert_eq!(lib.export_markdown(entry.id, out.path()).unwrap().file_name().unwrap(), "Mon canvas 2");

    // Modifié dans un autre éditeur, plus une note ajoutée à la main
    let path = folder.join("cartes/Idée A.md");
    let edited = fs::read_to_string(&path).unwrap().replace("# Idée A", "# Idée A revue").replace("type: note", "type: note\ntags: [relu]");
    fs::write(&path, edited).unwrap();
    fs::write(folder.join("cartes/Nouvelle.md"), "Écrite dans Obsidian").unwrap();

    let imported = lib.import_markdown(&folder, None).unwrap();
    let file: CanvasFile = json::from_slice(&fs::read(lib.canvas_file(imported.id)).unwrap()).unwrap();
    let a2 = file.document.item(a.id).unwrap();
    assert_eq!(a2.text, "# Idée A revue");
    assert_eq!(a2.tags, vec!["relu".to_string()]);
    assert_eq!(a2.frame, a.frame);
    assert_eq!(a2.parent_id, Some(container.id));
    assert_eq!(file.document.connections.len(), 1);
    let fresh = file.document.items.iter().find(|i| i.text.contains("Obsidian")).unwrap();
    assert_eq!(fresh.text, "# Nouvelle\nÉcrite dans Obsidian");
    assert!(fresh.frame.x > 380.0);
}

#[test]
fn a_plain_markdown_folder_becomes_a_grid_of_notes() {
    let dir = tempfile::tempdir().unwrap();
    let src = tempfile::tempdir().unwrap();
    let (mut lib, _) = Library::open(dir.path(), Language::Fr).unwrap();
    for n in 0..5 {
        fs::write(src.path().join(format!("Note {n}.md")), format!("---\ntags: [lu]\n---\n\n# Titre {n}\nTexte")).unwrap();
    }
    fs::write(src.path().join("image.png"), b"x").unwrap();
    let entry = lib.import_markdown(src.path(), None).unwrap();
    let file: CanvasFile = json::from_slice(&fs::read(lib.canvas_file(entry.id)).unwrap()).unwrap();
    assert_eq!(file.document.items.len(), 5);
    assert!(file.document.items.iter().all(|i| i.tags == vec!["lu".to_string()] && i.text.starts_with("# Titre")));
    assert_eq!(file.document.items[4].frame.y, 220.0);
    assert!(lib.import_markdown(dir.path().join("nulle-part").as_path(), None).is_err());
}
