//! Portage de `NuvoraTests/CoreTests.swift` (21 tests).

use nuvora_core::geometry::snapped;
use nuvora_core::helpers::{file_kind, format_duration, waveform_bars, WebAddress};
use nuvora_core::markdown::{Edit, MarkdownBlock, NoteMarkdown, TextRange};
use nuvora_core::model::{MAX_ZOOM, MIN_ZOOM};
use nuvora_core::*;
use std::collections::HashSet;

// ── Géométrie ────────────────────────────────────────────────────────────────

#[test]
fn curve_leaves_from_facing_sides() {
    let a = Rect::new(0.0, 0.0, 100.0, 50.0);
    let right = Rect::new(300.0, 0.0, 100.0, 50.0);
    let c = ConnectionCurve::between(&a, &right);
    assert_eq!(c.start, Point::new(100.0, 25.0));
    assert_eq!(c.end, Point::new(300.0, 25.0));
    assert!(c.end_angle().abs() < 0.001); // arrive vers la droite

    let below = Rect::new(0.0, 400.0, 100.0, 50.0);
    let v = ConnectionCurve::between(&a, &below);
    assert_eq!(v.start, Point::new(50.0, 50.0));
    assert_eq!(v.end, Point::new(50.0, 400.0));
    assert!((v.end_angle() - std::f64::consts::FRAC_PI_2).abs() < 0.001);
    assert_eq!(v.point_at(0.0), v.start);
    assert_eq!(v.point_at(1.0), v.end);
}

#[test]
fn anchored_curve_matches_between_when_sides_are_the_facing_ones() {
    let a = Rect::new(0.0, 0.0, 100.0, 50.0);
    let b = Rect::new(300.0, 120.0, 100.0, 50.0);
    assert_eq!(ConnectionCurve::anchored(&a, &b, None, None, 30.0), ConnectionCurve::between(&a, &b));
    let (s1, s2) = ConnectionCurve::facing_sides(&a, &b);
    assert_eq!((s1, s2), (LinkSide::Right, LinkSide::Left));
    assert_eq!(ConnectionCurve::anchored(&a, &b, Some(s1), Some(s2), 30.0), ConnectionCurve::between(&a, &b));
}

#[test]
fn anchored_curve_leaves_and_arrives_on_the_chosen_sides() {
    let a = Rect::new(0.0, 0.0, 100.0, 50.0);
    let b = Rect::new(300.0, 0.0, 100.0, 50.0);
    // Du bas de a vers le haut de b : départ vers le bas, arrivée par le haut (vers le bas)
    let c = ConnectionCurve::anchored(&a, &b, Some(LinkSide::Bottom), Some(LinkSide::Top), 30.0);
    assert_eq!(c.start, Point::new(50.0, 50.0));
    assert_eq!(c.end, Point::new(350.0, 0.0));
    assert!(c.control1.y > c.start.y && c.control1.x == c.start.x);
    assert!(c.control2.y < c.end.y && c.control2.x == c.end.x);
    assert!((c.end_angle() - std::f64::consts::FRAC_PI_2).abs() < 0.001);
    // Un seul côté choisi : l'autre est celui qui fait face
    let half = ConnectionCurve::anchored(&a, &b, Some(LinkSide::Top), None, 30.0);
    assert_eq!(half.end, Point::new(300.0, 25.0));
}

#[test]
fn transform_round_trip() {
    let t = CanvasTransform::new(Point::new(40.0, -20.0), 2.0);
    let p = Point::new(13.0, 7.0);
    assert_eq!(t.to_world(t.to_screen(p)), p);
    let r = Rect::new(1.0, 2.0, 30.0, 40.0);
    assert_eq!(t.rect_to_world(&t.rect_to_screen(&r)), r);
}

#[test]
fn zoom_keeps_anchor_under_cursor() {
    let t = CanvasTransform::new(Point::new(10.0, 10.0), 1.0);
    let anchor = Point::new(200.0, 150.0);
    let world = t.to_world(anchor);
    let z = t.zoomed(2.5, anchor);
    let back = z.to_screen(world);
    assert!((back.x - anchor.x).abs() < 0.0001 && (back.y - anchor.y).abs() < 0.0001);
    assert_eq!(t.zoomed(100.0, anchor).zoom, MAX_ZOOM);
    assert_eq!(t.zoomed(0.0, anchor).zoom, MIN_ZOOM);
}

