//! Aperçu des liens web (étape 6b, porté de `LinkPreviewFetcher` en Swift) : titre, image et icône de la page,
//! lus une fois sur le site puis gardés avec le canvas (images dans `assets/`).
//!
//! La version Swift passait par LinkPresentation. Ici, la page est téléchargée par `/usr/bin/curl` (décision du
//! 30/11/2026 : pas de client HTTP embarqué), puis Rust lit les balises de son en-tête : `og:title`,
//! `twitter:title` ou `<title>` ; `og:image` ou `twitter:image` ; l'icône `apple-touch-icon`, une autre icône
//! déclarée, sinon `/favicon.ico`. Une adresse qui mène directement à une image donne cette image.
//!
//! Les pages qui ne montrent leur titre qu'après avoir exécuté leur JavaScript n'ont pas d'aperçu complet
//! (LinkPresentation les chargeait dans un WebKit invisible).

use std::path::{Path, PathBuf};
use std::process::Command;

use nuvora_core::{LinkPreview, Timestamp};
use url::Url;

use crate::fsutil::write_atomic;

/// Délai pour une page ou une image (Swift : `provider.timeout = 15`)
const TIMEOUT_SECONDS: &str = "15";
/// Taille au-delà de laquelle une page n'est pas lue (son en-tête suffit)
const PAGE_LIMIT: usize = 4 * 1024 * 1024;
/// Taille au-delà de laquelle une image n'est pas téléchargée
const IMAGE_LIMIT: &str = "15000000";
/// Côté le plus long d'une image gardée (Swift : 900)
pub const IMAGE_LONGEST_SIDE: u32 = 900;
/// Les sites renvoient souvent une page vide ou une erreur à un client qui ne ressemble pas à un navigateur
const USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";

/// Ce que l'en-tête d'une page annonce (adresses déjà complètes)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageMetadata {
    pub title: Option<String>,
    pub image: Option<String>,
    pub icon: Option<String>,
}

/// Réponse de `curl`
struct Fetched {
    body: Vec<u8>,
    /// Adresse finale, après les redirections
    url: String,
    content_type: String,
}

/// Message de diagnostic dans le terminal (`npm run tauri dev`) quand une partie de l'aperçu manque
fn trace(what: &str, url: &str) {
    eprintln!("[aperçu] {what} : {url}");
}

/// Télécharge une adresse (redirections suivies, http et https seulement)
fn curl(url: &str, limit: &str, accept: &str) -> Option<Fetched> {
    let started = std::time::Instant::now();
    let fetched = run_curl(url, limit, accept);
    if let Err(reason) = &fetched {
        trace(&format!("échec après {:.1} s ({reason})", started.elapsed().as_secs_f64()), url);
    }
    fetched.ok()
}

fn run_curl(url: &str, limit: &str, accept: &str) -> Result<Fetched, String> {
    let output = Command::new("/usr/bin/curl")
        .args(["--silent", "--location", "--max-redirs", "8", "--compressed"])
        .args(["--max-time", TIMEOUT_SECONDS, "--connect-timeout", "8", "--max-filesize", limit])
        .args(["--proto", "=http,https", "--proto-redir", "=http,https"])
        .args(["--user-agent", USER_AGENT, "--header", &format!("Accept: {accept}")])
        .args(["--header", "Accept-Language: fr,en;q=0.8"])
        // Statut, adresse finale et type sur la sortie d'erreur ; la page seule sur la sortie standard
        .args(["--write-out", "%{stderr}%{http_code}\n%{url_effective}\n%{content_type}"])
        .arg("--")
        .arg(url)
        .output()
        .map_err(|e| format!("curl introuvable : {e}"))?;
    let info = String::from_utf8_lossy(&output.stderr);
    let mut lines = info.lines();
    let status: u16 = lines.next().and_then(|l| l.trim().parse().ok()).unwrap_or(0);
    let final_url = lines.next().unwrap_or(url).trim().to_string();
    let content_type = lines.next().unwrap_or("").trim().to_lowercase();
    if !output.status.success() || !(200..300).contains(&status) {
        let code = output.status.code().map_or("signal".to_string(), |c| c.to_string());
        return Err(format!("code curl {code}, HTTP {status}"));
    }
    Ok(Fetched { body: output.stdout, url: final_url, content_type })
}

