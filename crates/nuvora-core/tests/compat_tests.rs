//! Compatibilité avec les fichiers écrits par Nuvora Swift (`JSONEncoder.nuvora`).
//!
//! Les fichiers de test reproduisent ce qu'écrit Swift : clés triées, sans espaces, `\/`, identifiants en
//! majuscules, dates à la seconde, nombres entiers sans décimale.
//!
//! Test sur tes vraies données (non lancé par défaut, ne modifie rien) :
//! `NUVORA_DATA_DIR="$HOME/Library/Application Support/Nuvora" cargo test -p nuvora-core -- --ignored`

use std::path::Path;

use nuvora_core::*;
use serde_json::Value;

const CANVAS_SWIFT: &str = r##"{"document":{"connections":[{"color":"blue","direction":"both","from":"11111111-1111-1111-1111-111111111111","id":"AAAAAAAA-0000-0000-0000-000000000001","label":"voir aussi","style":"dashed","to":"22222222-2222-2222-2222-222222222222"}],"items":[{"collapsed":false,"color":"yellow","createdAt":"2026-11-02T09:15:00Z","frame":[[120,-40.5],[240,160]],"id":"11111111-1111-1111-1111-111111111111","kind":"note","parentID":"44444444-4444-4444-4444-444444444444","text":"# Idées\n- [ ] Acheter du pain","zIndex":3},{"asset":"5E0C1D2A-0000-0000-0000-00000000000A.m4a","collapsed":false,"color":"plain","createdAt":"2026-11-02T09:16:00Z","frame":[[400,0],[300,150]],"id":"22222222-2222-2222-2222-222222222222","kind":"voice","media":{"duration":12.5,"fileSize":48213},"text":"","transcript":"Penser au plan de travail.","waveform":[0.06,0.5,1],"zIndex":4},{"collapsed":false,"color":"teal","createdAt":"2026-11-02T09:17:00Z","frame":[[0,300],[300,250]],"id":"33333333-3333-3333-3333-333333333333","kind":"link","preview":{"failed":false,"fetchedAt":"2026-11-02T09:17:03Z","iconAsset":"icon.png","imageAsset":"image.png","title":"Apple (France)"},"text":"","url":"https:\/\/www.apple.com\/fr\/","zIndex":5},{"collapsed":true,"color":"purple","createdAt":"2026-11-01T18:00:00Z","expandedHeight":320,"frame":[[-50,-100],[480,44]],"id":"44444444-4444-4444-4444-444444444444","kind":"container","sharedID":"55555555-5555-5555-5555-555555555555","sharedStamp":"9F1B2C3D-0000-0000-0000-000000000000","text":"Pour commencer","zIndex":1},{"asset":"img.png","collapsed":false,"color":"plain","createdAt":"2026-11-02T09:18:00Z","frame":[[700,0],[360,240]],"id":"66666666-6666-6666-6666-666666666666","kind":"image","media":{"fileSize":120000,"pixelHeight":1200,"pixelWidth":1800},"originalName":"Photo \"plage\" 1\/2.png","text":"","zIndex":6}]},"version":1,"viewport":{"offsetX":-12.25,"offsetY":80,"zoom":0.75}}"##;

const LIBRARY_SWIFT: &str = r#"{"canvases":[{"cardCount":4,"color":"blue","createdAt":"2026-11-01T18:00:00Z","folderID":"77777777-7777-7777-7777-777777777777","icon":"emoji:🚀","id":"88888888-8888-8888-8888-888888888888","modifiedAt":"2026-11-30T20:51:43Z","name":"Bienvenue"}],"folders":[{"id":"77777777-7777-7777-7777-777777777777","isExpanded":true,"name":"Projets"}],"version":1}"#;

#[test]
fn canvas_written_by_swift_is_rewritten_identically() {
    let file: CanvasFile = json::from_str(CANVAS_SWIFT).unwrap();
    assert_eq!(file.document.items.len(), 5);
    assert_eq!(file.document.items[1].waveform, Some(vec![0.06, 0.5, 1.0]));
    assert_eq!(file.document.items[2].url.as_deref(), Some("https://www.apple.com/fr/"));
    assert_eq!(json::to_string(&file).unwrap(), CANVAS_SWIFT);
}

#[test]
fn library_written_by_swift_is_rewritten_identically() {
    let index: LibraryIndex = json::from_str(LIBRARY_SWIFT).unwrap();
    assert_eq!(index.canvases[0].icon.as_deref(), Some("emoji:🚀"));
    assert_eq!(index.canvases[0].color, Some(ItemColor::Blue));
    assert_eq!(json::to_string(&index).unwrap(), LIBRARY_SWIFT);
}

#[test]
fn shared_file_round_trip() {
    let canvas: CanvasFile = json::from_str(CANVAS_SWIFT).unwrap();
    let container = Id::default();
    let mut doc = canvas.document.clone();
    let mut bx = CanvasItem::new(ItemKind::Container, Rect::new(0.0, 0.0, 2000.0, 2000.0));
    bx.id = container;
    doc.items.insert(0, bx);
    let content = doc.shared_content(container).unwrap();
    let file = SharedFile { stamp: "ABC".into(), content };
    let text = json::to_string(&file).unwrap();
    let back: SharedFile = json::from_str(&text).unwrap();
    assert_eq!(back, file);
}