#[test]
fn fitting_centers_content() {
    let rect = Rect::new(1000.0, 1000.0, 400.0, 200.0);
    let t = CanvasTransform::fitting(&rect, Size::new(1000.0, 800.0), 60.0, 1.0);
    let center = t.to_screen(rect.center());
    assert!((center.x - 500.0).abs() < 0.001 && (center.y - 400.0).abs() < 0.001);
    assert!(t.zoom <= 1.0);
}

#[test]
fn snapping() {
    assert_eq!(snapped(29.0, 20.0), 20.0);
    assert_eq!(snapped(31.0, 20.0), 40.0);
}

// ── Bibliothèque ─────────────────────────────────────────────────────────────

#[test]
fn folders_cannot_move_into_themselves() {
    let mut index = LibraryIndex::default();
    let root = LibraryFolder::new("Projets", None);
    let child = LibraryFolder::new("Maison", Some(root.id));
    let grand_child = LibraryFolder::new("Cuisine", Some(child.id));
    index.folders = vec![root.clone(), child.clone(), grand_child.clone()];
    assert!(!index.can_move(root.id, Some(grand_child.id)));
    assert!(!index.can_move(root.id, Some(root.id)));
    assert!(index.can_move(grand_child.id, None));
    assert!(index.can_move(grand_child.id, Some(root.id)));
    let names: Vec<&str> = index.path(Some(grand_child.id)).iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Projets", "Maison", "Cuisine"]);
    assert_eq!(index.folder_tree(root.id), HashSet::from([root.id, child.id, grand_child.id]));
}

#[test]
fn sorted_by_name() {
    let index = LibraryIndex {
        canvases: vec![CanvasEntry::new("b10", None), CanvasEntry::new("b2", None), CanvasEntry::new("A", None)],
        ..Default::default()
    };
    let names: Vec<&str> = index.canvases_in(None).iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["A", "b2", "b10"]);
}

#[test]
fn unique_names() {
    assert_eq!(LibraryIndex::unique_name("Canvas", &[]), "Canvas");
    assert_eq!(LibraryIndex::unique_name("Canvas", &["canvas", "Canvas 2"]), "Canvas 3");
}

// ── Outils ───────────────────────────────────────────────────────────────────

#[test]
fn web_addresses() {
    assert_eq!(WebAddress::parse("https://apple.com/fr").unwrap().href, "https://apple.com/fr");
    assert_eq!(WebAddress::parse("  apple.com ").unwrap().href, "https://apple.com");
    assert_eq!(WebAddress::parse("www.exemple.fr/page?x=1").unwrap().host, "www.exemple.fr");
    assert!(WebAddress::parse("bonjour").is_none());
    assert!(WebAddress::parse("deux mots.fr").is_none());
    assert!(WebAddress::parse("ftp://exemple.fr").is_none());
    assert!(WebAddress::parse("mailto:a@b.fr").is_none());
    assert_eq!(WebAddress::parse("https://www.apple.com/x").unwrap().display_host(), "apple.com");
}

#[test]
fn file_kinds() {
    assert_eq!(file_kind("JPG"), ItemKind::Image);
    assert_eq!(file_kind("png"), ItemKind::Image);
    assert_eq!(file_kind("mov"), ItemKind::Video);
    assert_eq!(file_kind("mp4"), ItemKind::Video);
    assert_eq!(file_kind("m4a"), ItemKind::Voice);
    assert_eq!(file_kind("pdf"), ItemKind::Document);
    assert_eq!(file_kind("xlsx"), ItemKind::Document);
    assert_eq!(file_kind("inconnu"), ItemKind::Document);
}

#[test]
fn waveform_bars_test() {
    let samples: Vec<f32> =
        (0..1000).map(|i| ((i as f64 / 10.0).sin() as f32) * if i < 500 { 0.2 } else { 1.0 }).collect();
    let bars = waveform_bars(&samples, 10);
    assert_eq!(bars.len(), 10);
    assert_eq!(bars.iter().copied().fold(0.0_f32, f32::max), 1.0);
    assert!(bars[0] < bars[9]);
    assert_eq!(waveform_bars(&[], 4), vec![0.0, 0.0, 0.0, 0.0]);
}