/// Récupère l'aperçu d'une adresse ; les images sont écrites dans `assets`. Un site injoignable donne un aperçu
/// marqué `failed`, sans titre (la carte montre alors l'adresse ; « Actualiser l'aperçu » réessaie).
pub fn fetch_preview(url: &str, assets: &Path) -> LinkPreview {
    let mut preview = LinkPreview { fetched_at: Some(Timestamp::now()), ..LinkPreview::default() };
    let Some(page) = curl(url, &PAGE_LIMIT.to_string(), "text/html,application/xhtml+xml,*/*;q=0.8") else {
        preview.failed = true;
        return preview;
    };
    let Ok(base) = Url::parse(&page.url).or_else(|_| Url::parse(url)) else {
        preview.failed = true;
        return preview;
    };

    // Adresse d'une image : l'image elle-même
    if page.content_type.starts_with("image/") || image_extension(&page.body).is_some() {
        preview.image_asset = save_image(&page.body, assets);
        preview.icon_asset = fetch_image(&default_icon(&base), assets);
        return preview;
    }

    let body = &page.body[..page.body.len().min(PAGE_LIMIT)];
    let metadata = parse_page(&decode(body, &page.content_type), &base);
    preview.title = metadata.title;
    if metadata.image.is_none() {
        trace("la page n'annonce pas d'image", &page.url);
    }
    preview.image_asset = metadata.image.as_deref().and_then(|u| fetch_image(u, assets));
    preview.icon_asset = metadata
        .icon
        .as_deref()
        .and_then(|u| fetch_image(u, assets))
        .or_else(|| fetch_image(&default_icon(&base), assets));
    preview
}

fn default_icon(base: &Url) -> String {
    base.join("/favicon.ico").map(String::from).unwrap_or_default()
}

/// Télécharge une image et l'écrit dans `assets` (`None` : pas une image, ou injoignable)
fn fetch_image(url: &str, assets: &Path) -> Option<String> {
    if url.is_empty() {
        return None;
    }
    let image = curl(url, IMAGE_LIMIT, "image/*,*/*;q=0.5")?;
    save_image(&image.body, assets)
}

/// Écrit une image dans `assets` sous un nouveau nom, ramenée à 900 points de côté au plus
fn save_image(data: &[u8], assets: &Path) -> Option<String> {
    let Some(ext) = image_extension(data) else {
        eprintln!("[aperçu] pas une image ({} octets)", data.len());
        return None;
    };
    let (data, ext) = downsized(data, ext).unwrap_or((data.to_vec(), ext));
    let name = format!("{}.{ext}", uuid::Uuid::new_v4().to_string().to_uppercase());
    if let Err(e) = write_atomic(&assets.join(&name), &data) {
        eprintln!("[aperçu] image non enregistrée : {e}");
        return None;
    }
    Some(name)
}

/// Type d'une image d'après ses premiers octets (le type annoncé par le site n'est pas toujours juste)
pub fn image_extension(data: &[u8]) -> Option<&'static str> {
    use imagesize::ImageType;
    if let Ok(kind) = imagesize::image_type(data) {
        return match kind {
            ImageType::Png => Some("png"),
            ImageType::Jpeg => Some("jpg"),
            ImageType::Gif => Some("gif"),
            ImageType::Webp => Some("webp"),
            ImageType::Bmp => Some("bmp"),
            ImageType::Ico => Some("ico"),
            ImageType::Tiff => Some("tiff"),
            ImageType::Heif(_) => Some("heic"),
            _ => None,
        };
    }
    // SVG : du texte qui commence par la balise `<svg` (après un éventuel en-tête XML ou commentaire)
    let head = String::from_utf8_lossy(&data[..data.len().min(1024)]).to_lowercase();
    let start = head.trim_start_matches('\u{feff}').trim_start();
    (start.starts_with("<svg") || (start.starts_with('<') && head.contains("<svg"))).then_some("svg")
}

/// Image trop grande : réduite par `sips` (macOS), en JPEG, ou en PNG si elle l'était (transparence gardée).
/// `None` : rien à faire, ou `sips` indisponible (l'image est gardée telle quelle).
fn downsized(data: &[u8], ext: &'static str) -> Option<(Vec<u8>, &'static str)> {
    if matches!(ext, "svg" | "ico") {
        return None;
    }
    let size = imagesize::blob_size(data).ok()?;
    if size.width.max(size.height) <= IMAGE_LONGEST_SIDE as usize {
        return None;
    }
    let sips = Path::new("/usr/bin/sips");
    if !sips.exists() {
        return None;
    }
    let (format, out_ext) = if ext == "png" { ("png", "png") } else { ("jpeg", "jpg") };
    let dir = std::env::temp_dir();
    let id = uuid::Uuid::new_v4();
    let input: PathBuf = dir.join(format!("nuvora-preview-{id}.{ext}"));
    let output: PathBuf = dir.join(format!("nuvora-preview-{id}-out.{out_ext}"));
    std::fs::write(&input, data).ok()?;
    let ok = Command::new(sips)
        .args(["-s", "format", format, "-s", "formatOptions", "85", "-Z", &IMAGE_LONGEST_SIDE.to_string()])
        .arg(&input)
        .arg("--out")
        .arg(&output)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        eprintln!("[aperçu] sips n'a pas réduit l'image (gardée telle quelle)");
    }
    let result = if ok { std::fs::read(&output).ok() } else { None };
    let _ = std::fs::remove_file(&input);
    let _ = std::fs::remove_file(&output);
    result.filter(|d| !d.is_empty()).map(|d| (d, out_ext))
}

