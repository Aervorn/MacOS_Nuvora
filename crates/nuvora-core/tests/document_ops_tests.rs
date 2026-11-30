//! Portage de `NuvoraTests/DocumentOpsTests.swift` (14 tests).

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

#[test]
fn group_places_items_inside_a_container() {
    let mut doc = CanvasDocument::default();
    let (a, b) = (note(0.0, 0.0), note(200.0, 100.0));
    doc.items = vec![a.clone(), b.clone()];
    let id = doc.group(&set(&[a.id, b.id]), "Groupe", 24.0).expect("conteneur créé");
    let bx = doc.item(id).unwrap();
    assert!(bx.is_container());
    assert!(bx.frame.contains_rect(&a.frame));
    assert!(bx.frame.contains_rect(&b.frame));
    assert_eq!(doc.item(a.id).unwrap().parent_id, Some(id));
    assert_eq!(doc.descendants(id), set(&[a.id, b.id]));
}

#[test]
fn collapsing_hides_content_and_redirects_links() {
    let mut doc = CanvasDocument::default();
    let (inside, outside) = (note(20.0, 60.0), note(600.0, 60.0));
    let mut bx = container(0.0, 0.0, 300.0, 300.0);
    bx.text = "Boîte".into();
    doc.items = vec![bx.clone(), inside.clone(), outside.clone()];
    doc.recompute_parents(&set(&[inside.id, outside.id]));
    assert_eq!(doc.item(inside.id).unwrap().parent_id, Some(bx.id));
    assert_eq!(doc.item(outside.id).unwrap().parent_id, None);
    doc.connect(inside.id, outside.id, LinkDirection::Forward);

    doc.toggle_collapse(bx.id);
    let collapsed = doc.item(bx.id).unwrap();
    assert!(collapsed.collapsed);
    assert_eq!(collapsed.frame.height, CONTAINER_HEADER_HEIGHT);
    assert_eq!(collapsed.expanded_height, Some(300.0));
    let hidden = doc.hidden_ids();
    assert_eq!(hidden, set(&[inside.id]));
    assert_eq!(doc.visible_endpoint(inside.id, &hidden), bx.id);

    doc.toggle_collapse(bx.id);
    assert_eq!(doc.item(bx.id).unwrap().frame.height, 300.0);
    assert!(doc.hidden_ids().is_empty());
}

#[test]
fn nested_containers_pick_the_innermost() {
    let mut doc = CanvasDocument::default();
    let outer = container(0.0, 0.0, 800.0, 800.0);
    let inner = container(100.0, 100.0, 300.0, 300.0);
    let item = note(150.0, 150.0);
    doc.items = vec![outer.clone(), inner.clone(), item.clone()];
    doc.recompute_parents(&set(&[inner.id, item.id]));
    assert_eq!(doc.item(inner.id).unwrap().parent_id, Some(outer.id));
    assert_eq!(doc.item(item.id).unwrap().parent_id, Some(inner.id));
    assert_eq!(doc.ancestors(item.id), vec![inner.id, outer.id]);
    let order = doc.render_order(&HashSet::new());
    let ids: Vec<Id> = order.containers.iter().map(|c| c.id).collect();
    assert_eq!(ids, vec![outer.id, inner.id]);
}

#[test]
fn a_container_never_contains_itself() {
    let mut doc = CanvasDocument::default();
    let outer = container(0.0, 0.0, 800.0, 800.0);
    let mut inner = container(100.0, 100.0, 300.0, 300.0);
    inner.parent_id = Some(outer.id);
    doc.items = vec![outer.clone(), inner];
    // On pose le grand conteneur sur le petit : il ne peut pas entrer dans son propre contenu
    doc.items[0].frame.set_origin(Point::new(150.0, 150.0));
    doc.recompute_parents(&set(&[outer.id]));
    assert_eq!(doc.item(outer.id).unwrap().parent_id, None);
}

#[test]
fn removing_a_container_removes_its_content_and_links() {
    let mut doc = CanvasDocument::default();
    let bx = container(0.0, 0.0, 300.0, 300.0);
    let (inside, other) = (note(20.0, 60.0), note(600.0, 0.0));
    doc.items = vec![bx.clone(), inside.clone(), other.clone()];
    doc.recompute_parents(&set(&[inside.id]));
    doc.connect(inside.id, other.id, LinkDirection::Both);
    doc.remove(&set(&[bx.id]));
    let ids: Vec<Id> = doc.items.iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![other.id]);
    assert!(doc.connections.is_empty());
}

