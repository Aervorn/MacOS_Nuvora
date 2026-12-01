//! Markdown des notes (porté de `NoteMarkdown.swift`) : un lecteur maison, pas un moteur complet.
//! Titres, listes, tâches à cocher, citations et blocs de code ; la mise en forme dans une ligne
//! (gras, italique, code, liens) est laissée à l'interface.
//!
//! Les sélections (`TextRange`) sont comptées en **unités UTF-16**, comme `NSRange` en Swift et comme
//! `selectionStart` / `selectionEnd` d'un champ de texte HTML : on peut les passer telles quelles.

use serde::{Deserialize, Serialize};

/// Un bloc d'une note écrite en Markdown.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum MarkdownBlock {
    Heading { level: usize, text: String },
    Paragraph { text: String },
    Bullet { text: String },
    /// Tâche à cocher ; `line` est le numéro de sa ligne dans le texte de la note
    Task { line: usize, done: bool, text: String },
    Quote { text: String },
    Code { text: String },
}

/// Une tâche d'une note
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct NoteTask {
    pub line: usize,
    pub done: bool,
    pub text: String,
}

/// Une mise en forme à appliquer à la sélection
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "marker", rename_all = "camelCase")]
pub enum Edit {
    /// Marque de part et d'autre de la sélection (gras, italique, code)
    Wrap(String),
    /// Marque au début de chaque ligne touchée (titre, liste, tâche, citation)
    LinePrefix(String),
    /// Lien : [sélection](https://)
    Link,
}

/// Sélection dans un texte, en unités UTF-16 (équivalent de `NSRange`)
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TextRange {
    pub location: usize,
    pub length: usize,
}

impl TextRange {
    pub const fn new(location: usize, length: usize) -> Self {
        TextRange { location, length }
    }
    pub fn end(&self) -> usize {
        self.location + self.length
    }
}

/// `CharacterSet.whitespaces` de Swift : espaces et tabulations, sans les retours à la ligne.
fn is_swift_whitespace(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn trim_ws(s: &str) -> &str {
    s.trim_matches(is_swift_whitespace)
}

/// Retire les `n` premiers caractères
fn drop_first(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[i..],
        None => "",
    }
}

pub struct NoteMarkdown;

impl NoteMarkdown {
    pub fn blocks(text: &str) -> Vec<MarkdownBlock> {
        let mut blocks = Vec::new();
        let mut paragraph: Vec<&str> = Vec::new();
        let mut code: Option<Vec<&str>> = None;

        fn flush(blocks: &mut Vec<MarkdownBlock>, paragraph: &mut Vec<&str>) {
            if !paragraph.is_empty() {
                blocks.push(MarkdownBlock::Paragraph { text: paragraph.join("\n") });
                paragraph.clear();
            }
        }

        for (number, raw) in text.split('\n').enumerate() {
            let line = trim_ws(raw);
            if line.starts_with("```") {
                if let Some(open) = code.take() {
                    blocks.push(MarkdownBlock::Code { text: open.join("\n") });
                } else {
                    flush(&mut blocks, &mut paragraph);
                    code = Some(Vec::new());
                }
                continue;
            }
            if let Some(open) = code.as_mut() {
                open.push(raw);
                continue;
            }
            if line.is_empty() {
                flush(&mut blocks, &mut paragraph);
                continue;
            }
            if let Some((done, text)) = Self::parse_task(line) {
                flush(&mut blocks, &mut paragraph);
                blocks.push(MarkdownBlock::Task { line: number, done, text });
            } else if let Some((level, text)) = Self::parse_heading(line) {
                flush(&mut blocks, &mut paragraph);
                blocks.push(MarkdownBlock::Heading { level, text });
            } else if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("• ") {
                flush(&mut blocks, &mut paragraph);
                blocks.push(MarkdownBlock::Bullet { text: drop_first(line, 2).to_string() });
            } else if line.starts_with('>') {
                flush(&mut blocks, &mut paragraph);
                blocks.push(MarkdownBlock::Quote { text: trim_ws(drop_first(line, 1)).to_string() });
            } else {
                paragraph.push(line);
            }
        }
        if let Some(open) = code {
            blocks.push(MarkdownBlock::Code { text: open.join("\n") });
        }
        flush(&mut blocks, &mut paragraph);
        blocks
    }

    /// « - [ ] texte » ou « - [x] texte » → (cochée, texte)
    pub fn parse_task(line: &str) -> Option<(bool, String)> {
        for marker in ["- [", "* ["] {
            if let Some(rest) = line.strip_prefix(marker) {
                let mut chars = rest.chars();
                let state = chars.next()?;
                let after = chars.as_str();
                if !after.starts_with(']') {
                    return None;
                }
                if !matches!(state, ' ' | 'x' | 'X') {
                    return None;
                }
                let text = trim_ws(drop_first(after, 1)).to_string();
                return Some((state != ' ', text));
            }
        }
        None
    }

    /// « ## Titre » → (2, « Titre »)
    pub fn parse_heading(line: &str) -> Option<(usize, String)> {
        let hashes = line.chars().take_while(|&c| c == '#').count();
        if !(1..=6).contains(&hashes) || !drop_first(line, hashes).starts_with(' ') {
            return None;
        }
        Some((hashes, trim_ws(drop_first(line, hashes + 1)).to_string()))
    }