// ── Lecture de la page ───────────────────────────────────────────────────────

/// Texte de la page, dans l'encodage annoncé (UTF-8 par défaut ; Latin-1 et Windows-1252 reconnus)
pub fn decode(body: &[u8], content_type: &str) -> String {
    let declared = charset_of(content_type).or_else(|| {
        let head = String::from_utf8_lossy(&body[..body.len().min(4096)]).to_lowercase();
        meta_charset(&head)
    });
    match declared.as_deref() {
        Some("iso-8859-1" | "latin1" | "latin-1" | "windows-1252" | "cp1252" | "iso-8859-15") => {
            body.iter().map(|&b| windows_1252(b)).collect()
        }
        _ => String::from_utf8_lossy(body).into_owned(),
    }
}

fn charset_of(content_type: &str) -> Option<String> {
    let at = content_type.find("charset=")? + "charset=".len();
    let value = content_type[at..].split(';').next()?.trim().trim_matches(['"', '\'']).to_lowercase();
    (!value.is_empty()).then_some(value)
}

/// `<meta charset="…">` ou `<meta http-equiv="Content-Type" content="…; charset=…">`
fn meta_charset(head: &str) -> Option<String> {
    let at = head.find("charset=")? + "charset=".len();
    let value: String = head[at..]
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    (!value.is_empty()).then_some(value)
}

/// Un octet en Windows-1252 (qui contient Latin-1, plus les guillemets et tirets typographiques)
fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

/// Lit le titre, l'image et l'icône annoncés dans une page (adresses rendues complètes par rapport à `base`,
/// ou à `<base href>` si la page en donne un)
pub fn parse_page(html: &str, base: &Url) -> PageMetadata {
    let mut base = base.clone();
    let mut meta: Vec<(String, String)> = Vec::new();
    // (rel, href, côté annoncé)
    let mut icons: Vec<(String, String, u32)> = Vec::new();
    let mut title_tag: Option<String> = None;

    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(offset) = lower[at..].find('<') {
        let start = at + offset;
        let rest = &lower[start + 1..];
        if rest.starts_with("!--") {
            // Commentaire : jusqu'à `-->`
            at = lower[start..].find("-->").map_or(html.len(), |e| start + e + 3);
            continue;
        }
        let name: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '!').collect();
        if name.is_empty() {
            at = start + 1;
            continue;
        }
        let Some(tag_end) = find_tag_end(html, start) else { break };
        match name.as_str() {
            "body" => break,
            "meta" => {
                let attrs = attributes(&html[start + 1 + name.len()..tag_end]);
                let key = attr(&attrs, "property").or_else(|| attr(&attrs, "name")).or_else(|| attr(&attrs, "itemprop"));
                if let (Some(key), Some(content)) = (key, attr(&attrs, "content")) {
                    meta.push((key.to_lowercase(), content.to_string()));
                }
            }
            "link" => {
                let attrs = attributes(&html[start + 1 + name.len()..tag_end]);
                if let (Some(rel), Some(href)) = (attr(&attrs, "rel"), attr(&attrs, "href")) {
                    let side = attr(&attrs, "sizes").map(largest_size).unwrap_or(0);
                    icons.push((rel.to_lowercase(), href.to_string(), side));
                }
            }
            "base" => {
                let attrs = attributes(&html[start + 1 + name.len()..tag_end]);
                if let Some(href) = attr(&attrs, "href").and_then(|h| base.join(h).ok()) {
                    base = href;
                }
            }
            "title" if title_tag.is_none() => {
                let text_start = tag_end + 1;
                let text_end = lower[text_start..].find("</title").map_or(lower.len(), |e| text_start + e);
                title_tag = Some(html[text_start..text_end].to_string());
                at = text_end;
                continue;
            }
            "script" | "style" | "noscript" | "template" => {
                // Leur contenu n'est pas du HTML : on saute jusqu'à la balise fermante
                let close = format!("</{name}");
                at = lower[tag_end..].find(&close).map_or(html.len(), |e| tag_end + e);
                continue;
            }
            _ => {}
        }
        at = tag_end + 1;
    }

    let first = |keys: &[&str]| {
        keys.iter().find_map(|key| meta.iter().find(|(k, v)| k == key && !v.trim().is_empty()).map(|(_, v)| v.clone()))
    };
    let resolve = |href: &str| base.join(decode_entities(href.trim()).as_str()).ok().filter(|u| matches!(u.scheme(), "http" | "https" | "data")).map(String::from);

    let title = first(&["og:title", "twitter:title"])
        .or(title_tag)
        .map(|t| clean_text(&decode_entities(&t)))
        .filter(|t| !t.is_empty());
    let image = first(&["og:image:secure_url", "og:image", "og:image:url", "twitter:image", "twitter:image:src", "image"])
        .and_then(|u| resolve(&u))
        .filter(|u| !u.starts_with("data:"));

    // Icône : `apple-touch-icon` (nette), sinon l'icône déclarée la plus grande
    let is_icon = |rel: &str| rel.split_whitespace().any(|r| r == "icon");
    let touch = icons.iter().filter(|(rel, ..)| rel.contains("apple-touch-icon")).max_by_key(|(.., side)| *side);
    let declared = icons.iter().filter(|(rel, ..)| is_icon(rel)).max_by_key(|(.., side)| *side);
    let icon = touch.or(declared).and_then(|(_, href, _)| resolve(href)).filter(|u| !u.starts_with("data:"));

    PageMetadata { title, image, icon }
}

