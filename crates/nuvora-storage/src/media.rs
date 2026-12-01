//! Fichiers importés dans un canvas (étape 6a, porté de `importFiles`, `addImageData`, `addFileItem` et
//! `MediaProbe` en Swift) : copie dans `assets/` sous un nouveau nom, puis lecture de ce qui s'affiche sur la
//! carte (taille d'une image, nombre de pages d'un PDF, taille du fichier).
//!
//! La durée et la taille d'une vidéo sont lues ensuite par la page (`<video>`), qui les renvoie avec
//! `CanvasEdit::SetMedia`. Forme d'onde et transcription des notes vocales (étape 7) : `CanvasEdit::SetWaveform`
//! (échantillons lus par la page) et `SetTranscript` (Speech, dans `src-tauri/src/transcribe.rs`).

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use nuvora_core::geometry::{Rect, Size};
use nuvora_core::helpers::{file_kind, media_display_size};
use nuvora_core::{CanvasEdit, ItemKind, MediaInfo};

use crate::fsutil::{copy_atomic, write_atomic};
use crate::Result;

/// Côté le plus long d'une image posée sur le canvas (`MediaProbe.displaySize`)
pub const IMAGE_LONGEST_SIDE: f64 = 360.0;
/// Décalage entre plusieurs fichiers importés d'un coup (Swift : 28 points)
pub const IMPORT_STEP: f64 = 28.0;

/// Un fichier copié dans `assets/`, prêt à devenir un élément
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedFile {
    /// Nom dans `assets/` (`<UUID>.<ext>`)
    pub asset: String,
    /// Nom du fichier d'origine (absent pour une image collée)
    pub original_name: Option<String>,
    pub kind: ItemKind,
    pub media: MediaInfo,
}

impl ImportedFile {
    /// Taille de la carte (`addFileItem`) : image à ses proportions, vidéo 16/9 (ajustée quand la page a lu
    /// sa taille), note vocale 300 × 150, document 220 × 280
    pub fn card_size(&self) -> Size {
        match self.kind {
            ItemKind::Image => {
                let pixels = self.media.pixel_width.zip(self.media.pixel_height).map(|(width, height)| Size { width, height });
                media_display_size(pixels, IMAGE_LONGEST_SIDE)
            }
            ItemKind::Video => Size { width: 360.0, height: 203.0 },
            ItemKind::Voice => Size { width: 300.0, height: 150.0 },
            _ => Size { width: 220.0, height: 280.0 },
        }
    }

    /// Modification qui pose la carte, centrée sur ce point
    pub fn edit(&self, center_x: f64, center_y: f64) -> CanvasEdit {
        let size = self.card_size();
        CanvasEdit::AddFile {
            frame: Rect::new(center_x - size.width / 2.0, center_y - size.height / 2.0, size.width, size.height),
            kind: self.kind,
            asset: self.asset.clone(),
            original_name: self.original_name.clone(),
            media: Some(self.media.clone()),
        }
    }
}

/// Extension d'un fichier, en minuscules (`bin` s'il n'en a pas, comme en Swift)
fn extension_of(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase)
        .filter(|e| !e.is_empty() && e.len() <= 16 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".into())
}

fn new_asset_name(ext: &str) -> String {
    format!("{}.{ext}", uuid::Uuid::new_v4().to_string().to_uppercase())
}

/// Copie des fichiers dans `assets/` (les dossiers sont ignorés, comme en Swift). Un fichier qui ne se copie
/// pas est simplement passé ; la liste des échecs est renvoyée à part.
pub fn import_files(assets: &Path, sources: &[PathBuf]) -> (Vec<ImportedFile>, Vec<String>) {
    let mut imported = Vec::new();
    let mut failed = Vec::new();
    for source in sources.iter().filter(|p| !p.is_dir()) {
        let original = source.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        let asset = new_asset_name(&extension_of(&original));
        let target = assets.join(&asset);
        match copy_atomic(source, &target) {
            Ok(()) => imported.push(probe(&target, asset, (!original.is_empty()).then_some(original))),
            Err(e) => failed.push(e),
        }
    }
    (imported, failed)
}

/// Fichier collé ou déposé depuis une autre app (une image copiée, un fichier sans chemin) : écrit tel quel.
/// `name` donne l'extension et, s'il est parlant, le nom d'origine (`image.png` d'un collage n'en est pas un).
pub fn import_data(assets: &Path, name: &str, data: &[u8]) -> Result<ImportedFile> {
    let asset = new_asset_name(&extension_of(name));
    let target = assets.join(&asset);
    write_atomic(&target, data)?;
    let generic = name.is_empty() || name.eq_ignore_ascii_case("image.png") || name.eq_ignore_ascii_case("image.tiff");
    Ok(probe(&target, asset, (!generic).then(|| name.to_string())))
}

