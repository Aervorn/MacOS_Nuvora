//! Export et import d'un canvas en dossier Markdown (décembre 2026, repris de Zettly).
//!
//! ```text
//! <Nom du canvas>/
//! ├── <Nom du canvas>.md     vue d'ensemble : conteneurs en titres, liens [[…]] vers les cartes, liens entre cartes
//! ├── cartes/<titre>.md      une carte par fichier, avec un en-tête YAML (identifiant, type, étiquettes, couleur…)
//! ├── fichiers/              fichiers joints (images, documents, notes vocales, aperçus de liens)
//! └── nuvora.json            le canvas complet (positions, tailles, conteneurs, liens) pour le réimporter
//! ```
//!
//! Le dossier se lit tel quel dans Obsidian. À l'import, `nuvora.json` redonne la disposition, et le texte des
//! notes et textes libres, comme les étiquettes, sont repris des fichiers `.md` (modifiés ailleurs entre-temps) ;
//! un `.md` sans identifiant Nuvora devient une nouvelle note. Un dossier sans `nuvora.json` (des notes Markdown
//! quelconques) donne une note par fichier, rangées en grille.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use nuvora_core::{json, CanvasDocument, CanvasEntry, CanvasFile, CanvasItem, Id, ItemColor, ItemKind, NoteMarkdown, Rect};
use serde_json::Value;

use crate::fsutil::write_atomic;
use crate::library::Library;
use crate::Result;

pub const CARDS_DIR: &str = "cartes";
pub const FILES_DIR: &str = "fichiers";
pub const LAYOUT_FILE: &str = "nuvora.json";

/// Nom de fichier lisible : sans les caractères refusés par macOS, Obsidian ou les liens `[[…]]`
pub fn file_stem(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| if "/\\:*?\"<>|#^[]\n\r\t".contains(c) { ' ' } else { c })
        .collect();
    let words = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = words.trim_matches('.').trim();
    let short: String = trimmed.chars().take(60).collect();
    if short.trim().is_empty() { "Sans titre".to_string() } else { short.trim().to_string() }
}

/// Nom pas encore pris (sans tenir compte des majuscules, comme le Finder) : « Titre », « Titre 2 »…
fn unique(stem: String, taken: &mut HashSet<String>) -> String {
    let mut candidate = stem.clone();
    let mut n = 2;
    while taken.contains(&candidate.to_lowercase()) {
        candidate = format!("{stem} {n}");
        n += 1;
    }
    taken.insert(candidate.to_lowercase());
    candidate
}

fn kind_name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Note => "note",
        ItemKind::Voice => "voice",
        ItemKind::Image => "image",
        ItemKind::Video => "video",
        ItemKind::Document => "document",
        ItemKind::Link => "link",
        ItemKind::Container => "container",
        ItemKind::Text => "text",
        ItemKind::Emoji => "emoji",
        ItemKind::Highlight => "highlight",
    }
}

/// Valeur YAML sûre : une chaîne JSON est aussi une chaîne YAML valide
fn yaml_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
}

/// Titre d'une carte pour son fichier et les liens
fn card_title(item: &CanvasItem) -> String {
    item.display_title().unwrap_or_else(|| match item.kind {
        ItemKind::Note => "Note".into(),
        ItemKind::Text => "Texte".into(),
        ItemKind::Voice => "Note vocale".into(),
        ItemKind::Image => "Image".into(),
        ItemKind::Video => "Vidéo".into(),
        ItemKind::Document => "Document".into(),
        ItemKind::Link => "Lien".into(),
        ItemKind::Emoji => "Émoji".into(),
        ItemKind::Container => "Conteneur".into(),
        ItemKind::Highlight => "Surligneur".into(),
    })
}

