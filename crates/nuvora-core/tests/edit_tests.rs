//! Modifications envoyées par la page (étape 3b).

use nuvora_core::*;

fn note(x: f64, y: f64) -> CanvasItem {
    CanvasItem::new(ItemKind::Note, Rect::new(x, y, 100.0, 60.0))
}

fn container(x: f64, y: f64, w: f64, h: f64) -> CanvasItem {
    CanvasItem::new(ItemKind::Container, Rect::new(x, y, w, h))
}

/// Un conteneur avec une note dedans, et une note dehors
fn sample() -> (CanvasDocument, Id, Id, Id) {
    let mut doc = CanvasDocument::default();
    let (bx, inside, outside) = (container(0.0, 0.0, 300.0, 200.0), note(20.0, 60.0), note(600.0, 60.0));
    doc.items = vec![bx.clone(), inside.clone(), outside.clone()];
    let ids = doc.items.iter().map(|i| i.id).collect();
    doc.recompute_parents(&ids);
    (doc, bx.id, inside.id, outside.id)
}

#[test]
fn moving_a_container_moves_its_content() {
    let (mut doc, bx, inside, _) = sample();
    let outcome = doc.apply(&CanvasEdit::Move { ids: vec![bx], dx: 40.0, dy: 10.0 });
    assert!(outcome.changed);
    assert_eq!(doc.item(bx).unwrap().frame, Rect::new(40.0, 10.0, 300.0, 200.0));
    assert_eq!(doc.item(inside).unwrap().frame, Rect::new(60.0, 70.0, 100.0, 60.0));
    assert_eq!(doc.item(inside).unwrap().parent_id, Some(bx));
}

#[test]
fn a_container_and_its_child_selected_together_move_once() {
    let (mut doc, bx, inside, _) = sample();
    doc.apply(&CanvasEdit::Move { ids: vec![bx, inside], dx: 10.0, dy: 0.0 });
    assert_eq!(doc.item(inside).unwrap().frame.x, 30.0);
}

#[test]
fn dropping_an_item_in_a_container_puts_it_inside_and_grows_the_container() {
    let (mut doc, bx, _, outside) = sample();
    // Le centre de la note arrive dans le conteneur, mais la note dépasse à droite
    doc.apply(&CanvasEdit::Move { ids: vec![outside], dx: -360.0, dy: 40.0 });
    let moved = doc.item(outside).unwrap();
    assert_eq!(moved.parent_id, Some(bx));
    let container = doc.item(bx).unwrap().frame;
    assert!(container.contains_rect(&moved.frame));
    assert_eq!(container.max_x(), moved.frame.max_x() + edit::GROW_PADDING);
    // Et ressortie
    doc.apply(&CanvasEdit::Move { ids: vec![outside], dx: 800.0, dy: 0.0 });
    assert_eq!(doc.item(outside).unwrap().parent_id, None);
}

#[test]
fn a_null_or_invalid_move_changes_nothing() {
    let (mut doc, bx, ..) = sample();
    assert!(!doc.apply(&CanvasEdit::Move { ids: vec![bx], dx: 0.0, dy: 0.0 }).changed);
    assert!(!doc.apply(&CanvasEdit::Move { ids: vec![bx], dx: f64::NAN, dy: 1.0 }).changed);
    assert!(!doc.apply(&CanvasEdit::Move { ids: vec![Id::new()], dx: 5.0, dy: 1.0 }).changed);
}

#[test]
fn resizing_respects_minimum_sizes_and_refreshes_membership() {
    let (mut doc, bx, inside, outside) = sample();
    // Trop petit : ramené à la taille minimale d'une note
    doc.apply(&CanvasEdit::Resize { id: outside, frame: Rect::new(600.0, 60.0, 10.0, 10.0) });
    assert_eq!(doc.item(outside).unwrap().frame.size(), Size::new(120.0, 60.0));
    // Le conteneur, agrandi, accueille la note de dehors ; rétréci, il laisse sortir celle de dedans
    doc.apply(&CanvasEdit::Resize { id: bx, frame: Rect::new(0.0, 0.0, 800.0, 200.0) });
    assert_eq!(doc.item(outside).unwrap().parent_id, Some(bx));
    doc.apply(&CanvasEdit::Resize { id: bx, frame: Rect::new(500.0, 0.0, 300.0, 200.0) });
    assert_eq!(doc.item(inside).unwrap().parent_id, None);
}

#[test]
fn a_collapsed_container_keeps_its_header_height() {
    let (mut doc, bx, ..) = sample();
    doc.apply(&CanvasEdit::ToggleCollapse { id: bx });
    doc.apply(&CanvasEdit::Resize { id: bx, frame: Rect::new(0.0, 0.0, 500.0, 400.0) });
    let frame = doc.item(bx).unwrap().frame;
    assert_eq!((frame.width, frame.height), (500.0, CONTAINER_HEADER_HEIGHT));
}

#[test]
fn connecting_uses_the_chosen_style_and_refuses_duplicates() {
    let (mut doc, _, inside, outside) = sample();
    let edit = CanvasEdit::Connect {
        from: inside,
        to: outside,
        direction: LinkDirection::Both,
        style: LinkStyle::Dotted,
        color: ItemColor::Green,
    };
    let outcome = doc.apply(&edit);
    let id = outcome.created_link.expect("lien créé");
    let link = doc.connections.iter().find(|c| c.id == id).unwrap();
    assert_eq!((link.direction, link.style, link.color), (LinkDirection::Both, LinkStyle::Dotted, ItemColor::Green));
    let again = doc.apply(&edit);
    assert!(!again.changed && again.created_link.is_none());
}

#[test]
fn deleting_removes_content_and_links() {
    let (mut doc, bx, inside, outside) = sample();
    doc.apply(&CanvasEdit::Connect {
        from: inside,
        to: outside,
        direction: LinkDirection::Forward,
        style: LinkStyle::Solid,
        color: ItemColor::Plain,
    });
    doc.apply(&CanvasEdit::Delete { ids: vec![bx] });
    assert_eq!(doc.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![outside]);
    assert!(doc.connections.is_empty());
}

#[test]
fn deleting_a_link_keeps_the_items() {
    let (mut doc, _, inside, outside) = sample();
    let id = doc
        .apply(&CanvasEdit::Connect {
            from: inside,
            to: outside,
            direction: LinkDirection::None,
            style: LinkStyle::Solid,
            color: ItemColor::Plain,
        })
        .created_link
        .unwrap();
    doc.apply(&CanvasEdit::DeleteConnection { id });
    assert!(doc.connections.is_empty());
    assert_eq!(doc.items.len(), 3);
}

#[test]
fn edits_arrive_from_the_page_as_tagged_json() {
    let id = Id::new();
    let json = format!(r#"{{"type":"move","ids":["{id}"],"dx":1.5,"dy":-2}}"#);
    let edit: CanvasEdit = serde_json::from_str(&json).unwrap();
    assert_eq!(edit, CanvasEdit::Move { ids: vec![id], dx: 1.5, dy: -2.0 });
    let json = format!(r#"{{"type":"resize","id":"{id}","frame":[[0,0],[200,100]]}}"#);
    assert!(matches!(serde_json::from_str::<CanvasEdit>(&json).unwrap(), CanvasEdit::Resize { .. }));
    let json = format!(r#"{{"type":"deleteConnection","id":"{id}"}}"#);
    assert!(matches!(serde_json::from_str::<CanvasEdit>(&json).unwrap(), CanvasEdit::DeleteConnection { .. }));
}