/// Note vocale enregistrée par la page (`addRecording` en Swift) : de l'AAC dans un fichier `.m4a`, sans nom
/// d'origine (la carte affiche « Note vocale »). La durée vient de l'enregistrement.
pub fn import_recording(assets: &Path, data: &[u8], duration: f64) -> Result<ImportedFile> {
    if data.is_empty() {
        return Err("enregistrement vide".into());
    }
    let asset = new_asset_name("m4a");
    let target = assets.join(&asset);
    write_atomic(&target, data)?;
    let mut file = probe(&target, asset, None);
    file.media.duration = (duration.is_finite() && duration > 0.0).then_some(duration);
    Ok(file)
}

/// Ce qu'on sait d'un fichier copié (`addFileItem` : taille, taille en pixels d'une image, pages d'un PDF)
pub fn probe(path: &Path, asset: String, original_name: Option<String>) -> ImportedFile {
    let kind = file_kind(&extension_of(&asset));
    let mut media = MediaInfo { file_size: fs::metadata(path).ok().map(|m| m.len() as i64), ..MediaInfo::default() };
    match kind {
        ItemKind::Image => {
            if let Some((width, height)) = image_size(path) {
                media.pixel_width = Some(width);
                media.pixel_height = Some(height);
            }
        }
        ItemKind::Document => media.page_count = pdf_page_count(path),
        _ => {}
    }
    ImportedFile { asset, original_name, kind, media }
}

/// Taille en pixels d'une image, orientation EXIF comprise (une photo prise en portrait est plus haute que large)
pub fn image_size(path: &Path) -> Option<(f64, f64)> {
    if extension_of(&path.to_string_lossy()) == "icns" {
        return icns_size(path).map(|side| (side, side));
    }
    let size = imagesize::size(path).ok()?;
    let (w, h) = (size.width as f64, size.height as f64);
    let rotated = exif_orientation(path).is_some_and(|o| o >= 5);
    Some(if rotated { (h, w) } else { (w, h) })
}

/// Côté de la plus grande image d'une icône macOS (`.icns`), d'après les types d'images qu'elle contient
/// (ImageIO la lisait pour la version Swift ; `imagesize` ne connaît pas ce format)
pub fn icns_size(path: &Path) -> Option<f64> {
    let data = fs::read(path).ok()?;
    if data.get(..4)? != b"icns" {
        return None;
    }
    let side = |kind: &[u8]| -> u32 {
        match kind {
            b"ic10" => 1024,
            b"ic09" | b"ic14" => 512,
            b"ic08" | b"ic13" => 256,
            b"ic07" | b"it32" | b"t8mk" => 128,
            b"ic12" | b"icp6" => 64,
            b"ic11" | b"il32" | b"l8mk" | b"icp5" => 32,
            b"is32" | b"s8mk" | b"icp4" => 16,
            _ => 0,
        }
    };
    let mut best = 0;
    let mut at = 8;
    while at + 8 <= data.len() {
        let kind = &data[at..at + 4];
        let length = u32::from_be_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]) as usize;
        best = best.max(side(kind));
        if length < 8 {
            break;
        }
        at += length;
    }
    (best > 0).then_some(best as f64)
}

fn exif_orientation(path: &Path) -> Option<u32> {
    let file = File::open(path).ok()?;
    let exif = exif::Reader::new().read_from_container(&mut BufReader::new(file)).ok()?;
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?.value.get_uint(0)
}

/// Nombre de pages d'un PDF (sans lire le document entier ; `None` pour un PDF protégé ou abîmé)
pub fn pdf_page_count(path: &Path) -> Option<i64> {
    if extension_of(&path.to_string_lossy()) != "pdf" {
        return None;
    }
    let metadata = lopdf::Document::load_metadata(path).ok()?;
    (metadata.page_count > 0).then_some(metadata.page_count as i64)
}

/// Positions de plusieurs fichiers posés d'un coup : chacun décalé de 28 points
pub fn import_positions(center_x: f64, center_y: f64, count: usize) -> Vec<(f64, f64)> {
    (0..count).map(|i| (center_x + i as f64 * IMPORT_STEP, center_y + i as f64 * IMPORT_STEP)).collect()
}

/// `%C3%A9` → « é » : le nom d'un fichier collé arrive dans un en-tête de la requête, qui n'accepte que
/// l'ASCII (la page l'encode avec `encodeURIComponent`)
pub fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