/// Contenu d'un fichier de carte : en-tête YAML, puis le corps selon le type
pub fn card_markdown(item: &CanvasItem) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("nuvora-id: {}\n", item.id));
    out.push_str(&format!("type: {}\n", kind_name(item.kind)));
    if !item.tags.is_empty() {
        let tags: Vec<String> = item.tags.iter().map(|t| yaml_string(t)).collect();
        out.push_str(&format!("tags: [{}]\n", tags.join(", ")));
    }
    if item.color != ItemColor::Plain {
        if let Ok(Value::String(color)) = serde_json::to_value(item.color) {
            out.push_str(&format!("color: {color}\n"));
        }
    }
    out.push_str(&format!("created: {}\n", item.created_at.iso8601()));
    if let Some(url) = &item.url {
        out.push_str(&format!("url: {}\n", yaml_string(url)));
    }
    out.push_str("---\n\n");
    let file_link = |asset: &str| format!("{FILES_DIR}/{}", asset.replace(' ', "%20"));
    match item.kind {
        ItemKind::Note | ItemKind::Text | ItemKind::Emoji => out.push_str(&item.text),
        ItemKind::Link => {
            let title = card_title(item);
            out.push_str(&format!("[{}]({})", title.replace(['[', ']'], ""), item.url.as_deref().unwrap_or("")));
            if let Some(image) = item.preview.as_ref().and_then(|p| p.image_asset.as_ref()) {
                out.push_str(&format!("\n\n![]({})", file_link(image)));
            }
        }
        ItemKind::Image => {
            if let Some(asset) = &item.asset {
                out.push_str(&format!("![{}]({})", card_title(item), file_link(asset)));
            }
        }
        ItemKind::Video | ItemKind::Document | ItemKind::Voice => {
            if let Some(asset) = &item.asset {
                out.push_str(&format!("[{}]({})", card_title(item), file_link(asset)));
            }
            if let Some(transcript) = &item.transcript {
                out.push_str(&format!("\n\n## Transcription\n\n{transcript}"));
            }
        }
        ItemKind::Container | ItemKind::Highlight => {}
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Liste YAML lue ligne par ligne, gardée comme une liste sur une ligne
fn close_list(fields: &mut HashMap<String, String>, list: Option<(String, Vec<String>)>) {
    if let Some((key, values)) = list.filter(|(_, v)| !v.is_empty()) {
        fields.insert(key, serde_json::to_string(&values).unwrap_or_default());
    }
}

/// En-tête YAML (clés simples) et corps d'un fichier Markdown
pub fn split_front_matter(text: &str) -> (HashMap<String, String>, String) {
    let mut fields = HashMap::new();
    let normalized = text.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else { return (fields, normalized) };
    let Some(end) = rest.find("\n---") else { return (fields, normalized) };
    // Liste sur plusieurs lignes (`tags:` puis `  - maison`), telle qu'Obsidian la réécrit : ramenée sur une ligne
    let mut list: Option<(String, Vec<String>)> = None;
    for line in rest[..end].lines() {
        if let (Some(value), Some((_, values))) = (line.trim_start().strip_prefix("- "), list.as_mut()) {
            values.push(value.trim().trim_matches('"').trim_matches('\'').to_string());
            continue;
        }
        close_list(&mut fields, list.take());
        if let Some((key, value)) = line.split_once(':') {
            let (key, value) = (key.trim().to_string(), value.trim().to_string());
            if value.is_empty() {
                list = Some((key.clone(), Vec::new()));
            }
            fields.insert(key, value);
        }
    }
    close_list(&mut fields, list);
    let body = rest[end + 4..].trim_start_matches(['-']).trim_start_matches('\n');
    // La ligne vide qui suit l'en-tête n'appartient pas au texte
    let body = body.strip_prefix('\n').unwrap_or(body);
    (fields, body.to_string())
}

/// Liste YAML sur une ligne (`[a, "b c"]`) ou valeur seule
fn yaml_list(value: &str) -> Vec<String> {
    if let Ok(Value::Array(values)) = serde_json::from_str::<Value>(value) {
        return values.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    }
    let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Texte de la carte tel qu'il sera réimporté : celui du corps, sans le saut de ligne final ajouté à l'export
fn body_text(body: &str) -> String {
    body.strip_suffix('\n').unwrap_or(body).to_string()
}

impl Library {
    /// Exporte un canvas dans un nouveau dossier, placé dans `destination`. Renvoie le dossier créé.
    /// Le canvas ouvert doit avoir été enregistré avant.
    pub fn export_markdown(&self, id: Id, destination: &Path) -> Result<PathBuf> {
        let entry = self.index().canvas(id).cloned().ok_or("canvas introuvable")?;
        let data = fs::read(self.canvas_file(id)).map_err(|e| format!("lecture du canvas impossible : {e}"))?;
        let file: CanvasFile = json::from_slice(&data).map_err(|e| format!("canvas illisible : {e}"))?;
        let doc = &file.document;

        // Dossier d'export : le nom du canvas, sans écraser un dossier existant
        let base = file_stem(&entry.name);
        let mut folder = destination.join(&base);
        let mut n = 2;
        while folder.exists() {
            folder = destination.join(format!("{base} {n}"));
            n += 1;
        }
        let cards_dir = folder.join(CARDS_DIR);
        fs::create_dir_all(&cards_dir).map_err(|e| e.to_string())?;

        // Fichiers joints
        let assets: HashSet<String> = doc.items.iter().flat_map(|i| i.referenced_assets()).collect();
        if !assets.is_empty() {
            let files = folder.join(FILES_DIR);
            fs::create_dir_all(&files).map_err(|e| e.to_string())?;
            for asset in &assets {
                let source = self.assets_dir(id).join(asset);
                if source.is_file() {
                    fs::copy(&source, files.join(asset)).map_err(|e| format!("copie de {asset} impossible : {e}"))?;
                }
            }
        }

        // Une carte par fichier
        let mut taken: HashSet<String> = HashSet::new();
        let mut names: HashMap<Id, String> = HashMap::new();
        let mut ordered: Vec<&CanvasItem> = doc.items.iter().filter(|i| !i.is_container() && !i.is_highlight()).collect();
        ordered.sort_by(|a, b| (a.frame.y, a.frame.x).partial_cmp(&(b.frame.y, b.frame.x)).unwrap_or(std::cmp::Ordering::Equal));
        for item in &ordered {
            let name = unique(file_stem(&card_title(item)), &mut taken);
            write_atomic(&cards_dir.join(format!("{name}.md")), card_markdown(item).as_bytes())?;
            names.insert(item.id, name);
        }

        // Vue d'ensemble : conteneurs en titres (imbriqués), cartes en liens, puis les liens entre cartes
        let mut overview = format!("# {}\n", entry.name);
        let link = |id: &Id| names.get(id).map(|n| format!("[[{CARDS_DIR}/{n}|{n}]]"));
        fn section(
            doc: &CanvasDocument,
            parent: Option<Id>,
            depth: usize,
            out: &mut String,
            link: &dyn Fn(&Id) -> Option<String>,
        ) {
            let mut children: Vec<&CanvasItem> = doc.items.iter().filter(|i| i.parent_id == parent).collect();
            children.sort_by(|a, b| (a.frame.y, a.frame.x).partial_cmp(&(b.frame.y, b.frame.x)).unwrap_or(std::cmp::Ordering::Equal));
            let cards: Vec<String> = children.iter().filter(|i| !i.is_container() && !i.is_highlight()).filter_map(|i| link(&i.id)).collect();
            if !cards.is_empty() {
                out.push('\n');
                for card in cards {
                    out.push_str(&format!("- {card}\n"));
                }
            }
            for container in children.iter().filter(|i| i.is_container()) {
                let title = if container.text.is_empty() { "Sans titre" } else { &container.text };
                out.push_str(&format!("\n{} {}\n", "#".repeat((depth + 2).min(6)), title));
                section(doc, Some(container.id), depth + 1, out, link);
            }
        }
        section(doc, None, 0, &mut overview, &link);
        let relations: Vec<String> = doc
            .connections
            .iter()
            .filter_map(|c| {
                let (from, to) = (link(&c.from)?, link(&c.to)?);
                let arrow = match (c.direction.arrow_at_start(), c.direction.arrow_at_end()) {
                    (true, true) => "↔",
                    (true, false) => "←",
                    (false, true) => "→",
                    (false, false) => "—",
                };
                let label = if c.label.is_empty() { String::new() } else { format!(" ({})", c.label) };
                Some(format!("- {from} {arrow} {to}{label}\n"))
            })
            .collect();
        if !relations.is_empty() {
            overview.push_str("\n## Liens\n\n");
            overview.extend(relations);
        }
        write_atomic(&folder.join(format!("{base}.md")), overview.as_bytes())?;

        // Disposition complète, pour réimporter
        write_atomic(&folder.join(LAYOUT_FILE), &json::to_vec(&file).map_err(|e| e.to_string())?)?;
        Ok(folder)
    }

    /// Importe un dossier Markdown (exporté par Nuvora ou non) comme nouveau canvas, dans `folder`
    pub fn import_markdown(&mut self, source: &Path, folder: Option<Id>) -> Result<CanvasEntry> {
        if !source.is_dir() {
            return Err("ce n'est pas un dossier".into());
        }
        // Fichiers Markdown : `cartes/` s'il existe, sinon le dossier lui-même (sans la vue d'ensemble d'un export
        // de Nuvora ; dans un autre dossier, une note du même nom que lui est une note comme une autre)
        let name = source.file_name().and_then(|n| n.to_str()).unwrap_or("Import").to_string();
        let cards_dir = if source.join(CARDS_DIR).is_dir() { source.join(CARDS_DIR) } else { source.to_path_buf() };
        let overview = cards_dir == source && source.join(LAYOUT_FILE).exists();
        let mut markdown: Vec<PathBuf> = fs::read_dir(&cards_dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")))
            .filter(|p| !overview || p.file_stem().and_then(|s| s.to_str()) != Some(name.as_str()))
            .collect();
        markdown.sort();

        let layout: Option<CanvasFile> =
            fs::read(source.join(LAYOUT_FILE)).ok().and_then(|d| json::from_slice::<CanvasFile>(&d).ok());
        let mut file = layout.unwrap_or_else(|| CanvasFile::new(CanvasDocument::default(), None));
        // Une copie : plus de synchronisation avec les conteneurs partagés d'origine
        for item in &mut file.document.items {
            item.shared_id = None;
            item.shared_stamp = None;
        }

        // Cartes reprises des fichiers .md (texte, étiquettes), nouvelles notes pour les autres
        let mut fresh: Vec<CanvasItem> = Vec::new();
        for path in &markdown {
            let Ok(text) = fs::read_to_string(path) else { continue };
            let (fields, body) = split_front_matter(&text);
            let tags: Vec<String> = fields
                .get("tags")
                .map(|v| yaml_list(v).iter().filter_map(|t| nuvora_core::helpers::normalize_tag(t)).collect())
                .unwrap_or_default();
            let known = fields.get("nuvora-id").and_then(|v| v.trim_matches('"').parse::<Id>().ok());
            if let Some(item) = known.and_then(|id| file.document.item_mut(id)) {
                if matches!(item.kind, ItemKind::Note | ItemKind::Text) {
                    item.text = body_text(&body);
                }
                if fields.contains_key("tags") || !item.tags.is_empty() {
                    item.tags = tags;
                }
                continue;
            }
            let mut note = CanvasItem::new(ItemKind::Note, Rect::new(0.0, 0.0, 240.0, 160.0));
            let content = body_text(&body);
            // Fichier sans titre Markdown : son nom sert de titre
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            note.text = if NoteMarkdown::title(&content).is_empty() || !content.trim_start().starts_with('#') {
                format!("# {stem}\n{content}").trim_end().to_string()
            } else {
                content
            };
            note.tags = tags;
            fresh.push(note);
        }
        // Nouvelles notes en grille, à droite de ce qui existe
        let start_x = file.document.bounds(None).map(|b| b.max_x() + 80.0).unwrap_or(0.0);
        let start_y = file.document.bounds(None).map(|b| b.y).unwrap_or(0.0);
        let z = file.document.items.iter().map(|i| i.z_index).fold(0.0, f64::max);
        for (n, mut note) in fresh.into_iter().enumerate() {
            let (col, row) = ((n % 4) as f64, (n / 4) as f64);
            note.frame = Rect::new(start_x + col * 280.0, start_y + row * 220.0, 240.0, 160.0);
            note.z_index = z + 1.0 + n as f64;
            file.document.items.push(note);
        }
        if file.document.items.is_empty() {
            return Err("aucune note Markdown dans ce dossier".into());
        }
        file.viewport = None;

        let entry = self.create_canvas(Some(name), folder, file.document)?;
        // Fichiers joints
        let files = source.join(FILES_DIR);
        if files.is_dir() {
            let assets = self.assets_dir(entry.id);
            for f in fs::read_dir(&files).map_err(|e| e.to_string())?.flatten() {
                if f.path().is_file() {
                    let _ = fs::copy(f.path(), assets.join(f.file_name()));
                }
            }
        }
        Ok(entry)
    }
}
