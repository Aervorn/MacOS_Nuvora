//! Panneau de détails (étape 5b).

use nuvora_core::*;

fn item(kind: ItemKind, x: f64, y: f64, w: f64, h: f64) -> CanvasItem {
    CanvasItem::new(kind, Rect::new(x, y, w, h))
}

#[test]
fn relations_tasks_and_shared_container() {
    let mut doc = CanvasDocument::default();
    let mut bx = item(ItemKind::Container, 0.0, 0.0, 600.0, 400.0);
    bx.shared_id = Some(Id::new());
    bx.collapsed = false;
    let mut note = item(ItemKind::Note, 20.0, 60.0, 200.0, 100.0);
    note.text = "# Courses\n- [ ] Pain\n- [x] Lait".into();
    let mut child = item(ItemKind::Link, 900.0, 0.0, 300.0, 96.0);
    child.url = Some("https://www.exemple.fr/page".into());
    let mut parent = item(ItemKind::Document, 900.0, 300.0, 200.0, 150.0);
    parent.original_name = Some("Rapport.pdf".into());
    let sibling = item(ItemKind::Image, 900.0, 600.0, 200.0, 150.0);
    let both = item(ItemKind::Container, 1500.0, 0.0, 300.0, 200.0);
    doc.items = vec![bx.clone(), note.clone(), child.clone(), parent.clone(), sibling.clone(), both.clone()];
    let ids = doc.items.iter().map(|i| i.id).collect();
    doc.recompute_parents(&ids);
    doc.connect(note.id, child.id, LinkDirection::Forward);
    doc.connect(note.id, parent.id, LinkDirection::Backward);
    doc.connect(sibling.id, note.id, LinkDirection::None);
    let link = doc.connect(note.id, both.id, LinkDirection::Both).unwrap();
    doc.connections.iter_mut().find(|c| c.id == link.id).unwrap().label = "voir".into();

    let Some(Inspection::Item(i)) = doc.inspect(InspectTarget::Item { id: note.id }) else { panic!("élément") };
    assert_eq!(i.title.as_deref(), Some("Courses"));
    assert_eq!(i.tasks.len(), 2);
    assert_eq!(i.shared_id, bx.shared_id, "synchronisé par le conteneur qui l'englobe");
    let titles = |r: &[Relation]| r.iter().map(|x| x.other.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&i.children), vec![Some("exemple.fr".into()), None]);
    assert_eq!(i.children[1].label, "voir");
    assert_eq!(titles(&i.parents), vec![Some("Rapport.pdf".into()), None]);
    assert_eq!(i.siblings.len(), 1);
    assert_eq!(i.siblings[0].other.kind, ItemKind::Image);

    let Some(Inspection::Item(c)) = doc.inspect(InspectTarget::Item { id: bx.id }) else { panic!("conteneur") };
    assert_eq!(c.content_count, 1);
    assert_eq!(c.title, None, "conteneur sans titre : la page affiche « Sans titre »");

    let Some(Inspection::Link(l)) = doc.inspect(InspectTarget::Link { id: link.id }) else { panic!("lien") };
    assert_eq!(l.from.unwrap().title.as_deref(), Some("Courses"));
    assert_eq!(l.to.unwrap().kind, ItemKind::Container);

    assert!(doc.inspect(InspectTarget::Item { id: Id::new() }).is_none());
}
