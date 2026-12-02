//! Réglages, polices installées et gestionnaire de fichiers (étape 5d), sur des dossiers temporaires.

use std::fs;
use std::path::Path;

use nuvora_core::{ItemColor, LinkDirection};
use nuvora_storage::files::{self, FileViewer};
use nuvora_storage::fonts;
use nuvora_storage::settings::{Appearance, FileManagerMode, GridStyle, LanguageChoice, Settings, Theme};

fn write_plist(path: &Path, entries: Vec<(&str, plist::Value)>) {
    let dict: plist::Dictionary = entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    plist::Value::Dictionary(dict).to_file_binary(path).unwrap();
}

#[test]
fn first_launch_takes_the_swift_preferences_without_touching_them() {
    let data = tempfile::tempdir().unwrap();
    let prefs_dir = tempfile::tempdir().unwrap();
    let prefs = prefs_dir.path().join("io.github.aervorn.nuvora.plist");
    write_plist(
        &prefs,
        vec![
            ("appearance", "dark".into()),
            ("appearance.theme", "ocean".into()),
            ("appearance.canvasFont", "Avenir Next".into()),
            ("save.autosaveMinutes", plist::Value::Integer(5.into())),
            ("canvas.gridStyle", "lines".into()),
            ("canvas.showMinimap", false.into()),
            ("canvas.defaultDirection", "both".into()),
            ("canvas.linkColor", "blue".into()),
            ("files.managerMode", "finder".into()),
            ("library.lastCanvas", "95f1cd91-0345-4e80-b76e-ea06c2096f8f".into()),
            ("AppleLanguages", plist::Value::Array(vec!["en-GB".into()])),
            // Réglage de Sparkle : « rechercher automatiquement les mises à jour » décoché
            ("SUEnableAutomaticChecks", false.into()),
            // Ce que WebKit ou macOS ajoutent dans le même domaine est ignoré
            ("NSWindow Frame main", "0 0 100 100".into()),
        ],
    );
    let before = fs::read(&prefs).unwrap();

    let loaded = Settings::load(data.path(), Some(&prefs)).unwrap();
    assert!(loaded.created && loaded.imported_from_swift);
    let s = &loaded.settings;
    assert_eq!((s.appearance, s.theme, s.language), (Appearance::Dark, Theme::Ocean, LanguageChoice::En));
    assert_eq!(s.canvas_font, "Avenir Next");
    assert_eq!(s.ui_font, "");
    assert_eq!(s.autosave_minutes, 5);
    assert_eq!((s.grid_style, s.show_minimap), (GridStyle::Lines, false));
    assert_eq!((s.link_direction, s.link_color), (LinkDirection::Both, ItemColor::Blue));
    assert_eq!(s.file_manager, FileManagerMode::Finder);
    assert_eq!(s.last_canvas.unwrap().to_string(), "95F1CD91-0345-4E80-B76E-EA06C2096F8F");
    assert!(s.show_containers && s.fetch_link_previews); // absents : valeurs par défaut
    assert!(!s.check_for_updates);
    assert_eq!(fs::read(&prefs).unwrap(), before);

    // Ensuite, c'est settings.json qui fait foi
    let mut changed = loaded.settings.clone();
    changed.theme = Theme::Rose;
    changed.save(data.path()).unwrap();
    let again = Settings::load(data.path(), Some(&prefs)).unwrap();
    assert!(!again.created);
    assert_eq!(again.settings.theme, Theme::Rose);
}

#[test]
fn a_bad_value_only_resets_itself() {
    let data = tempfile::tempdir().unwrap();
    fs::write(
        Settings::path(data.path()),
        r#"{ "theme": "turquoise", "appearance": "light", "autosaveMinutes": 7, "showMinimap": "oui", "uiFont": "Georgia" }"#,
    )
    .unwrap();
    let s = Settings::load(data.path(), None).unwrap().settings;
    assert_eq!(s.theme, Theme::System);
    assert_eq!(s.appearance, Appearance::Light);
    assert_eq!(s.autosave_minutes, 0);
    assert!(s.show_minimap);
    assert_eq!(s.ui_font, "Georgia");
}

#[test]
fn an_unreadable_file_is_set_aside_and_no_swift_preferences_means_defaults() {
    let data = tempfile::tempdir().unwrap();
    fs::write(Settings::path(data.path()), "pas du JSON").unwrap();
    let loaded = Settings::load(data.path(), Some(Path::new("/nulle/part.plist"))).unwrap();
    assert!(loaded.created && !loaded.imported_from_swift);
    assert_eq!(loaded.settings, Settings::default());
    let aside: Vec<_> = fs::read_dir(data.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("settings-"))
        .collect();
    assert_eq!(aside.len(), 1);
    assert_eq!(fs::read_to_string(data.path().join(&aside[0])).unwrap(), "pas du JSON");
}