#[test]
fn ungroup_keeps_the_content() {
    let mut doc = CanvasDocument::default();
    let a = note(0.0, 0.0);
    doc.items = vec![a.clone()];
    let id = doc.group(&set(&[a.id]), "G", 24.0).unwrap();
    doc.ungroup(id);
    let ids: Vec<Id> = doc.items.iter().map(|i| i.id).collect();
    assert_eq!(ids, vec![a.id]);
    assert_eq!(doc.item(a.id).unwrap().parent_id, None);
}

#[test]
fn duplicate_copies_content_and_internal_links() {
    let mut doc = CanvasDocument::default();
    let (a, b, c) = (note(0.0, 0.0), note(200.0, 0.0), note(400.0, 0.0));
    doc.items = vec![a.clone(), b.clone(), c.clone()];
    doc.connect(a.id, b.id, LinkDirection::Forward);
    doc.connect(b.id, c.id, LinkDirection::Forward);
    let copies = doc.duplicate(&set(&[a.id, b.id]), Size::new(24.0, 24.0));
    assert_eq!(copies.len(), 2);
    assert_eq!(doc.items.len(), 5);
    // Seul le lien entre a et b est copié (c n'est pas dupliqué)
    assert_eq!(doc.connections.len(), 3);
    let copy_links = doc.connections.iter().filter(|l| copies.contains(&l.from) && copies.contains(&l.to)).count();
    assert_eq!(copy_links, 1);
}

#[test]
fn no_duplicate_or_self_links() {
    let mut doc = CanvasDocument::default();
    let (a, b) = (note(0.0, 0.0), note(200.0, 0.0));
    doc.items = vec![a.clone(), b.clone()];
    let first = doc.connect(a.id, b.id, LinkDirection::Forward);
    let reversed = doc.connect(b.id, a.id, LinkDirection::Forward);
    let self_link = doc.connect(a.id, a.id, LinkDirection::Forward);
    assert!(first.is_some());
    assert!(reversed.is_none());
    assert!(self_link.is_none());
    assert_eq!(doc.connections.len(), 1);
}

#[test]
fn z_order() {
    let mut doc = CanvasDocument::default();
    let (mut a, mut b) = (note(0.0, 0.0), note(0.0, 0.0));
    a.z_index = 1.0;
    b.z_index = 2.0;
    doc.items = vec![a.clone(), b.clone()];
    doc.bring_to_front(&set(&[a.id]));
    assert!(doc.item(a.id).unwrap().z_index > doc.item(b.id).unwrap().z_index);
    doc.send_to_back(&set(&[a.id]));
    assert!(doc.item(a.id).unwrap().z_index < doc.item(b.id).unwrap().z_index);
}

#[test]
fn resized_container_adopts_neighbours() {
    let mut doc = CanvasDocument::default();
    let bx = container(0.0, 0.0, 200.0, 200.0);
    let later = note(300.0, 50.0);
    doc.items = vec![bx.clone(), later.clone()];
    doc.items[0].frame.width = 500.0;
    doc.refresh_membership(bx.id);
    assert_eq!(doc.item(later.id).unwrap().parent_id, Some(bx.id));
    doc.items[0].frame.width = 200.0;
    doc.refresh_membership(bx.id);
    assert_eq!(doc.item(later.id).unwrap().parent_id, None);
}

#[test]
fn resized_child_grows_its_containers() {
    let mut doc = CanvasDocument::default();
    let outer = container(0.0, 0.0, 400.0, 400.0);
    let inner = container(20.0, 60.0, 200.0, 200.0);
    let item = note(40.0, 120.0);
    doc.items = vec![outer.clone(), inner.clone(), item.clone()];
    doc.recompute_parents(&set(&[inner.id, item.id]));
    // L'élément déborde à droite du petit conteneur, puis du grand
    doc.items[2].frame.width = 500.0;
    doc.grow_containers(item.id, 16.0);
    assert_eq!(doc.item(inner.id).unwrap().frame.max_x(), 556.0);
    assert_eq!(doc.item(outer.id).unwrap().frame.max_x(), 572.0);
    assert_eq!(doc.item(outer.id).unwrap().frame.height, 400.0);
    // Vers la gauche et le haut aussi (élément déplacé près du bord)
    doc.items[2].frame.set_origin(Point::new(-30.0, 40.0));
    doc.grow_containers(item.id, 16.0);
    assert_eq!(doc.item(inner.id).unwrap().frame.min_x(), -46.0);
    assert_eq!(doc.item(inner.id).unwrap().frame.min_y(), -20.0);
    assert_eq!(doc.item(outer.id).unwrap().frame.min_x(), -62.0);
    // Rien ne bouge quand l'élément tient déjà dedans
    let before = doc.clone();
    doc.grow_containers(item.id, 16.0);
    assert_eq!(doc, before);
}

