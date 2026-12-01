//! Canvas de test pour mesurer la fluidité du canvas (objectif de l'étape 3 : fluide à 500 éléments).
//! Utilisé seulement par une commande de développement (`dev_create_stress_canvas`, absente de l'app
//! empaquetée) et par les tests.

use nuvora_core::{CanvasDocument, CanvasItem, Connection, ItemColor, ItemKind, LinkDirection, LinkStyle, MediaInfo, Rect};

const CARD_W: f64 = 220.0;
const CARD_H: f64 = 120.0;
const GAP: f64 = 20.0;
const HEADER: f64 = nuvora_core::CONTAINER_HEADER_HEIGHT;
/// Cartes par conteneur (grille 3 × 3)
const PER_GROUP: usize = 9;

/// Document d'environ `count` éléments : des conteneurs de 9 cartes de tous les types, reliées entre
/// elles et d'un conteneur à l'autre ; un conteneur sur sept est réduit.
pub fn stress_document(count: usize) -> CanvasDocument {
    let groups = count.div_ceil(PER_GROUP + 1).max(1);
    let columns = (groups as f64).sqrt().ceil() as usize;
    let group_w = 3.0 * CARD_W + 4.0 * GAP;
    let group_h = HEADER + 3.0 * CARD_H + 4.0 * GAP;
    let colors = [ItemColor::Plain, ItemColor::Blue, ItemColor::Green, ItemColor::Orange, ItemColor::Purple];
    let mut doc = CanvasDocument::default();
    let mut z = 0.0;
    let mut previous_first: Option<nuvora_core::Id> = None;

    for g in 0..groups {
        let (gx, gy) = ((g % columns) as f64 * (group_w + 120.0), (g / columns) as f64 * (group_h + 120.0));
        let mut container = CanvasItem::new(ItemKind::Container, Rect::new(gx, gy, group_w, group_h));
        container.text = format!("Groupe {}", g + 1);
        container.color = colors[g % colors.len()];
        container.z_index = z;
        z += 1.0;
        let collapsed = g % 7 == 6;
        if collapsed {
            container.collapsed = true;
            container.expanded_height = Some(group_h);
            container.frame.height = HEADER;
        }
        let container_id = container.id;
        doc.items.push(container);

        let mut cards = Vec::new();
        for c in 0..PER_GROUP {
            let (col, row) = ((c % 3) as f64, (c / 3) as f64);
            let frame = Rect::new(gx + GAP + col * (CARD_W + GAP), gy + HEADER + GAP + row * (CARD_H + GAP), CARD_W, CARD_H);
            let mut item = CanvasItem::new(kind_for(c), frame);
            item.parent_id = Some(container_id);
            item.z_index = z;
            z += 1.0;
            match item.kind {
                ItemKind::Note => {
                    item.text = format!(
                        "# Note {}.{}\nUn peu de texte pour remplir la carte.\n- [x] Première tâche\n- [ ] Deuxième tâche",
                        g + 1,
                        c + 1
                    );
                    if c == 4 {
                        item.color = ItemColor::Yellow;
                    }
                }
                ItemKind::Link => item.url = Some(format!("https://exemple.fr/page-{}-{}", g + 1, c + 1)),
                ItemKind::Document => item.original_name = Some(format!("Rapport {}.pdf", g + 1)),
                ItemKind::Voice => {
                    item.media = Some(MediaInfo { duration: Some(42.0), ..Default::default() });
                }
                _ => {}
            }
            cards.push(item.id);
            doc.items.push(item);
        }
        // Une chaîne de liens dans le conteneur, et un lien vers le conteneur précédent
        for pair in cards.windows(2).step_by(2) {
            doc.connections.push(Connection::new(pair[0], pair[1], LinkDirection::Forward));
        }
        if let Some(prev) = previous_first {
            let mut link = Connection::new(prev, cards[0], LinkDirection::Both);
            link.style = LinkStyle::Dashed;
            link.label = format!("vers {}", g + 1);
            doc.connections.push(link);
        }
        previous_first = Some(cards[0]);
    }
    doc
}

fn kind_for(index: usize) -> ItemKind {
    match index {
        2 => ItemKind::Link,
        5 => ItemKind::Document,
        7 => ItemKind::Voice,
        _ => ItemKind::Note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stress_canvas_has_the_requested_size_and_consistent_containers() {
        let doc = stress_document(500);
        assert!(doc.items.len() >= 500 && doc.items.len() < 510, "{} éléments", doc.items.len());
        // Chaque carte est bien dans son conteneur, au sens de la géométrie (centre dans le cadre développé)
        let mut copy = doc.clone();
        for item in copy.items.iter_mut().filter(|i| i.collapsed) {
            item.collapsed = false;
            item.frame.height = item.expanded_height.unwrap();
        }
        let ids = copy.items.iter().map(|i| i.id).collect();
        copy.recompute_parents(&ids);
        for (a, b) in doc.items.iter().zip(&copy.items) {
            assert_eq!(a.parent_id, b.parent_id);
        }
        let scene = doc.scene();
        assert!(!scene.collapsed.is_empty());
        assert!(scene.items.len() < doc.card_count());
    }
}
