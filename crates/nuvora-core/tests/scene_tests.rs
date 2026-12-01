//! Scène envoyée à la page (étape 3) : ordre d'affichage, liens visibles, conteneurs réduits.

use std::collections::HashSet;

use nuvora_core::*;

fn note(x: f64, y: f64) -> CanvasItem {
    CanvasItem::new(ItemKind::Note, Rect::new(x, y, 100.0, 60.0))
}

fn container(x: f64, y: f64, w: f64, h: f64) -> CanvasItem {
    CanvasItem::new(ItemKind::Container, Rect::new(x, y, w, h))
}

fn set(ids: &[Id]) -> HashSet<Id> {
    ids.iter().copied().collect()
}

/// Un conteneur avec deux notes dedans et une note dehors, reliées
fn sample() -> (CanvasDocument, Id, Id, Id, Id) {
    let mut doc = CanvasDocument::default();
    let bx = container(0.0, 0.0, 400.0, 300.0);
    let (a, b, out) = (note(20.0, 60.0), note(200.0, 160.0), note(800.0, 60.0));
    doc.items = vec![bx.clone(), a.clone(), b.clone(), out.clone()];
    doc.recompute_parents(&set(&[a.id, b.id, out.id]));
    doc.connect(a.id, out.id, LinkDirection::Forward);
    doc.connect(b.id, out.id, LinkDirection::Forward);
    doc.connect(a.id, b.id, LinkDirection::Both);
    (doc, bx.id, a.id, b.id, out.id)
}

#[test]
fn scene_lists_everything_when_nothing_is_collapsed() {
    let (doc, bx, ..) = sample();
    let scene = doc.scene();
    assert_eq!(scene.containers.iter().map(|c| c.id).collect::<Vec<_>>(), vec![bx]);
    assert_eq!(scene.items.len(), 3);
    assert_eq!(scene.connections.len(), 3);
    assert!(scene.collapsed.is_empty());
    assert_eq!(scene.card_count, 3);
    assert_eq!(scene.container_count, 1);
    assert_eq!(scene.bounds, Some(Rect::new(0.0, 0.0, 900.0, 300.0)));
}

#[test]
fn links_folded_on_a_collapsed_container_make_one_line() {
    let (mut doc, bx, a, _, out) = sample();
    doc.toggle_collapse(bx);
    let scene = doc.scene();
    // Les deux notes du conteneur disparaissent
    assert_eq!(scene.items.iter().map(|i| i.id).collect::<Vec<_>>(), vec![out]);
    // a → out et b → out deviennent un seul trait conteneur → out ; a ↔ b (replié sur lui-même) disparaît
    assert_eq!(scene.connections.len(), 1);
    let line = &scene.connections[0];
    assert_eq!(line.link.from, a);
    assert_eq!((line.from_id, line.to_id), (bx, out));
    assert_eq!(line.from, doc.item(bx).unwrap().frame);
    assert_eq!(line.to, doc.item(out).unwrap().frame);
    // Résumé du conteneur réduit
    assert_eq!(scene.collapsed.len(), 1);
    assert_eq!(scene.collapsed[0].container_id, bx);
    assert_eq!(scene.collapsed[0].count, 2);
    assert_eq!(scene.collapsed[0].kinds, vec![ItemKind::Note]);
    // Les compteurs portent sur tout le canvas, pas seulement sur ce qui est visible
    assert_eq!(scene.card_count, 3);
    // Le contenu masqué ne compte plus dans le cadrage
    assert_eq!(scene.bounds, Some(Rect::new(0.0, 0.0, 900.0, 120.0)));
}

#[test]
fn links_to_missing_items_are_skipped() {
    let (mut doc, _, a, ..) = sample();
    doc.connections.push(Connection::new(a, Id::new(), LinkDirection::None));
    assert_eq!(doc.scene().connections.len(), 3);
}

#[test]
fn summary_lists_kinds_in_a_fixed_order_and_counts_nested_items() {
    let mut doc = CanvasDocument::default();
    let outer = container(0.0, 0.0, 1000.0, 1000.0);
    let inner = container(50.0, 50.0, 500.0, 500.0);
    let mut link = note(100.0, 100.0);
    link.kind = ItemKind::Link;
    let text = note(600.0, 600.0);
    doc.items = vec![outer.clone(), inner.clone(), link.clone(), text.clone()];
    doc.recompute_parents(&set(&[inner.id, link.id, text.id]));
    let summary = doc.collapsed_summary(outer.id);
    assert_eq!(summary.count, 3);
    assert_eq!(summary.kinds, vec![ItemKind::Note, ItemKind::Link, ItemKind::Container]);
}

#[test]
fn scene_serializes_with_the_names_the_page_expects() {
    let (mut doc, bx, ..) = sample();
    doc.toggle_collapse(bx);
    let value = serde_json::to_value(doc.scene()).unwrap();
    for key in ["containers", "items", "connections", "collapsed", "bounds", "cardCount", "containerCount"] {
        assert!(value.get(key).is_some(), "clé {key} absente");
    }
    assert!(value["collapsed"][0].get("containerID").is_some());
    assert!(value["connections"][0]["from"].is_array());
    assert!(value["connections"][0].get("fromID").is_some());
}