/// Fin d'une balise (`>` hors des guillemets), à partir de son `<`
fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (i, &b) in html.as_bytes()[start..].iter().enumerate() {
        match (quote, b) {
            (Some(q), _) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return Some(start + i),
            _ => {}
        }
    }
    None
}

/// Attributs d'une balise : `nom="valeur"`, `nom='valeur'`, `nom=valeur` ou `nom` seul
fn attributes(text: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && !matches!(chars[i], '=' | '/' | '>') {
            i += 1;
        }
        if start == i {
            i += 1;
            continue;
        }
        let name: String = chars[start..i].iter().collect::<String>().to_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < chars.len() && chars[i] == '=' {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let q = chars[i];
                i += 1;
                let s = i;
                while i < chars.len() && chars[i] != q {
                    i += 1;
                }
                value = chars[s..i].iter().collect();
                i += 1;
            } else {
                let s = i;
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' {
                    i += 1;
                }
                value = chars[s..i].iter().collect();
            }
        }
        result.push((name, value));
    }
    result
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

/// `sizes="16x16 180x180"` → 180 ; `any` (une icône vectorielle) compte comme très grande
fn largest_size(sizes: &str) -> u32 {
    sizes
        .split_whitespace()
        .map(|s| {
            if s.eq_ignore_ascii_case("any") {
                return 10_000;
            }
            s.to_lowercase().split('x').next().and_then(|w| w.parse().ok()).unwrap_or(0)
        })
        .max()
        .unwrap_or(0)
}

/// Espaces et retours à la ligne ramenés à un seul espace ; 300 caractères au plus
fn clean_text(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() > 300 {
        let cut: String = joined.chars().take(299).collect();
        format!("{}…", cut.trim_end())
    } else {
        joined
    }
}

/// `&amp;`, `&#39;`, `&#x27;`, `&eacute;`… → caractères
pub fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest[1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).map(|e| e + 1);
        let (entity, has_semicolon) = match end {
            Some(e) if rest[e..].starts_with(';') => (&rest[1..e], true),
            Some(e) => (&rest[1..e], false),
            None => (&rest[1..], false),
        };
        let decoded = if let Some(num) = entity.strip_prefix('#') {
            let code = match num.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => num.parse().ok(),
            };
            code.and_then(|c| if (0x80..0xa0).contains(&c) { Some(windows_1252(c as u8)) } else { char::from_u32(c) })
        } else {
            named_entity(entity)
        };
        match decoded {
            Some(c) if has_semicolon || entity.starts_with('#') || matches!(entity, "amp" | "lt" | "gt" | "quot") => {
                out.push(c);
                rest = &rest[1 + entity.len() + usize::from(has_semicolon)..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn named_entity(name: &str) -> Option<char> {
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "laquo" => '«',
        "raquo" => '»',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "middot" => '·',
        "bull" => '•',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "euro" => '€',
        "eacute" => 'é',
        "egrave" => 'è',
        "ecirc" => 'ê',
        "euml" => 'ë',
        "agrave" => 'à',
        "acirc" => 'â',
        "auml" => 'ä',
        "ccedil" => 'ç',
        "icirc" => 'î',
        "iuml" => 'ï',
        "ocirc" => 'ô',
        "ouml" => 'ö',
        "ugrave" => 'ù',
        "ucirc" => 'û',
        "uuml" => 'ü',
        "Eacute" => 'É',
        "Egrave" => 'È',
        "Agrave" => 'À',
        "Ccedil" => 'Ç',
        "oelig" => 'œ',
        "OElig" => 'Œ',
        _ => return None,
    })
}
