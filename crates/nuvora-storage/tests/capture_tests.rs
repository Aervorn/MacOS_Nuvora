//! Capture rapide et boîte de réception (décembre 2026).

use nuvora_core::{CanvasEdit, ItemKind};
use nuvora_storage::capture::{capture_edit, Capture, CAPTURE_GAP};
use nuvora_storage::{Language, Library};

fn capture(lib: &mut Library, inbox: nuvora_core::Id, what: Capture) {
    let doc = lib.read_canvas(inbox).unwrap().document;
    let (edit, title) = capture_edit(&doc, &what).expect("quelque chose à capturer");
    let outcome = lib.edit_closed_canvas(inbox, &[edit]).unwrap().remove(0);
    if let (Some(id), Some(name)) = (outcome.created_item, title) {
        lib.edit_closed_canvas(inbox, &[CanvasEdit::Rename { id, name }]).unwrap();
    }
}

#[test]
fn captures_pile_up_in_a_single_inbox() {
    let dir = tempfile::tempdir().unwrap();
    let (mut lib, _) = Library::open(dir.path(), Language::Fr).unwrap();
    let inbox = lib.ensure_inbox().unwrap();
    assert_eq!(lib.ensure_inbox().unwrap(), inbox, "une seule boîte de réception");
    let entry = lib.index().canvas(inbox).unwrap();
    assert_eq!((entry.name.as_str(), entry.icon.as_deref()), ("Boîte de réception", Some("emoji:📥")));

    capture(&mut lib, inbox, Capture::Text("  Idée : appeler le plombier ".into()));
    capture(&mut lib, inbox, Capture::Text("exemple.fr/page".into()));
    capture(&mut lib, inbox, Capture::Link { url: "https://www.rust-lang.org/".into(), title: Some("Rust".into()) });
    assert!(capture_edit(&lib.read_canvas(inbox).unwrap().document, &Capture::Text("   ".into())).is_none());

    let doc = lib.read_canvas(inbox).unwrap().document;
    let kinds: Vec<ItemKind> = doc.items.iter().map(|i| i.kind).collect();
    assert_eq!(kinds, [ItemKind::Note, ItemKind::Link, ItemKind::Link]);
    assert_eq!(doc.items[0].text, "Idée : appeler le plombier");
    assert_eq!(doc.items[1].url.as_deref(), Some("https://exemple.fr/page"));
    assert_eq!(doc.items[2].text, "Rust");
    // En colonne, alignées à gauche, la plus récente en bas
    assert!(doc.items.iter().all(|i| i.frame.x == 0.0));
    assert_eq!(doc.items[1].frame.y, doc.items[0].frame.max_y() + CAPTURE_GAP);
    assert!(doc.items[2].frame.y > doc.items[1].frame.y);
    assert_eq!(lib.index().canvas(inbox).unwrap().card_count, Some(3));

    // Boîte supprimée : une nouvelle est créée
    lib.delete_canvas(inbox).ok();
    let next = lib.ensure_inbox().unwrap();
    assert_ne!(next, inbox);
}
