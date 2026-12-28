//! Fichiers des conteneurs partagés (`Shared/`), porté de `SharedStore.swift` : un fichier par conteneur,
//! et les fichiers qu'il utilise dans `Shared/assets/`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use nuvora_core::{json, Id, SharedContent, SharedFile};

use crate::fsutil::{copy_atomic, write_atomic};
use crate::Result;

pub fn file_path(dir: &Path, id: Id) -> PathBuf {
    dir.join(format!("{id}.json"))
}

pub fn assets_dir(dir: &Path) -> PathBuf {
    dir.join("assets")
}

/// Dernière version publiée (`None` : jamais publiée, ou illisible)
pub fn read(dir: &Path, id: Id) -> Option<SharedFile> {
    let data = fs::read(file_path(dir, id)).ok()?;
    json::from_slice(&data).ok()
}

/// Publie le contenu s'il a changé. Renvoie la version (inchangée si le contenu est le même).
pub fn write(dir: &Path, id: Id, content: &SharedContent) -> Result<String> {
    let encoded = json::to_string(content).map_err(|e| e.to_string())?;
    if let Some(existing) = read(dir, id) {
        if json::to_string(&existing.content).ok().as_deref() == Some(encoded.as_str()) {
            return Ok(existing.stamp);
        }
    }
    let file = SharedFile { stamp: Id::new().to_string(), content: content.clone() };
    let data = json::to_vec(&file).map_err(|e| e.to_string())?;
    write_atomic(&file_path(dir, id), &data)?;
    Ok(file.stamp)
}

/// Copie les fichiers qui manquent à l'arrivée (ceux déjà présents ne sont pas remplacés). Renvoie ceux qui
/// existent au départ mais n'ont pas pu être copiés.
pub fn copy_assets(names: &HashSet<String>, from: &Path, to: &Path) -> Vec<String> {
    let mut failed = Vec::new();
    if names.is_empty() || from == to {
        return failed;
    }
    let _ = fs::create_dir_all(to);
    for name in names {
        // Un nom de fichier, jamais un chemin : rien ne doit sortir du dossier
        if name.contains('/') || name.contains("..") {
            continue;
        }
        let (source, target) = (from.join(name), to.join(name));
        if !target.exists() && source.is_file() && copy_atomic(&source, &target).is_err() {
            failed.push(name.clone());
        }
    }
    failed
}