/// Police minimale : en-tête sfnt, une table `name` avec un nom de famille (n° 1) et un nom typographique (n° 16)
fn tiny_font(family: &str, typographic: Option<&str>) -> Vec<u8> {
    let utf16 = |s: &str| s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect::<Vec<u8>>();
    let mut records = vec![(3u16, 1u16, 0x0409u16, 1u16, utf16(family))];
    if let Some(t) = typographic {
        records.push((3, 1, 0x0409, 16, utf16(t)));
    }
    let mut strings: Vec<u8> = Vec::new();
    let mut table: Vec<u8> = Vec::new();
    table.extend(0u16.to_be_bytes());
    table.extend((records.len() as u16).to_be_bytes());
    table.extend((6 + 12 * records.len() as u16).to_be_bytes());
    for (platform, encoding, language, id, text) in &records {
        for v in [*platform, *encoding, *language, *id, text.len() as u16, strings.len() as u16] {
            table.extend(v.to_be_bytes());
        }
        strings.extend(text);
    }
    table.extend(strings);
    let mut font: Vec<u8> = Vec::new();
    font.extend(0x0001_0000u32.to_be_bytes());
    font.extend(1u16.to_be_bytes());
    font.extend([0u8; 6]);
    font.extend(b"name");
    font.extend(0u32.to_be_bytes());
    font.extend(28u32.to_be_bytes()); // 12 (en-tête) + 16 (une entrée)
    font.extend((table.len() as u32).to_be_bytes());
    font.extend(table);
    font
}

#[test]
fn installed_font_families_are_read_from_the_name_table() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("Sous-dossier")).unwrap();
    fs::write(dir.path().join("Avenir.ttf"), tiny_font("Avenir Next Demi Bold", Some("Avenir Next"))).unwrap();
    fs::write(dir.path().join("Sous-dossier/Georgia.otf"), tiny_font("Georgia", None)).unwrap();
    fs::write(dir.path().join("Avenir-Italic.ttf"), tiny_font("Avenir Next Italic", Some("Avenir Next"))).unwrap();
    fs::write(dir.path().join("SFNS.ttf"), tiny_font(".SF NS", None)).unwrap();
    fs::write(dir.path().join("abimée.ttf"), b"rien").unwrap();
    fs::write(dir.path().join("notes.txt"), b"rien").unwrap();
    assert_eq!(fonts::families(&[dir.path().to_path_buf()]), ["Avenir Next", "Georgia"]);
}

#[test]
fn the_file_manager_follows_the_settings() {
    let dir = tempfile::tempdir().unwrap();
    let global = dir.path().join(".GlobalPreferences.plist");
    let mut settings = Settings::default();
    // Rien de déclaré : le Finder
    assert_eq!(files::viewer(&settings, &global), FileViewer::Finder);
    write_plist(&global, vec![("NSFileViewer", "com.cocoatech.PathFinder".into())]);
    assert_eq!(files::viewer(&settings, &global), FileViewer::Bundle("com.cocoatech.PathFinder".into()));
    settings.file_manager = FileManagerMode::Finder;
    assert_eq!(files::viewer(&settings, &global), FileViewer::Finder);
    // App choisie qui n'existe plus : le Finder
    settings.file_manager = FileManagerMode::Custom;
    settings.file_manager_path = "/Applications/Disparue.app".into();
    assert_eq!(files::viewer(&settings, &global), FileViewer::Finder);
    let app = dir.path().join("ForkLift.app");
    fs::create_dir(&app).unwrap();
    settings.file_manager_path = app.display().to_string();
    assert_eq!(files::viewer(&settings, &global), FileViewer::App(app.clone()));
    assert_eq!(files::app_name(&app), "ForkLift");

    // Le Finder sélectionne le fichier, une autre app ouvre son dossier
    let file = dir.path().join("canvas.json");
    fs::write(&file, b"{}").unwrap();
    assert_eq!(files::open_arguments(&FileViewer::Finder, &file), ["-R".to_string(), file.display().to_string()]);
    assert_eq!(
        files::open_arguments(&FileViewer::App(app.clone()), &file),
        ["-a".to_string(), app.display().to_string(), dir.path().display().to_string()]
    );
}
