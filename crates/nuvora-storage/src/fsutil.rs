//! Opérations sur les fichiers : écriture atomique, corbeille, copie de dossiers.

use std::fs;
use std::io::Write;
use std::path::Path;

use crate::Result;

/// Écrit un fichier de façon atomique (équivalent de `Data.write(to:options: .atomic)`) : le contenu va dans
/// un fichier temporaire du même dossier, qui remplace ensuite l'ancien d'un seul coup. Un plantage ne
/// laisse jamais de fichier à moitié écrit.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().ok_or_else(|| format!("chemin sans dossier : {}", path.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("fichier");
    let temp = dir.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("{} non enregistré : {e}", path.display()));
    }
    Ok(())
}

/// Met un fichier ou un dossier à la corbeille (récupérable depuis le Finder).
///
/// Sur macOS : `NSFileManager.trashItem`, comme la version Swift (la méthode « Finder » de la crate `trash`
/// passerait par AppleScript et demanderait l'autorisation d'Automatisation).
/// Copie un fichier sans jamais laisser de copie à moitié écrite : copie sous un nom temporaire, puis
/// renommage (comme `write_atomic`, sans lire le fichier en mémoire : une vidéo peut peser plusieurs Go)
pub fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let dir = to.parent().ok_or_else(|| format!("chemin sans dossier : {}", to.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{} : {e}", dir.display()))?;
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("fichier");
    let temp = dir.join(format!(".{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = fs::copy(from, &temp).and_then(|_| fs::rename(&temp, to));
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("{} : {e}", from.display()));
    }
    Ok(())
}

pub fn move_to_trash(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    #[allow(unused_mut)]
    let mut context = trash::TrashContext::default();
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        context.set_delete_method(DeleteMethod::NsFileManager);
    }
    context.delete(path).map_err(|e| format!("{} : mise à la corbeille impossible : {e}", path.display()))
}

/// Copie un dossier et tout son contenu (`FileManager.copyItem`). La destination ne doit pas exister.
pub fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        return Err(format!("{} existe déjà", to.display()));
    }
    copy_dir_into(from, to)
}

fn copy_dir_into(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| format!("{} : {e}", to.display()))?;
    let entries = fs::read_dir(from).map_err(|e| format!("{} : {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir_into(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| format!("{} : {e}", entry.path().display()))?;
        }
        // Les liens symboliques et fichiers spéciaux sont ignorés : Nuvora n'en crée jamais
    }
    Ok(())
}

/// Le dossier existe et contient au moins un élément visible
pub fn has_visible_entries(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|entries| entries.flatten().any(|e| !e.file_name().to_string_lossy().starts_with('.')))
        .unwrap_or(false)
}