#[test]
fn durations() {
    assert_eq!(format_duration(0.0), "0:00");
    assert_eq!(format_duration(75.0), "1:15");
    assert_eq!(format_duration(3725.0), "1:02:05");
}

// ── Markdown des notes ───────────────────────────────────────────────────────

const SAMPLE: &str = "# Titre\nUn paragraphe\nsur deux lignes\n\n- [ ] À faire\n- [x] Fait\n- puce\n> citation\n```\ncode  ici\n```";

#[test]
fn blocks() {
    let blocks = NoteMarkdown::blocks(SAMPLE);
    assert_eq!(
        blocks,
        vec![
            MarkdownBlock::Heading { level: 1, text: "Titre".into() },
            MarkdownBlock::Paragraph { text: "Un paragraphe\nsur deux lignes".into() },
            MarkdownBlock::Task { line: 4, done: false, text: "À faire".into() },
            MarkdownBlock::Task { line: 5, done: true, text: "Fait".into() },
            MarkdownBlock::Bullet { text: "puce".into() },
            MarkdownBlock::Quote { text: "citation".into() },
            MarkdownBlock::Code { text: "code  ici".into() },
        ]
    );
    assert_eq!(NoteMarkdown::title(SAMPLE), "Titre");
}

#[test]
fn toggle_task() {
    let once = NoteMarkdown::toggle_task(SAMPLE, 4);
    let done: Vec<bool> = NoteMarkdown::tasks(&once).iter().map(|t| t.done).collect();
    assert_eq!(done, [true, true]);
    let twice = NoteMarkdown::toggle_task(&once, 4);
    assert_eq!(twice, SAMPLE);
    assert_eq!(NoteMarkdown::toggle_task(SAMPLE, 99), SAMPLE);
}

#[test]
fn not_a_task() {
    assert!(NoteMarkdown::parse_task("- [y] non").is_none());
    assert!(NoteMarkdown::parse_task("- simple puce").is_none());
    assert!(NoteMarkdown::parse_heading("#pas un titre").is_none());
}

// ── Mise en forme Markdown ───────────────────────────────────────────────────

#[test]
fn toggle_prefix() {
    assert_eq!(NoteMarkdown::toggle_prefix("- ", "un\ndeux"), "- un\n- deux");
    assert_eq!(NoteMarkdown::toggle_prefix("- ", "- un\n- deux"), "un\ndeux");
    assert_eq!(NoteMarkdown::toggle_prefix("- [ ] ", "un\n\ndeux"), "- [ ] un\n\n- [ ] deux");
    assert_eq!(NoteMarkdown::toggle_prefix("## ", ""), "## ");
    // Une seule ligne déjà marquée sur deux : on marque celle qui manque
    assert_eq!(NoteMarkdown::toggle_prefix("> ", "> un\ndeux"), "> > un\n> deux");
}

// ── Mise en forme de la sélection ────────────────────────────────────────────

#[test]
fn wrap_selection() {
    let (text, sel) = NoteMarkdown::apply(&Edit::Wrap("*".into()), "Une ligne\nDeux", TextRange::new(0, 9), "texte");
    assert_eq!(text, "*Une ligne*\nDeux");
    assert_eq!(sel, TextRange::new(1, 9));
}

#[test]
fn wrap_empty_selection_uses_placeholder() {
    let (text, sel) = NoteMarkdown::apply(&Edit::Wrap("**".into()), "ab", TextRange::new(1, 0), "texte");
    assert_eq!(text, "a**texte**b");
    assert_eq!(sel, TextRange::new(3, 5));
}

#[test]
fn prefix_on_several_lines() {
    let (text, sel) = NoteMarkdown::apply(&Edit::LinePrefix("- ".into()), "un\ndeux\ntrois", TextRange::new(1, 5), "");
    assert_eq!(text, "- un\n- deux\ntrois");
    assert_eq!(sel, TextRange::new(0, 11));
}

#[test]
fn link() {
    let (text, sel) = NoteMarkdown::apply(&Edit::Link, "voir ici", TextRange::new(5, 3), "texte");
    assert_eq!(text, "voir [ici](https://)");
    assert_eq!(sel, TextRange::new(11, 8));
}

#[test]
fn out_of_range_selection_changes_nothing() {
    let (text, _) = NoteMarkdown::apply(&Edit::Wrap("*".into()), "ab", TextRange::new(5, 2), "x");
    assert_eq!(text, "ab");
}
