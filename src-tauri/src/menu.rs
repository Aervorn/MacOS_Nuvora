//! Menus de macOS (étape 8), repris de la version Swift (`NuvoraApp.swift` : `LibraryCommands`,
//! `CanvasCommands`), dans la langue de l'interface. Construits de zéro, comme pour Octopus.
//!
//! Les éléments propres à Nuvora envoient leur identifiant à la page (`menu`), qui fait l'action. Leurs
//! raccourcis sont aussi traités par la page au clavier : WebKit lui donne la touche d'abord, et le menu ne la
//! reçoit que si la page ne l'a pas prise. La page ignore donc un `menu` qui suit de près le même raccourci
//! traité au clavier (`src/app/menu.ts`). Couper / Copier / Coller, plein écran et la fenêtre restent ceux de
//! macOS. La page appelle `set_menu_language` au lancement et à chaque changement de langue.

use tauri::menu::{Menu, MenuBuilder, MenuItem, Submenu, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

/// Éléments propres à Nuvora : identifiant, raccourci (`None` : sans raccourci), libellés français et anglais
pub const ITEMS: &[(&str, Option<&str>, &str, &str)] = &[
    ("about", None, "À propos de Nuvora", "About Nuvora"),
    ("check-updates", None, "Rechercher les mises à jour…", "Check for Updates…"),
    ("settings", Some("CmdOrCtrl+,"), "Réglages…", "Settings…"),
    // Fichier
    ("new-canvas", Some("CmdOrCtrl+N"), "Nouveau canvas", "New Canvas"),
    ("new-folder", Some("CmdOrCtrl+Shift+N"), "Nouveau dossier", "New Folder"),
    ("palette", Some("CmdOrCtrl+K"), "Rechercher et commandes…", "Search and Commands…"),
    ("capture", None, "Capture rapide (⌃⌥⌘N)…", "Quick Capture (⌃⌥⌘N)…"),
    ("export-png", None, "Exporter en PNG…", "Export as PNG…"),
    ("export-pdf", None, "Exporter en PDF…", "Export as PDF…"),
    ("export-markdown", None, "Exporter en Markdown…", "Export as Markdown…"),
    ("import-markdown", None, "Importer un dossier Markdown…", "Import a Markdown Folder…"),
    ("save", Some("CmdOrCtrl+S"), "Enregistrer", "Save"),
    // Édition : agissent sur le texte en cours de saisie, sinon sur le canvas
    ("undo", Some("CmdOrCtrl+Z"), "Annuler", "Undo"),
    ("redo", Some("CmdOrCtrl+Shift+Z"), "Rétablir", "Redo"),
    ("select-all", Some("CmdOrCtrl+A"), "Tout sélectionner", "Select All"),
    // Insertion
    ("insert-note", Some("CmdOrCtrl+Alt+1"), "Note", "Note"),
    ("insert-voice", Some("CmdOrCtrl+Alt+2"), "Note vocale…", "Voice Note…"),
    ("insert-file", Some("CmdOrCtrl+Alt+3"), "Fichier…", "File…"),
    ("insert-link", Some("CmdOrCtrl+Alt+4"), "Lien web…", "Web Link…"),
    ("insert-container", Some("CmdOrCtrl+Alt+5"), "Conteneur", "Container"),
    ("insert-text", Some("CmdOrCtrl+Alt+6"), "Texte libre", "Free Text"),
    ("insert-emoji", Some("CmdOrCtrl+Alt+7"), "Émoji…", "Emoji…"),
    ("insert-highlight", Some("CmdOrCtrl+Alt+8"), "Surligneur", "Highlighter"),
    // Canvas
    ("duplicate", Some("CmdOrCtrl+D"), "Dupliquer", "Duplicate"),
    ("group", Some("CmdOrCtrl+G"), "Grouper dans un conteneur", "Group in a Container"),
    ("ungroup", Some("CmdOrCtrl+Shift+G"), "Dégrouper", "Ungroup"),
    ("connect", Some("CmdOrCtrl+L"), "Relier les deux éléments", "Connect the Two Items"),
    ("bring-to-front", Some("CmdOrCtrl+Shift+]"), "Premier plan", "Bring to Front"),
    ("send-to-back", Some("CmdOrCtrl+Shift+["), "Arrière-plan", "Send to Back"),
    // Présentation
    ("zoom-in", Some("CmdOrCtrl+="), "Zoom avant", "Zoom In"),
    ("zoom-out", Some("CmdOrCtrl+-"), "Zoom arrière", "Zoom Out"),
    ("actual-size", Some("CmdOrCtrl+0"), "Taille réelle", "Actual Size"),
    ("fit-all", Some("CmdOrCtrl+1"), "Tout afficher", "Show All Items"),
    ("timeline", Some("CmdOrCtrl+Y"), "Chronologie", "Timeline"),
    ("toggle-sidebar", None, "Afficher ou masquer la barre latérale", "Show or Hide Sidebar"),
    ("toggle-inspector", None, "Afficher ou masquer les détails", "Show or Hide Details"),
];

/// Libellés des menus et des éléments standard
struct Labels {
    services: &'static str,
    hide: &'static str,
    hide_others: &'static str,
    show_all: &'static str,
    quit: &'static str,
    file: &'static str,
    close: &'static str,
    edit: &'static str,
    cut: &'static str,
    copy: &'static str,
    paste: &'static str,
    insert: &'static str,
    canvas: &'static str,
    view: &'static str,
    fullscreen: &'static str,
    window: &'static str,
    minimize: &'static str,
    zoom: &'static str,
}

fn labels(french: bool) -> Labels {
    if french {
        Labels {
            services: "Services",
            hide: "Masquer Nuvora",
            hide_others: "Masquer les autres",
            show_all: "Tout afficher",
            quit: "Quitter Nuvora",
            file: "Fichier",
            close: "Fermer la fenêtre",
            edit: "Édition",
            cut: "Couper",
            copy: "Copier",
            paste: "Coller",
            insert: "Insertion",
            canvas: "Canvas",
            view: "Présentation",
            fullscreen: "Passer en mode plein écran",
            window: "Fenêtre",
            minimize: "Placer dans le Dock",
            zoom: "Zoom",
        }
    } else {
        Labels {
            services: "Services",
            hide: "Hide Nuvora",
            hide_others: "Hide Others",
            show_all: "Show All",
            quit: "Quit Nuvora",
            file: "File",
            close: "Close Window",
            edit: "Edit",
            cut: "Cut",
            copy: "Copy",
            paste: "Paste",
            insert: "Insert",
            canvas: "Canvas",
            view: "View",
            fullscreen: "Enter Full Screen",
            window: "Window",
            minimize: "Minimize",
            zoom: "Zoom",
        }
    }
}

fn build<R: Runtime>(app: &AppHandle<R>, french: bool) -> tauri::Result<Menu<R>> {
    let l = labels(french);
    let item = |id: &str| -> tauri::Result<MenuItem<R>> {
        let (_, accelerator, fr, en) = ITEMS.iter().find(|(i, ..)| *i == id).expect("élément de menu inconnu");
        MenuItem::with_id(app, id, if french { fr } else { en }, true, *accelerator)
    };
    let submenu = |title: &str, ids: &[&str]| -> tauri::Result<Submenu<R>> {
        let mut builder = SubmenuBuilder::new(app, title);
        for id in ids {
            builder = if *id == "-" { builder.separator() } else { builder.item(&item(id)?) };
        }
        builder.build()
    };

    let app_menu = SubmenuBuilder::new(app, "Nuvora")
        .item(&item("about")?)
        .item(&item("check-updates")?)
        .separator()
        .item(&item("settings")?)
        .separator()
        .services_with_text(l.services)
        .separator()
        .hide_with_text(l.hide)
        .hide_others_with_text(l.hide_others)
        .show_all_with_text(l.show_all)
        .separator()
        .quit_with_text(l.quit)
        .build()?;
    let file = SubmenuBuilder::new(app, l.file)
        .item(&item("new-canvas")?)
        .item(&item("new-folder")?)
        .separator()
        .item(&item("palette")?)
        .item(&item("capture")?)
        .separator()
        .item(&item("export-png")?)
        .item(&item("export-pdf")?)
        .item(&item("export-markdown")?)
        .item(&item("import-markdown")?)
        .separator()
        .item(&item("save")?)
        .close_window_with_text(l.close)
        .build()?;
    let edit = SubmenuBuilder::new(app, l.edit)
        .item(&item("undo")?)
        .item(&item("redo")?)
        .separator()
        .cut_with_text(l.cut)
        .copy_with_text(l.copy)
        .paste_with_text(l.paste)
        .item(&item("select-all")?)
        .build()?;
    let insert = submenu(l.insert, &["insert-note", "insert-voice", "insert-file", "insert-link", "insert-container", "insert-text", "insert-emoji", "insert-highlight"])?;
    let canvas = submenu(l.canvas, &["duplicate", "group", "ungroup", "connect", "-", "bring-to-front", "send-to-back"])?;
    let view = SubmenuBuilder::new(app, l.view)
        .item(&item("zoom-in")?)
        .item(&item("zoom-out")?)
        .item(&item("actual-size")?)
        .item(&item("fit-all")?)
        .separator()
        .item(&item("timeline")?)
        .separator()
        .item(&item("toggle-sidebar")?)
        .item(&item("toggle-inspector")?)
        .separator()
        .fullscreen_with_text(l.fullscreen)
        .build()?;
    let window = SubmenuBuilder::new(app, l.window).minimize_with_text(l.minimize).maximize_with_text(l.zoom).build()?;
    MenuBuilder::new(app).items(&[&app_menu, &file, &edit, &insert, &canvas, &view, &window]).build()
}

/// Pose le menu (au lancement, puis à chaque changement de langue). Un échec laisse le menu précédent.
pub fn install<R: Runtime>(app: &AppHandle<R>, language: &str) {
    match build(app, language.starts_with("fr")) {
        Ok(menu) => {
            if let Err(e) = app.set_menu(menu) {
                eprintln!("Menu : {e}");
            }
        }
        Err(e) => eprintln!("Menu : {e}"),
    }
}

/// Un élément propre à Nuvora : son identifiant part à la page
pub fn on_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if ITEMS.iter().any(|(i, ..)| *i == id) {
        let _ = app.emit("menu", id);
    }
}

/// Langue de l'interface (« fr » ou « en ») : le menu suit
#[tauri::command]
pub fn set_menu_language(app: AppHandle, language: String) {
    install(&app, &language);
}

#[cfg(test)]
mod tests {
    use super::ITEMS;
    use std::collections::HashSet;

    /// Un raccourci mal écrit ferait échouer tout le menu au lancement : ils sont tous lus ici
    #[test]
    fn every_shortcut_is_understood_and_unique() {
        let mut seen = HashSet::new();
        for (id, accelerator, fr, en) in ITEMS {
            assert!(!fr.is_empty() && !en.is_empty(), "{id}");
            if let Some(accelerator) = accelerator {
                accelerator.parse::<muda::accelerator::Accelerator>().unwrap_or_else(|e| panic!("{id} : {accelerator} : {e}"));
                assert!(seen.insert(*accelerator), "raccourci en double : {accelerator}");
            }
        }
        let ids: HashSet<_> = ITEMS.iter().map(|(id, ..)| id).collect();
        assert_eq!(ids.len(), ITEMS.len(), "identifiant en double");
    }
}
