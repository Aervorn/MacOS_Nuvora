//! Capture rapide (décembre 2026, reprise de Zettly) : une idée tapée dans la petite fenêtre de capture, ou
//! l'onglet du navigateur au premier plan, arrive dans le canvas « Boîte de réception », créé au besoin à la
//! racine de la bibliothèque. Les captures s'empilent en colonne, la plus récente en bas.

use nuvora_core::edit::{LINK_CARD_HEIGHT, LINK_CARD_WIDTH};
use nuvora_core::helpers::WebAddress;
use nuvora_core::{CanvasDocument, CanvasEdit, Id, Rect};

use crate::library::Language;
use crate::{Library, Result};

/// Écart entre deux captures de la colonne
pub const CAPTURE_GAP: f64 = 24.0;
/// Taille d'une note capturée (comme une nouvelle note)
pub const CAPTURE_NOTE: (f64, f64) = (240.0, 160.0);

/// Ce qui est capturé
#[derive(Clone, Debug, PartialEq)]
pub enum Capture {
    /// Une idée tapée (Markdown) ; une adresse web seule devient un lien
    Text(String),
    /// Une page web (onglet du navigateur)
    Link { url: String, title: Option<String> },
}

/// Place de la prochaine capture : sous tout ce qui est déjà là, aligné à gauche
pub fn next_frame(doc: &CanvasDocument, width: f64, height: f64) -> Rect {
    match doc.bounds(None) {
        Some(b) => Rect::new(b.x, b.max_y() + CAPTURE_GAP, width, height),
        None => Rect::new(0.0, 0.0, width, height),
    }
}

/// Ce qu'une capture ajoute à la boîte de réception : la carte, et le titre à lui donner une fois créée
/// (titre de l'onglet). `None` : rien à capturer.
pub fn capture_edit(doc: &CanvasDocument, capture: &Capture) -> Option<(CanvasEdit, Option<String>)> {
    let (url, title) = match capture {
        Capture::Text(text) => {
            let text = text.trim();
            if text.is_empty() {
                return None;
            }
            match WebAddress::parse(text) {
                Some(address) => (address.href, None),
                None => {
                    let (w, h) = CAPTURE_NOTE;
                    return Some((CanvasEdit::AddNote { frame: next_frame(doc, w, h), text: text.to_string() }, None));
                }
            }
        }
        Capture::Link { url, title } => (WebAddress::parse(url)?.href, title.as_ref().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())),
    };
    Some((CanvasEdit::AddLink { frame: next_frame(doc, LINK_CARD_WIDTH, LINK_CARD_HEIGHT), url }, title))
}

/// Nom donné par Nuvora à la boîte de réception, en français et en anglais
const INBOX_NAMES: (&str, &str) = ("Boîte de réception", "Inbox");

impl Library {
    /// La boîte de réception suit la langue de l'interface, tant qu'on ne l'a pas renommée soi-même
    pub(crate) fn translate_inbox(&mut self) -> Result<()> {
        let name = self.language.pick(INBOX_NAMES.0, INBOX_NAMES.1);
        let Some(id) = self.index.inbox_id else { return Ok(()) };
        let Some(entry) = self.index.canvases.iter_mut().find(|c| c.id == id) else { return Ok(()) };
        if entry.name == name || ![INBOX_NAMES.0, INBOX_NAMES.1].contains(&entry.name.as_str()) {
            return Ok(());
        }
        entry.name = name.to_string();
        self.save_index()
    }

    /// La boîte de réception : celle de la bibliothèque, ou un nouveau canvas à la racine
    pub fn ensure_inbox(&mut self) -> Result<Id> {
        if let Some(id) = self.index.inbox_id.filter(|id| self.index.canvas(*id).is_some()) {
            return Ok(id);
        }
        let name = self.language.pick(INBOX_NAMES.0, INBOX_NAMES.1).to_string();
        let entry = self.create_canvas(Some(name), None, CanvasDocument::default())?;
        if let Some(c) = self.index.canvases.iter_mut().find(|c| c.id == entry.id) {
            c.icon = Some("emoji:📥".into());
        }
        self.index.inbox_id = Some(entry.id);
        self.save_index()?;
        Ok(entry.id)
    }

    pub fn language(&self) -> Language {
        self.language
    }
}
