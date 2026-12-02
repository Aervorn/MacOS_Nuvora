//! Première ouverture du dossier de la version Swift par la version Tauri (0.2.0), sur des dossiers temporaires.

use std::fs;

use nuvora_storage::backup::{backup_before_first_open, MARKER};

#[test]
fn the_swift_library_is_copied_once_before_the_first_open() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("Nuvora");
    let backups = root.path().join("Nuvora (sauvegardes)");
    fs::create_dir_all(data.join("Canvases/ABC/assets")).unwrap();
    fs::write(data.join("library.json"), b"{\"version\":1}").unwrap();
    fs::write(data.join("Canvases/ABC/canvas.json"), b"{}").unwrap();
    fs::write(data.join("Canvases/ABC/assets/photo.png"), b"png").unwrap();

    let copy = backup_before_first_open(&data, &backups, "2026-12-02 08h15").unwrap().unwrap();
    assert_eq!(copy, backups.join("Nuvora 2026-12-02 08h15"));
    assert_eq!(fs::read(copy.join("Canvases/ABC/assets/photo.png")).unwrap(), b"png");
    assert_eq!(fs::read(copy.join("library.json")).unwrap(), b"{\"version\":1}");
    assert!(data.join(MARKER).exists());
    // Le témoin n'est pas dans la copie : elle reste celle de la version Swift
    assert!(!copy.join(MARKER).exists());

    // Les lancements suivants ne refont rien
    assert_eq!(backup_before_first_open(&data, &backups, "2026-12-02 09h00").unwrap(), None);
    assert_eq!(fs::read_dir(&backups).unwrap().count(), 1);
}

#[test]
fn a_new_mac_has_nothing_to_copy_and_two_copies_never_collide() {
    let root = tempfile::tempdir().unwrap();
    let backups = root.path().join("sauvegardes");

    // Pas encore de bibliothèque : pas de copie, mais le témoin est posé
    let empty = root.path().join("Vide");
    assert_eq!(backup_before_first_open(&empty, &backups, "x").unwrap(), None);
    assert!(empty.join(MARKER).exists());
    assert!(!backups.exists());

    // Même minute, deux dossiers : la seconde copie prend un suffixe
    for name in ["A", "B"] {
        let dir = root.path().join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("library.json"), name).unwrap();
    }
    let a = backup_before_first_open(&root.path().join("A"), &backups, "t").unwrap().unwrap();
    let b = backup_before_first_open(&root.path().join("B"), &backups, "t").unwrap().unwrap();
    assert_eq!(a.file_name().unwrap(), "Nuvora t");
    assert_eq!(b.file_name().unwrap(), "Nuvora t (2)");
}
