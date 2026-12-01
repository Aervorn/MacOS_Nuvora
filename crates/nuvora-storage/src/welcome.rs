//! Canvas d'accueil du premier lancement (porté de `LibraryStore.createWelcomeCanvas`).

use std::collections::HashSet;

use nuvora_core::{CanvasDocument, CanvasItem, Id, ItemColor, ItemKind, LinkDirection, Rect};

use crate::library::Language;

pub fn document(language: Language) -> CanvasDocument {
    let t = |fr, en| language.pick(fr, en);
    let mut doc = CanvasDocument::default();
    let mut note = |text: &str, x: f64, y: f64, color: ItemColor, w: f64, h: f64| -> Id {
        let mut item = CanvasItem::new(ItemKind::Note, Rect::new(x, y, w, h));
        item.z_index = doc.max_z() + 1.0;
        item.color = color;
        item.text = text.to_string();
        let id = item.id;
        doc.items.push(item);
        id
    };
    let hello = note(
        t(
            "**Bienvenue dans Nuvora**\n\nUn canvas infini, 100 % local : pas de compte, pas de télémétrie. Tout reste sur ton Mac.",
            "**Welcome to Nuvora**\n\nAn infinite canvas, 100% local: no account, no telemetry. Everything stays on your Mac.",
        ),
        0.0,
        0.0,
        ItemColor::Purple,
        300.0,
        150.0,
    );
    let create = note(
        t(
            "**Créer**\n\nDouble-clique sur le fond pour une note. Dépose ici des images, vidéos, documents ou liens, ou colle-les avec ⌘V.",
            "**Create**\n\nDouble-click the background for a note. Drop images, videos, documents or links here, or paste them with ⌘V.",
        ),
        400.0,
        -80.0,
        ItemColor::Yellow,
        250.0,
        130.0,
    );
    let link = note(
        t(
            "**Relier**\n\nSurvole un élément et tire son **+** vers un autre. Clic droit sur un lien pour changer son sens ou son style.",
            "**Connect**\n\nHover over an item and drag its **+** onto another one. Right-click a link to change its direction or style.",
        ),
        400.0,
        110.0,
        ItemColor::Blue,
        250.0,
        130.0,
    );
    let navigate = note(
        t(
            "**Naviguer**\n\nDeux doigts pour te déplacer, pincer ou ⌘ + molette pour zoomer, Espace + glisser pour faire défiler. ⌘1 affiche tout.",
            "**Navigate**\n\nTwo fingers to move around, pinch or ⌘ + scroll wheel to zoom, Space + drag to pan. ⌘1 shows everything.",
        ),
        -10.0,
        230.0,
        ItemColor::Green,
        300.0,
        140.0,
    );
    doc.connect(hello, create, LinkDirection::Forward);
    doc.connect(hello, link, LinkDirection::Forward);
    doc.connect(hello, navigate, LinkDirection::Forward);
    doc.group(&HashSet::from([create, link]), t("Pour commencer", "Getting started"), 24.0);
    doc
}
