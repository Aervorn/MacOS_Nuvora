//! Outils (porté de `Helpers.swift`) : adresses web, type d'un fichier, forme d'onde, durées.
//!
//! `Format.fileSize` (taille d'un fichier en « 1,2 Mo ») n'est pas porté : il dépend de la langue et sera
//! fait dans l'interface avec `Intl.NumberFormat`.

use url::Url;

use crate::model::{ItemColor, ItemKind};

/// Adresse web reconnue
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WebAddress {
    /// Adresse complète, telle qu'elle sera enregistrée (`https://` ajouté si besoin)
    pub href: String,
    /// Nom d'hôte (`www.exemple.fr`)
    pub host: String,
}

impl WebAddress {
    /// `https://exemple.fr`, `exemple.fr/page` ou `www.exemple.fr` → adresse http(s).
    /// `None` si ce n'est pas une adresse.
    pub fn parse(raw: &str) -> Option<WebAddress> {
        let text = raw.trim();
        if text.is_empty() || text.chars().any(char::is_whitespace) {
            return None;
        }
        if has_scheme(text) {
            let url = Url::parse(text).ok()?;
            let scheme = url.scheme().to_lowercase();
            let host = url.host_str().filter(|h| !h.is_empty())?;
            if scheme != "http" && scheme != "https" {
                return None;
            }
            return Some(WebAddress { href: text.to_string(), host: host.to_string() });
        }
        // Sans schéma : il faut au moins un nom de domaine avec un point
        let host_part = text.split('/').next().unwrap_or(text);
        let (name, port) = match host_part.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (host_part, None),
        };
        let valid_name = !name.is_empty()
            && name.contains('.')
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
        let valid_port = port.is_none_or(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        if !valid_name || !valid_port || host_part.ends_with('.') {
            return None;
        }
        let href = format!("https://{text}");
        let url = Url::parse(&href).ok()?;
        let host = url.host_str()?.to_string();
        Some(WebAddress { href, host })
    }

    /// Nom d'hôte sans « www. », pour l'affichage
    pub fn display_host(&self) -> String {
        self.host.strip_prefix("www.").unwrap_or(&self.host).to_string()
    }
}

/// Comme `URL(string:)` de Swift : il y a un schéma si le texte commence par une lettre suivie de lettres,
/// chiffres, `+`, `-` ou `.`, puis `:`.
fn has_scheme(text: &str) -> bool {
    let Some((scheme, _)) = text.split_once(':') else { return false };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Type d'élément à créer pour un fichier importé, d'après son extension.
///
/// Swift s'appuie sur les `UTType` de macOS ; on garde ici des listes explicites, à compléter au besoin.
pub fn file_kind(extension: &str) -> ItemKind {
    const IMAGES: &[&str] = &[
        "jpg", "jpeg", "jpe", "png", "gif", "heic", "heif", "webp", "tif", "tiff", "bmp", "svg", "ico", "icns",
        "psd", "avif", "jxl", "jp2", "dng", "cr2", "cr3", "nef", "arw", "orf", "raf", "rw2", "tga", "exr",
    ];
    const VIDEOS: &[&str] =
        &["mov", "mp4", "m4v", "avi", "mkv", "webm", "mpg", "mpeg", "3gp", "3g2", "wmv", "flv", "mts", "m2ts", "ts"];
    const AUDIO: &[&str] = &[
        "m4a", "mp3", "wav", "aac", "aif", "aiff", "aifc", "flac", "ogg", "oga", "opus", "caf", "wma", "amr", "m4b",
        "mid", "midi",
    ];
    let ext = extension.to_lowercase();
    if IMAGES.contains(&ext.as_str()) {
        ItemKind::Image
    } else if VIDEOS.contains(&ext.as_str()) {
        ItemKind::Video
    } else if AUDIO.contains(&ext.as_str()) {
        ItemKind::Voice
    } else {
        ItemKind::Document
    }
}

/// Forme d'onde : réduit une suite d'échantillons audio à `count` barres entre 0 et 1.
pub fn waveform_bars(samples: &[f32], count: usize) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0.0; count];
    }
    let bucket = (samples.len() / count).max(1);
    let mut bars = Vec::with_capacity(count);
    for i in 0..count {
        let start = i * samples.len() / count;
        if start >= samples.len() {
            bars.push(0.0);
            continue;
        }
        let end = samples.len().min((start + 1).max(start + bucket));
        let sum: f32 = samples[start..end].iter().map(|s| s * s).sum();
        bars.push((sum / (end - start) as f32).sqrt());
    }
    let peak = bars.iter().copied().fold(0.0_f32, f32::max);
    if peak <= 0.0 {
        return bars;
    }
    // Normalisé, avec un plancher pour que les silences restent visibles
    bars.into_iter().map(|b| (b / peak).clamp(0.06, 1.0)).collect()
}

/// 75 → « 1:15 », 3725 → « 1:02:05 »
pub fn format_duration(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".into();
    }
    let total = seconds.round() as i64;
    let (h, m, s) = (total / 3600, (total % 3600) / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Taille d'affichage d'un média sur le canvas (`MediaProbe.displaySize`) : le côté le plus long ramené à
/// `longest` (jamais agrandi), au moins 80 × 60 ; sans taille connue, 16/9 sur `longest`.
pub fn media_display_size(pixels: Option<crate::geometry::Size>, longest: f64) -> crate::geometry::Size {
    use crate::geometry::Size;
    match pixels {
        Some(p) if p.width > 0.0 && p.height > 0.0 => {
            let scale = (longest / p.width.max(p.height)).min(1.0);
            Size { width: (p.width * scale).max(80.0).round(), height: (p.height * scale).max(60.0).round() }
        }
        _ => Size { width: longest, height: longest * 0.5625 },
    }
}

/// Longueur maximale d'une étiquette
pub const TAG_MAX_LENGTH: usize = 40;

/// Étiquette telle qu'elle est gardée : sans `#` au début, espaces ramenés à un seul, 40 caractères au plus.
/// `None` si rien ne reste.
pub fn normalize_tag(raw: &str) -> Option<String> {
    let text = raw.trim().trim_start_matches('#');
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let tag: String = joined.chars().take(TAG_MAX_LENGTH).collect::<String>().trim_end().to_string();
    (!tag.is_empty()).then_some(tag)
}

/// Deux étiquettes sont les mêmes sans tenir compte des majuscules (« Essai » et « essai »)
pub fn same_tag(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Couleur donnée d'office à une nouvelle étiquette, toujours la même pour un même nom (sans tenir compte des
/// majuscules) : l'une des huit teintes, d'après un hachage FNV-1a du nom.
pub fn tag_color(name: &str) -> ItemColor {
    const COLORS: [ItemColor; 8] = [
        ItemColor::Yellow,
        ItemColor::Orange,
        ItemColor::Red,
        ItemColor::Pink,
        ItemColor::Purple,
        ItemColor::Blue,
        ItemColor::Teal,
        ItemColor::Green,
    ];
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.to_lowercase().bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    COLORS[(hash % COLORS.len() as u32) as usize]
}
