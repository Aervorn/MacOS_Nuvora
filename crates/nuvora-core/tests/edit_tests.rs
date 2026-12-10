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
fn connecting_uses_the_chosen_style_and_never_duplicates() {
    let (mut doc, _, inside, outside) = sample();
    let edit = CanvasEdit::Connect {
        from: inside,
        to: outside,
        direction: LinkDirection::Both,
        style: LinkStyle::Dotted,
        color: ItemColor::Green,
        from_side: None,
        to_side: None,
    };
    let outcome = doc.apply(&edit);
    let id = outcome.selected_link.expect("lien créé");
    let link = doc.connections.iter().find(|c| c.id == id).unwrap();
    assert_eq!((link.direction, link.style, link.color), (LinkDirection::Both, LinkStyle::Dotted, ItemColor::Green));
    // Retracé sans côté choisi : pas de second lien, l'existant est sélectionné
    let again = doc.apply(&edit);
    assert!(!again.changed);
    assert_eq!(again.selected_link, Some(id));
    assert_eq!(doc.connections.len(), 1);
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
        from_side: None,
        to_side: None,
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
            from_side: None,
            to_side: None,
        })
        .selected_link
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

#[test]
fn chosen_sides_are_kept_and_can_be_given_back_to_nuvora() {
    let (mut doc, _, inside, outside) = sample();
    let id = doc
        .apply(&CanvasEdit::Connect {
            from: inside,
            to: outside,
            direction: LinkDirection::Forward,
            style: LinkStyle::Solid,
            color: ItemColor::Plain,
            from_side: Some(LinkSide::Bottom),
            to_side: Some(LinkSide::Top),
        })
        .selected_link
        .unwrap();
    let link = doc.connections.iter().find(|c| c.id == id).unwrap();
    assert_eq!((link.from_side, link.to_side), (Some(LinkSide::Bottom), Some(LinkSide::Top)));
    // Les côtés suivent les éléments quand on les déplace
    doc.apply(&CanvasEdit::Move { ids: vec![outside], dx: 0.0, dy: -500.0 });
    let scene = doc.scene();
    assert_eq!(scene.connections[0].from_side, Some(LinkSide::Bottom));
    // Ancrage automatique
    let outcome = doc.apply(&CanvasEdit::SetConnectionSides { id, from_side: None, to_side: None });
    assert!(outcome.changed);
    assert_eq!(doc.connections[0].from_side, None);
    // Une ancienne page (sans les côtés) peut toujours relier
    let json = format!(r#"{{"type":"connect","from":"{inside}","to":"{outside}","direction":"none","style":"solid","color":"plain"}}"#);
    assert!(matches!(serde_json::from_str::<CanvasEdit>(&json).unwrap(), CanvasEdit::Connect { from_side: None, .. }));
}

#[test]
fn sides_folded_on_a_collapsed_container_are_computed_again() {
    let (mut doc, bx, inside, outside) = sample();
    doc.apply(&CanvasEdit::Connect {
        from: inside,
        to: outside,
        direction: LinkDirection::Forward,
        style: LinkStyle::Solid,
        color: ItemColor::Plain,
        from_side: Some(LinkSide::Bottom),
        to_side: Some(LinkSide::Top),
    });
    doc.apply(&CanvasEdit::ToggleCollapse { id: bx });
    let line = &doc.scene().connections[0];
    assert_eq!(line.from_id, bx);
    assert_eq!((line.from_side, line.to_side), (None, Some(LinkSide::Top)));
}

/// Retracer un lien existant en visant un point d'accroche : ce lien reçoit les côtés (pas de doublon)
#[test]
fn retracing_an_existing_link_with_sides_updates_it() {
    let (mut doc, _, inside, outside) = sample();
    let connect = |from, to, from_side, to_side| CanvasEdit::Connect {
        from,
        to,
        direction: LinkDirection::Forward,
        style: LinkStyle::Solid,
        color: ItemColor::Plain,
        from_side,
        to_side,
    };
    let id = doc.apply(&connect(inside, outside, None, None)).selected_link.unwrap();
    let outcome = doc.apply(&connect(inside, outside, Some(LinkSide::Bottom), Some(LinkSide::Top)));
    assert!(outcome.changed);
    assert_eq!(outcome.selected_link, Some(id));
    assert_eq!(doc.connections.len(), 1);
    assert_eq!((doc.connections[0].from_side, doc.connections[0].to_side), (Some(LinkSide::Bottom), Some(LinkSide::Top)));
    // Tracé dans l'autre sens : les côtés sont rangés selon le sens du lien enregistré (direction inchangée)
    doc.apply(&connect(outside, inside, Some(LinkSide::Left), Some(LinkSide::Right)));
    let link = &doc.connections[0];
    assert_eq!((link.from, link.from_side, link.to_side), (inside, Some(LinkSide::Right), Some(LinkSide::Left)));
    assert_eq!(link.direction, LinkDirection::Forward);
}

// ── Étape 4b : notes ─────────────────────────────────────────────────────────

#[test]
fn a_new_note_goes_on_top_and_into_its_container() {
    let (mut doc, bx, ..) = sample();
    let outcome = doc.apply(&CanvasEdit::AddNote { frame: Rect::new(100.0, 100.0, 240.0, 160.0), text: String::new() });
    let id = outcome.created_item.expect("note créée");
    let note = doc.item(id).unwrap();
    assert_eq!(note.kind, ItemKind::Note);
    assert_eq!(note.parent_id, Some(bx));
    assert_eq!(note.z_index, doc.items.iter().map(|i| i.z_index).fold(f64::MIN, f64::max));
    // Taille minimale imposée
    let tiny = doc.apply(&CanvasEdit::AddNote { frame: Rect::new(900.0, 0.0, 10.0, 10.0), text: "x".into() });
    assert_eq!(doc.item(tiny.created_item.unwrap()).unwrap().frame.size(), Size::new(120.0, 60.0));
}

#[test]
fn text_and_tasks() {
    let (mut doc, bx, inside, _) = sample();
    doc.apply(&CanvasEdit::SetText { id: inside, text: "# Courses\n- [ ] Pain\n- [x] Lait".into() });
    doc.apply(&CanvasEdit::ToggleTask { id: inside, line: 1 });
    assert_eq!(doc.item(inside).unwrap().text, "# Courses\n- [x] Pain\n- [x] Lait");
    // Titre d'un conteneur ; on ne coche rien dans un conteneur
    doc.apply(&CanvasEdit::SetText { id: bx, text: "Maison".into() });
    assert!(!doc.apply(&CanvasEdit::ToggleTask { id: bx, line: 0 }).changed);
    assert_eq!(doc.item(bx).unwrap().text, "Maison");
    // Rendu dans la scène
    let scene = doc.scene();
    let blocks = &scene.notes[&inside];
    assert!(matches!(&blocks[0], MarkdownBlock::Heading { level: 1, .. }));
    assert!(matches!(&blocks[1], MarkdownBlock::Task { line: 1, done: true, .. }));
}

#[test]
fn notes_grow_to_their_text_but_never_shrink_or_exceed_the_limit() {
    let (mut doc, bx, inside, outside) = sample();
    let fit = |id, height| CanvasEdit::FitNotes { heights: vec![NoteHeight { id, height }] };
    assert!(fit(inside, 1.0).is_silent());
    // La note grandit, et son conteneur avec elle
    doc.apply(&fit(inside, 250.4));
    assert_eq!(doc.item(inside).unwrap().frame.height, 251.0);
    let container = doc.item(bx).unwrap().frame;
    assert!(container.max_y() >= doc.item(inside).unwrap().frame.max_y() + edit::GROW_PADDING);
    // Jamais en rétrécissant, jamais au-delà de 1 400
    assert!(!doc.apply(&fit(inside, 100.0)).changed);
    doc.apply(&fit(outside, 9000.0));
    assert_eq!(doc.item(outside).unwrap().frame.height, edit::MAX_NOTE_HEIGHT);
    // Seulement les notes
    assert!(!doc.apply(&fit(bx, 2000.0)).changed);
}

// ── Étape 5a : menus et barre d'outils ───────────────────────────────────────

#[test]
fn group_then_ungroup_selects_the_right_items() {
    let (mut doc, bx, inside, outside) = sample();
    let outcome = doc.apply(&CanvasEdit::Group { ids: vec![outside], title: "Conteneur".into() });
    let group = outcome.created_item.expect("conteneur créé");
    let frame = doc.item(group).unwrap().frame;
    assert_eq!(doc.item(outside).unwrap().parent_id, Some(group));
    assert_eq!(frame.x, 600.0 - edit::GROUP_PADDING);
    assert_eq!(frame.y, 60.0 - edit::GROUP_PADDING - CONTAINER_HEADER_HEIGHT);
    assert_eq!(doc.item(group).unwrap().text, "Conteneur");
    // Dégrouper : le conteneur disparaît, son contenu est à sélectionner ; une note n'est pas dégroupée
    let outcome = doc.apply(&CanvasEdit::Ungroup { ids: vec![bx, outside] });
    assert_eq!(outcome.select, Some(vec![inside]));
    assert!(doc.item(bx).is_none());
    assert_eq!(doc.item(inside).unwrap().parent_id, None);
    assert!(doc.item(outside).is_some());
}

#[test]
fn duplicate_copies_content_and_inner_links() {
    let (mut doc, bx, inside, outside) = sample();
    doc.apply(&CanvasEdit::Connect {
        from: inside,
        to: outside,
        direction: LinkDirection::Forward,
        style: LinkStyle::Solid,
        color: ItemColor::Plain,
        from_side: None,
        to_side: None,
    });
    let outcome = doc.apply(&CanvasEdit::Duplicate { ids: vec![bx, inside] });
    let copies = outcome.select.unwrap();
    assert_eq!(copies.len(), 1, "seulement le conteneur de premier niveau");
    let copy = doc.item(copies[0]).unwrap();
    assert_eq!(copy.frame, Rect::new(24.0, 24.0, 300.0, 200.0));
    assert_eq!(doc.items.len(), 5, "le conteneur et sa note sont copiés");
    // Le lien vers l'extérieur n'est pas copié
    assert_eq!(doc.connections.len(), 1);
}

#[test]
fn color_order_and_detach() {
    let (mut doc, bx, inside, outside) = sample();
    doc.apply(&CanvasEdit::SetColor { ids: vec![inside, outside], color: ItemColor::Teal });
    assert_eq!(doc.item(inside).unwrap().color, ItemColor::Teal);
    assert_eq!(doc.item(bx).unwrap().color, ItemColor::Plain);
    doc.apply(&CanvasEdit::SendToBack { ids: vec![outside] });
    assert!(doc.item(outside).unwrap().z_index < doc.item(bx).unwrap().z_index);
    doc.apply(&CanvasEdit::BringToFront { ids: vec![bx] });
    assert_eq!(doc.item(bx).unwrap().z_index, doc.items.iter().map(|i| i.z_index).fold(f64::MIN, f64::max));
    doc.item_mut(bx).unwrap().shared_id = Some(Id::new());
    doc.item_mut(bx).unwrap().shared_stamp = Some("ABC".into());
    doc.apply(&CanvasEdit::DetachShared { id: bx });
    assert_eq!((doc.item(bx).unwrap().shared_id, doc.item(bx).unwrap().shared_stamp.as_deref()), (None, None));
}

#[test]
fn update_and_reverse_a_link() {
    let (mut doc, _, inside, outside) = sample();
    let id = doc
        .apply(&CanvasEdit::Connect {
            from: inside,
            to: outside,
            direction: LinkDirection::Forward,
            style: LinkStyle::Solid,
            color: ItemColor::Plain,
            from_side: Some(LinkSide::Bottom),
            to_side: None,
        })
        .selected_link
        .unwrap();
    let update = |direction, style, color, label: Option<&str>| CanvasEdit::UpdateConnection {
        id,
        direction,
        style,
        color,
        label: label.map(str::to_string),
    };
    doc.apply(&update(Some(LinkDirection::Both), None, None, Some("  voir aussi ")));
    doc.apply(&update(None, Some(LinkStyle::Dashed), Some(ItemColor::Red), None));
    let link = &doc.connections[0];
    assert_eq!((link.direction, link.style, link.color), (LinkDirection::Both, LinkStyle::Dashed, ItemColor::Red));
    assert_eq!(link.label, "voir aussi");
    doc.apply(&CanvasEdit::ReverseConnection { id });
    let link = &doc.connections[0];
    assert_eq!((link.from, link.to, link.from_side, link.to_side), (outside, inside, None, Some(LinkSide::Bottom)));
}

#[test]
fn a_new_container_lands_inside_and_grows_its_parent() {
    let (mut doc, bx, ..) = sample();
    let outcome = doc.apply(&CanvasEdit::AddContainer { frame: Rect::new(50.0, 60.0, 280.0, 200.0), title: "Conteneur".into() });
    let id = outcome.created_item.unwrap();
    assert_eq!(doc.item(id).unwrap().parent_id, Some(bx));
    assert!(doc.item(bx).unwrap().frame.contains_rect(&doc.item(id).unwrap().frame));
}

#[test]
fn a_container_from_another_canvas_is_inserted_centered_on_top() {
    let (source, bx, inside, _) = sample();
    let content = source.shared_content(bx).unwrap();
    let shared = Id::new();
    let (mut doc, _, _, _) = sample();
    let edit = CanvasEdit::InsertContainer {
        center_x: 1000.0,
        center_y: 500.0,
        content: content.clone(),
        shared_id: Some(shared),
        stamp: Some("stamp".into()),
    };
    let outcome = doc.apply(&edit);
    assert!(outcome.changed);
    let created = outcome.created_item.unwrap();
    let item = doc.item(created).unwrap();
    assert_eq!(item.frame, Rect::new(850.0, 400.0, 300.0, 200.0));
    assert_eq!((item.shared_id, item.shared_stamp.as_deref()), (Some(shared), Some("stamp")));
    assert_eq!(item.z_index, doc.items.iter().map(|i| i.z_index).fold(f64::MIN, f64::max));
    // Le contenu suit, placé par rapport au nouveau coin
    let child = doc.items.iter().find(|i| i.parent_id == Some(created)).unwrap();
    assert_eq!(child.id, inside);
    assert_eq!(child.frame.origin(), Point::new(870.0, 460.0));

    // Une deuxième fois : le conteneur synchronisé est déjà là, il est seulement sélectionné
    let again = doc.apply(&edit);
    assert!(!again.changed);
    assert_eq!(again.select, Some(vec![created]));
}

#[test]
fn an_independent_copy_can_be_inserted_twice() {
    let (source, bx, _, _) = sample();
    let content = source.shared_content(bx).unwrap().detached_copy();
    let mut doc = CanvasDocument::default();
    let edit = |c: &SharedContent| CanvasEdit::InsertContainer { center_x: 0.0, center_y: 0.0, content: c.clone(), shared_id: None, stamp: None };
    doc.apply(&edit(&content));
    doc.apply(&edit(&content.detached_copy()));
    assert_eq!(doc.items.iter().filter(|i| i.is_container()).count(), 2);
    assert!(doc.items.iter().all(|i| i.shared_id.is_none()));
}

// ── Liens web (étape 6b) ─────────────────────────────────────────────────────

fn add_link(doc: &mut CanvasDocument, url: &str, height: f64) -> Option<Id> {
    doc.apply(&CanvasEdit::AddLink { frame: Rect::new(700.0, 400.0, 300.0, height), url: url.into() }).created_item
}

#[test]
fn a_web_link_is_added_only_for_a_web_address() {
    let (mut doc, bx, ..) = sample();
    assert_eq!(add_link(&mut doc, "pas une adresse", 250.0), None);
    assert_eq!(add_link(&mut doc, "ftp://exemple.fr", 250.0), None);
    let id = add_link(&mut doc, "exemple.fr/page", 250.0).unwrap();
    let item = doc.item(id).unwrap();
    assert_eq!(item.kind, ItemKind::Link);
    assert_eq!(item.url.as_deref(), Some("https://exemple.fr/page"));
    // Au-dessus des autres, et rangé dans le conteneur où il tombe
    assert!(item.z_index > doc.item(bx).unwrap().z_index);
    let inside = doc.apply(&CanvasEdit::AddLink { frame: Rect::new(10.0, 50.0, 300.0, 96.0), url: "https://a.fr".into() });
    assert_eq!(doc.item(inside.created_item.unwrap()).unwrap().parent_id, Some(bx));
}

#[test]
fn a_new_address_drops_the_preview_and_a_late_preview_is_ignored() {
    let mut doc = CanvasDocument::default();
    let id = add_link(&mut doc, "https://un.fr", 250.0).unwrap();
    let preview = LinkPreview { title: Some("Un".into()), ..LinkPreview::default() };

    // Aperçu sans image : la carte s'abaisse (300 × 250 → 300 × 96)
    let outcome = doc.apply(&CanvasEdit::SetLinkPreview { id, url: "https://un.fr".into(), preview: preview.clone() });
    assert!(outcome.changed);
    assert!(CanvasEdit::SetLinkPreview { id, url: String::new(), preview: preview.clone() }.is_silent());
    assert_eq!(doc.item(id).unwrap().frame.height, 96.0);
    assert_eq!(doc.item(id).unwrap().preview.as_ref().unwrap().title.as_deref(), Some("Un"));

    // Avec une image : elle remonte à 250
    let with_image = LinkPreview { image_asset: Some("A.png".into()), ..preview.clone() };
    doc.apply(&CanvasEdit::SetLinkPreview { id, url: "https://un.fr".into(), preview: with_image });
    assert_eq!(doc.item(id).unwrap().frame.height, 250.0);

    // Nouvelle adresse : plus d'aperçu ; celui de l'ancienne adresse, arrivé trop tard, est ignoré
    doc.apply(&CanvasEdit::SetAddress { id, url: "deux.fr".into() });
    assert_eq!(doc.item(id).unwrap().url.as_deref(), Some("https://deux.fr"));
    assert_eq!(doc.item(id).unwrap().preview, None);
    let late = doc.apply(&CanvasEdit::SetLinkPreview { id, url: "https://un.fr".into(), preview });
    assert!(!late.changed);

    // Adresse invalide : rien ne change
    assert!(!doc.apply(&CanvasEdit::SetAddress { id, url: "pas une adresse".into() }).changed);
}

#[test]
fn a_resized_link_card_keeps_its_size_when_the_preview_arrives() {
    let mut doc = CanvasDocument::default();
    let id = add_link(&mut doc, "https://un.fr", 250.0).unwrap();
    doc.apply(&CanvasEdit::Resize { id, frame: Rect::new(700.0, 400.0, 320.0, 250.0) });
    doc.apply(&CanvasEdit::SetLinkPreview { id, url: "https://un.fr".into(), preview: LinkPreview::default() });
    assert_eq!(doc.item(id).unwrap().frame.height, 250.0);
}

// ── Étiquettes (DA de décembre 2026) ─────────────────────────────────────────

#[test]
fn tags_are_normalized_and_never_doubled() {
    use nuvora_core::helpers::{normalize_tag, tag_color};
    assert_eq!(normalize_tag("  #Lecture   du soir "), Some("Lecture du soir".into()));
    assert_eq!(normalize_tag(" # "), None);
    assert_eq!(normalize_tag(&"x".repeat(60)).unwrap().chars().count(), 40);
    // Même couleur pour un même nom, majuscules comprises, et jamais neutre
    assert_eq!(tag_color("Essai"), tag_color("essai"));
    assert_ne!(tag_color("essai"), ItemColor::Plain);

    let (mut doc, bx, inside, outside) = sample();
    let outcome = doc.apply(&CanvasEdit::SetTags { ids: vec![bx, inside, outside], add: vec!["#essai".into(), "Livre".into()], remove: vec![] });
    assert!(outcome.changed);
    assert!(doc.item(bx).unwrap().tags.is_empty(), "pas d'étiquettes sur un conteneur");
    assert_eq!(doc.item(inside).unwrap().tags, ["essai", "Livre"]);
    // Déjà là (sans tenir compte des majuscules) : rien ne change
    assert!(!doc.apply(&CanvasEdit::SetTags { ids: vec![inside], add: vec!["ESSAI".into()], remove: vec![] }).changed);
    doc.apply(&CanvasEdit::SetTags { ids: vec![inside], add: vec![], remove: vec!["livre".into()] });
    assert_eq!(doc.item(inside).unwrap().tags, ["essai"]);
    // La recherche les trouve, avec ou sans #
    assert!(doc.search_text().contains("#essai"));
    // Dupliquer garde les étiquettes
    let copy = doc.apply(&CanvasEdit::Duplicate { ids: vec![inside] }).select.unwrap()[0];
    assert_eq!(doc.item(copy).unwrap().tags, ["essai"]);
}

#[test]
fn the_library_keeps_one_color_per_tag() {
    let mut index = LibraryIndex::default();
    assert!(index.register_tags(&["Livre".into(), "essai".into(), "livre".into()]));
    assert_eq!(index.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["essai", "Livre"]);
    assert!(!index.register_tags(&["ESSAI".into()]));
    assert!(index.set_tag_color("LIVRE", ItemColor::Teal));
    assert_eq!(index.tags[1].color, ItemColor::Teal);
    assert!(!index.set_tag_color("livre", ItemColor::Teal));
    // Lue et réécrite sans perte ; une bibliothèque sans étiquettes n'écrit pas le champ
    let json = serde_json::to_string(&index).unwrap();
    assert_eq!(serde_json::from_str::<LibraryIndex>(&json).unwrap(), index);
    assert!(!serde_json::to_string(&LibraryIndex::default()).unwrap().contains("tags"));
}

// ── Décembre 2026 : texte libre et émojis ────────────────────────────────────

#[test]
fn free_text_fits_its_height_both_ways_and_keeps_its_size() {
    let (mut doc, bx, ..) = sample();
    let outcome = doc.apply(&CanvasEdit::AddText {
        frame: Rect::new(100.0, 100.0, 200.0, 30.0),
        text: "# Titre".into(),
        size: Some(TextSize::Large),
    });
    let id = outcome.created_item.expect("texte créé");
    let text = doc.item(id).unwrap();
    assert_eq!((text.kind, text.parent_id, text.text_size), (ItemKind::Text, Some(bx), Some(TextSize::Large)));
    assert!(doc.scene().notes.contains_key(&id));
    let fit = |height| CanvasEdit::FitNotes { heights: vec![NoteHeight { id, height }] };
    doc.apply(&fit(80.2));
    assert_eq!(doc.item(id).unwrap().frame.height, 81.0);
    // Contrairement aux notes, il rétrécit, jamais sous la taille minimale
    doc.apply(&fit(41.0));
    assert_eq!(doc.item(id).unwrap().frame.height, 41.0);
    doc.apply(&fit(2.0));
    assert_eq!(doc.item(id).unwrap().frame.height, 20.0);
    // Taille moyenne : rien d'enregistré ; seulement sur les textes libres
    doc.apply(&CanvasEdit::SetTextSize { ids: vec![id, bx], size: TextSize::Medium });
    assert_eq!(doc.item(id).unwrap().text_size, None);
    assert!(!doc.apply(&CanvasEdit::SetTextSize { ids: vec![bx], size: TextSize::Huge }).changed);
    assert_eq!(doc.item(id).unwrap().display_title().as_deref(), Some("Titre"));
}

#[test]
fn emojis_stay_square_and_never_empty() {
    let (mut doc, ..) = sample();
    assert!(doc.apply(&CanvasEdit::AddEmoji { frame: Rect::new(0.0, 400.0, 64.0, 64.0), emoji: "  ".into() }).created_item.is_none());
    let id = doc
        .apply(&CanvasEdit::AddEmoji { frame: Rect::new(0.0, 400.0, 64.0, 40.0), emoji: " 🚀 ".into() })
        .created_item
        .expect("émoji créé");
    let emoji = doc.item(id).unwrap();
    assert_eq!((emoji.kind, emoji.text.as_str(), emoji.frame.size()), (ItemKind::Emoji, "🚀", Size::new(64.0, 64.0)));
    doc.apply(&CanvasEdit::Resize { id, frame: Rect::new(0.0, 400.0, 120.0, 90.0) });
    assert_eq!(doc.item(id).unwrap().frame.size(), Size::new(120.0, 120.0));
    // Remplacé par un autre, jamais effacé
    doc.apply(&CanvasEdit::SetText { id, text: "🌱".into() });
    assert!(!doc.apply(&CanvasEdit::SetText { id, text: "".into() }).changed);
    assert_eq!(doc.item(id).unwrap().text, "🌱");
    assert!(!doc.scene().notes.contains_key(&id));
}

#[test]
fn files_without_the_new_fields_still_read() {
    // Type inconnu d'une future version : une note ; taille inconnue : absente
    let json = r#"{"id":"6F9619FF-8B86-D011-B42D-00C04FC964FF","kind":"text","frame":[[0,0],[100,30]],"textSize":"gigantic"}"#;
    let item: CanvasItem = serde_json::from_str(json).unwrap();
    assert_eq!((item.kind, item.text_size), (ItemKind::Text, None));
}

#[test]
fn cards_sent_to_another_canvas_keep_their_layout_links_and_content() {
    let (source, bx, inside, outside) = sample();
    let mut source = source;
    source.connect(inside, outside, LinkDirection::Forward);
    // Le conteneur (avec sa note) et la note dehors, reliés
    let content = source.extract(&[bx, outside].into_iter().collect());
    assert_eq!(content.items.len(), 3);
    assert_eq!(content.connections.len(), 1);
    // Seulement la note du conteneur : elle sort de son conteneur
    let alone = source.extract(&[inside].into_iter().collect());
    assert_eq!(alone.items[0].parent_id, None);
    assert!(alone.connections.is_empty());

    let mut target = CanvasDocument::default();
    target.items.push(note(0.0, 0.0));
    let outcome = target.apply(&CanvasEdit::Paste { content: content.clone() });
    let roots = outcome.select.expect("éléments collés sélectionnés");
    assert_eq!(roots.len(), 2);
    assert_eq!(target.items.len(), 4);
    assert!(target.items.iter().all(|i| i.id != bx && i.id != inside), "nouveaux identifiants");
    // Sous le contenu existant (note de 60 de haut), même disposition
    let pasted_box = target.items.iter().find(|i| i.is_container()).unwrap();
    assert_eq!((pasted_box.frame.x, pasted_box.frame.y), (0.0, 120.0));
    let pasted_inside = target.items.iter().find(|i| i.parent_id == Some(pasted_box.id)).unwrap();
    assert_eq!(pasted_inside.frame.x - pasted_box.frame.x, 20.0);
    assert_eq!(pasted_inside.created_at, source.item(inside).unwrap().created_at);
    let link = &target.connections[0];
    assert_eq!(link.from, pasted_inside.id);
    assert!(!target.apply(&CanvasEdit::Paste { content: CanvasDocument::default() }).changed);
}

#[test]
fn highlight_stays_on_top_without_links_or_tags_and_moves_on_its_own() {
    let mut doc = CanvasDocument::default();
    let note = doc.apply(&CanvasEdit::AddNote { frame: Rect::new(0.0, 0.0, 240.0, 160.0), text: "a".into() }).created_item.unwrap();
    let mark = doc.apply(&CanvasEdit::AddHighlight { frame: Rect::new(10.0, 10.0, 200.0, 28.0) }).created_item.unwrap();
    assert_eq!(doc.item(mark).unwrap().kind, ItemKind::Highlight);
    assert_eq!(doc.item(mark).unwrap().color, ItemColor::Yellow);

    // Toujours dessiné au-dessus, même quand la note passe au premier plan
    doc.apply(&CanvasEdit::BringToFront { ids: vec![note] });
    assert_eq!(doc.scene().items.last().unwrap().id, mark);
    assert_eq!(doc.scene().card_count, 1);

    // Ni lien ni étiquette
    doc.apply(&CanvasEdit::Connect {
        from: note,
        to: mark,
        direction: LinkDirection::Forward,
        style: LinkStyle::Solid,
        color: ItemColor::Plain,
        from_side: None,
        to_side: None,
    });
    assert!(doc.connections.is_empty());
    doc.apply(&CanvasEdit::SetTags { ids: vec![mark], add: vec!["x".into()], remove: vec![] });
    assert!(doc.item(mark).unwrap().tags.is_empty());

    // Il reste libre : déplacer la note ne le déplace pas
    doc.apply(&CanvasEdit::Move { ids: vec![note], dx: 50.0, dy: 0.0 });
    assert_eq!(doc.item(mark).unwrap().frame, Rect::new(10.0, 10.0, 200.0, 28.0));

    // Relu tel quel depuis le JSON
    let json = serde_json::to_string(doc.item(mark).unwrap()).unwrap();
    assert!(json.contains("\"highlight\""));
}