#[test]
fn shared_container_round_trip() {
    // Canvas A : un conteneur avec deux notes reliées
    let mut a = CanvasDocument::default();
    let box_a = container(100.0, 100.0, 300.0, 300.0);
    let (n1, n2) = (note(120.0, 160.0), note(120.0, 260.0));
    a.items = vec![box_a.clone(), n1.clone(), n2.clone()];
    a.recompute_parents(&set(&[n1.id, n2.id]));
    a.connect(n1.id, n2.id, LinkDirection::Forward);
    let content = a.shared_content(box_a.id).unwrap();
    assert_eq!(content.items.len(), 2);
    assert_eq!(content.items.iter().find(|i| i.id == n1.id).unwrap().frame.origin(), Point::new(20.0, 60.0));
    assert!(content.items.iter().all(|i| i.parent_id.is_none()));

    // Canvas B : le même conteneur ailleurs, avec un ancien contenu et un lien venu de l'extérieur
    let mut b = CanvasDocument::default();
    let box_b = container(1000.0, 500.0, 200.0, 200.0);
    let mut stale = note(1010.0, 560.0);
    stale.parent_id = Some(box_b.id);
    let mut kept_old = n1.clone();
    kept_old.frame.set_origin(Point::new(1020.0, 560.0));
    kept_old.parent_id = Some(box_b.id);
    let outside = note(2000.0, 0.0);
    b.items = vec![box_b.clone(), stale.clone(), kept_old, outside.clone()];
    b.connect(outside.id, n1.id, LinkDirection::Forward);
    b.connect(outside.id, stale.id, LinkDirection::Forward);

    b.apply_shared(&content, box_b.id);
    assert!(b.item(stale.id).is_none());
    assert_eq!(b.item(n1.id).unwrap().frame.origin(), Point::new(1020.0, 560.0));
    assert_eq!(b.item(n2.id).unwrap().parent_id, Some(box_b.id));
    assert_eq!(b.item(box_b.id).unwrap().frame.size(), Size::new(300.0, 300.0));
    // Le lien extérieur vers n1 reste, celui vers l'ancienne note disparaît, le lien interne arrive
    assert_eq!(b.connections.len(), 2);
    // Le contenu relu depuis B est identique à celui de A
    assert_eq!(b.shared_content(box_b.id).unwrap(), content);

    // Copie indépendante : nouveaux identifiants, liens internes conservés
    let copy = content.detached_copy();
    let old: HashSet<Id> = content.items.iter().map(|i| i.id).collect();
    assert!(copy.items.iter().all(|i| !old.contains(&i.id)));
    assert_eq!(copy.connections.len(), 1);
}

#[test]
fn counts_and_search_text() {
    let mut doc = CanvasDocument::default();
    let mut a = note(0.0, 0.0);
    a.text = "Idée de cuisine".into();
    let mut voice = CanvasItem::new(ItemKind::Voice, Rect::new(0.0, 100.0, 100.0, 60.0));
    voice.transcript = Some("penser au plan de travail".into());
    let mut link = Connection::new(a.id, voice.id, LinkDirection::Forward);
    link.label = "dépend de".into();
    doc.items = vec![container(0.0, 0.0, 300.0, 300.0), a, voice];
    doc.connections = vec![link];
    assert_eq!(doc.container_count(), 1);
    assert_eq!(doc.card_count(), 2);
    let text = doc.search_text();
    assert!(text.contains("cuisine"));
    assert!(text.contains("plan de travail"));
    assert!(text.contains("dépend de"));
}

#[test]
fn file_round_trip_and_tolerant_decoding() {
    let mut doc = CanvasDocument::default();
    let mut item = note(10.0, 20.0);
    item.text = "Bonjour".into();
    item.waveform = Some(vec![0.1, 0.5]);
    let mut link = Connection::new(item.id, item.id, LinkDirection::Forward);
    link.label = "x".into();
    doc.items = vec![item];
    doc.connections = vec![link];
    let file = CanvasFile::new(doc.clone(), Some(Viewport { offset_x: 1.0, offset_y: 2.0, zoom: 1.5 }));
    let data = json::to_string(&file).unwrap();
    let decoded: CanvasFile = json::from_str(&data).unwrap();
    assert_eq!(decoded.document, doc);
    assert_eq!(decoded.viewport.unwrap().zoom, 1.5);

    // Fichier minimal (champs absents) : valeurs par défaut
    let minimal = format!(r#"{{"id":"{}","frame":[[0,0],[10,10]]}}"#, Id::new());
    let partial: CanvasItem = json::from_str(&minimal).unwrap();
    assert_eq!(partial.kind, ItemKind::Note);
    assert_eq!(partial.color, ItemColor::Plain);
    assert!(!partial.collapsed);
}