    /// Coche ou décoche la tâche de la ligne donnée.
    pub fn toggle_task(text: &str, line: usize) -> String {
        let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
        let Some(current) = lines.get(line).cloned() else { return text.to_string() };
        lines[line] = if current.contains("[ ]") {
            current.replacen("[ ]", "[x]", 1)
        } else if current.contains("[x]") {
            current.replacen("[x]", "[ ]", 1)
        } else if current.contains("[X]") {
            current.replacen("[X]", "[ ]", 1)
        } else {
            current
        };
        lines.join("\n")
    }

    /// Ajoute la marque au début de chaque ligne non vide, ou la retire si toutes la portent déjà.
    pub fn toggle_prefix(prefix: &str, block: &str) -> String {
        let lines: Vec<&str> = block.split('\n').collect();
        let filled: Vec<&&str> = lines.iter().filter(|l| !trim_ws(l).is_empty()).collect();
        let all_marked = !filled.is_empty() && filled.iter().all(|l| l.starts_with(prefix));
        // Une ligne seule et vide reçoit quand même la marque (on commence une liste)
        let single = lines.len() == 1;
        lines
            .iter()
            .map(|line| {
                if all_marked {
                    line.strip_prefix(prefix).unwrap_or(line).to_string()
                } else if trim_ws(line).is_empty() && !single {
                    line.to_string()
                } else {
                    format!("{prefix}{line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Applique une mise en forme. Renvoie le nouveau texte et la sélection à rétablir.
    /// `placeholder` remplace une sélection vide.
    pub fn apply(edit: &Edit, text: &str, selection: TextRange, placeholder: &str) -> (String, TextRange) {
        let source: Vec<u16> = text.encode_utf16().collect();
        if selection.end() > source.len() {
            return (text.to_string(), selection);
        }
        let len16 = |s: &str| s.encode_utf16().count();
        let slice = |from: usize, to: usize| String::from_utf16_lossy(&source[from..to]);
        let replace = |range: TextRange, with: &str| {
            let mut out: Vec<u16> = source[..range.location].to_vec();
            out.extend(with.encode_utf16());
            out.extend_from_slice(&source[range.end()..]);
            String::from_utf16_lossy(&out)
        };
        let selected = slice(selection.location, selection.end());

        match edit {
            Edit::Wrap(marker) => {
                let inner = if selected.is_empty() { placeholder.to_string() } else { selected };
                let result = replace(selection, &format!("{marker}{inner}{marker}"));
                (result, TextRange::new(selection.location + len16(marker), len16(&inner)))
            }
            Edit::LinePrefix(prefix) => {
                let mut lines = line_range(&source, selection);
                if lines.length > 0 && source[lines.end() - 1] == u16::from(b'\n') {
                    lines.length -= 1;
                }
                let replaced = Self::toggle_prefix(prefix, &slice(lines.location, lines.end()));
                let result = replace(lines, &replaced);
                (result, TextRange::new(lines.location, len16(&replaced)))
            }
            Edit::Link => {
                let title = if selected.is_empty() { placeholder.to_string() } else { selected };
                let address = "https://";
                let result = replace(selection, &format!("[{title}]({address})"));
                (result, TextRange::new(selection.location + len16(&title) + 3, len16(address)))
            }
        }
    }

    /// Tâches d'une note
    pub fn tasks(text: &str) -> Vec<NoteTask> {
        Self::blocks(text)
            .into_iter()
            .filter_map(|b| match b {
                MarkdownBlock::Task { line, done, text } => Some(NoteTask { line, done, text }),
                _ => None,
            })
            .collect()
    }

    /// Première ligne lisible d'une note, sans les marques de Markdown (pour les titres et les listes)
    pub fn title(text: &str) -> String {
        for block in Self::blocks(text) {
            match block {
                MarkdownBlock::Heading { text, .. }
                | MarkdownBlock::Paragraph { text }
                | MarkdownBlock::Bullet { text }
                | MarkdownBlock::Quote { text }
                | MarkdownBlock::Code { text } => {
                    let first = text.split('\n').next().unwrap_or(&text);
                    let plain = first.replace("**", "").replace('`', "");
                    if !plain.is_empty() {
                        return plain;
                    }
                }
                MarkdownBlock::Task { text, .. } => {
                    if !text.is_empty() {
                        return text;
                    }
                }
            }
        }
        String::new()
    }
}

/// Équivalent de `NSString.lineRange(for:)` : des débuts de ligne touchés par la sélection jusqu'à la
/// fin de la dernière ligne, retour à la ligne compris.
fn line_range(source: &[u16], selection: TextRange) -> TextRange {
    let newline = u16::from(b'\n');
    let start = source[..selection.location].iter().rposition(|&c| c == newline).map_or(0, |i| i + 1);
    let last = if selection.length > 0 { selection.end() - 1 } else { selection.location };
    let end = if last >= source.len() {
        source.len()
    } else {
        source[last..].iter().position(|&c| c == newline).map_or(source.len(), |i| last + i + 1)
    };
    TextRange::new(start, end - start)
}