/// Étape 3c : les côtés choisis sont écrits seulement s'ils existent ; un fichier Swift reste identique.
#[test]
fn link_sides_are_optional_and_round_trip() {
    let mut file: CanvasFile = json::from_str(CANVAS_SWIFT).unwrap();
    assert_eq!(file.document.connections[0].from_side, None);
    file.document.connections[0].from_side = Some(LinkSide::Bottom);
    file.document.connections[0].to_side = Some(LinkSide::Left);
    let text = json::to_string(&file).unwrap();
    assert!(text.contains(r#""fromSide":"bottom""#) && text.contains(r#""toSide":"left""#));
    let back: CanvasFile = json::from_str(&text).unwrap();
    assert_eq!(back, file);
    // Valeur inconnue (version future) : côté calculé, comme les autres énumérations
    let odd = text.replace(r#""fromSide":"bottom""#, r#""fromSide":"diagonal""#);
    let read: CanvasFile = json::from_str(&odd).unwrap();
    assert_eq!(read.document.connections[0].from_side, None);
}

#[test]
fn tolerant_reading_of_unknown_values() {
    let text = r#"{"version":1,"document":{"items":[{"id":"8c1f0000-0000-4000-8000-0000000000aa","kind":"sticker","color":"chartreuse","frame":[[0,0],[10,10]],"createdAt":"2026-11-30T20:51:43.512Z"}],"connections":[{"id":"8c1f0000-0000-4000-8000-0000000000bb","from":"8c1f0000-0000-4000-8000-0000000000aa","to":"8c1f0000-0000-4000-8000-0000000000aa","direction":"sideways","style":42}]}}"#;
    let file: CanvasFile = json::from_str(text).unwrap();
    let item = &file.document.items[0];
    assert_eq!(item.kind, ItemKind::Note);
    assert_eq!(item.color, ItemColor::Plain);
    let link = &file.document.connections[0];
    assert_eq!(link.direction, LinkDirection::Forward);
    assert_eq!(link.style, LinkStyle::Solid);
    assert!(file.viewport.is_none());
    let written = json::to_string(&file).unwrap();
    // Identifiants réécrits en majuscules, date sans fraction de seconde (que Swift refuserait)
    assert!(written.contains("8C1F0000-0000-4000-8000-0000000000AA"));
    assert!(written.contains(r#""createdAt":"2026-11-30T20:51:43Z""#));
    assert!(!written.contains("viewport"));
}

#[test]
fn unreadable_file_is_an_error_not_an_empty_canvas() {
    // La règle « un fichier illisible n'est jamais écrasé » repose sur cette erreur
    assert!(json::from_str::<CanvasFile>("{\"version\":1}").is_err());
    assert!(json::from_str::<CanvasFile>("pas du json").is_err());
}

/// Relit tous les fichiers d'un vrai dossier Nuvora, les réécrit en mémoire et vérifie que rien ne se perd.
/// Ne modifie aucun fichier.
#[test]
#[ignore]
fn real_data_round_trip() {
    let Some(dir) = std::env::var_os("NUVORA_DATA_DIR") else {
        panic!("définis NUVORA_DATA_DIR, par exemple \"$HOME/Library/Application Support/Nuvora\"");
    };
    let dir = Path::new(&dir);
    let mut checked = 0;

    let library = dir.join("library.json");
    if library.exists() {
        check::<LibraryIndex>(&library);
        checked += 1;
    }
    for sub in ["Canvases", "Shared"] {
        let Ok(entries) = std::fs::read_dir(dir.join(sub)) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if sub == "Canvases" {
                let canvas = path.join("canvas.json");
                if canvas.exists() {
                    check::<CanvasFile>(&canvas);
                    checked += 1;
                }
            } else if path.extension().is_some_and(|e| e == "json") {
                check::<SharedFile>(&path);
                checked += 1;
            }
        }
    }
    println!("{checked} fichiers relus et réécrits sans perte");
    assert!(checked > 0, "aucun fichier trouvé dans {}", dir.display());
}

fn check<T: serde::de::DeserializeOwned + serde::Serialize>(path: &Path) {
    let original = std::fs::read(path).unwrap();
    let decoded: T = json::from_slice(&original).unwrap_or_else(|e| panic!("{} illisible : {e}", path.display()));
    let rewritten = json::to_vec(&decoded).unwrap();
    let a: Value = serde_json::from_slice(&original).unwrap();
    let b: Value = serde_json::from_slice(&rewritten).unwrap();
    assert!(json::same_meaning(&a, &b), "{} : le contenu change à la réécriture", path.display());
    if original != rewritten {
        println!("{} : même contenu, octets différents", path.display());
    }
}

#[test]
fn tags_are_written_only_when_there_are_some() {
    let mut file: CanvasFile = json::from_str(CANVAS_SWIFT).unwrap();
    assert!(file.document.items.iter().all(|i| i.tags.is_empty()));
    file.document.items[0].tags = vec!["essai".into(), "Livre".into()];
    let written = json::to_string(&file).unwrap();
    assert!(written.contains(r#""tags":["essai","Livre"]"#));
    let read: CanvasFile = json::from_str(&written).unwrap();
    assert_eq!(read.document.items[0].tags, ["essai", "Livre"]);
}
