//! Sortie de la 0.2.0 : la version Tauri reprend le dossier de la version Swift (`Nuvora/`, même format). La
//! première fois qu'elle l'ouvre, elle en fait une copie complète à côté, datée, avant d'y écrire quoi que ce
//! soit (décision du 30/11/2026). Un fichier témoin dans le dossier évite de recommencer.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fsutil::copy_dir;
use crate::Result;

/// Témoin, dans le dossier des données : la version Tauri l'a déjà ouvert (et sauvegardé s'il le fallait)
pub const MARKER: &str = ".tauri-opened";

/// Sauvegarde `data_dir` dans `backups/Nuvora <stamp>` s'il contient une bibliothèque que la version Tauri n'a
/// jamais ouverte. Renvoie le dossier de la copie (`None` : rien à faire). Le témoin n'est posé qu'une fois la
/// copie réussie : en cas d'échec, l'erreur remonte et la bibliothèque n'est pas ouverte.
pub fn backup_before_first_open(data_dir: &Path, backups: &Path, stamp: &str) -> Result<Option<PathBuf>> {
    let marker = data_dir.join(MARKER);
    if marker.exists() {
        return Ok(None);
    }
    let mut copy = None;
    if data_dir.join("library.json").exists() {
        fs::create_dir_all(backups).map_err(|e| format!("{} : {e}", backups.display()))?;
        // Deux lancements dans la même minute : un suffixe
        let mut target = backups.join(format!("Nuvora {stamp}"));
        let mut n = 2;
        while target.exists() {
            target = backups.join(format!("Nuvora {stamp} ({n})"));
            n += 1;
        }
        copy_dir(data_dir, &target)?;
        copy = Some(target);
    }
    fs::create_dir_all(data_dir).map_err(|e| format!("{} : {e}", data_dir.display()))?;
    fs::write(&marker, b"Ce dossier a \xc3\xa9t\xc3\xa9 ouvert par la version Tauri de Nuvora.\n")
        .map_err(|e| format!("{} : {e}", marker.display()))?;
    Ok(copy)
}

/// Horodatage du nom de la copie : « 2026-12-02 08h15 », à l'heure du Mac
pub fn stamp_now() -> String {
    chrono::Local::now().format("%Y-%m-%d %Hh%M").to_string()
}
