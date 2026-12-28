//! Modifications faites sur le canvas ouvert (étape 3b) : la page anime le geste, puis envoie le résultat
//! ici à la fin. Portage des parties « fin du geste » de `CanvasStore.swift` (`releaseItem`, `nudge`,
//! `endResize`, `connect`, `delete`, `toggleCollapse`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;
use crate::ids::Id;
use crate::markdown::NoteMarkdown;
use crate::geometry::Size;
use crate::model::{
    CanvasDocument, CanvasItem, ItemColor, ItemKind, LinkDirection, LinkPreview, LinkSide, LinkStyle, MediaInfo,
    TextSize, CONTAINER_HEADER_HEIGHT,
};
use crate::helpers::WebAddress;
use crate::shared::SharedContent;

/// Marge laissée autour d'un élément quand un conteneur s'agrandit pour l'accueillir (Swift : 16)
pub const GROW_PADDING: f64 = 16.0;
/// Marge autour du contenu d'un nouveau conteneur créé par « Grouper » (Swift : 24)
pub const GROUP_PADDING: f64 = 24.0;
/// Décalage d'une copie (Swift : 24 × 24)
pub const DUPLICATE_OFFSET: f64 = 24.0;
/// Hauteur au-delà de laquelle une note ne s'agrandit plus toute seule pour montrer son texte
pub const MAX_NOTE_HEIGHT: f64 = 1400.0;
/// Carte d'un nouveau lien web (`addLink` en Swift) : 300 de large, 250 de haut avec l'image de la page, 96 sans
pub const LINK_CARD_WIDTH: f64 = 300.0;
pub const LINK_CARD_HEIGHT_WITH_IMAGE: f64 = 250.0;
pub const LINK_CARD_HEIGHT: f64 = 96.0;
/// Barres de la forme d'onde d'une note vocale (Swift : 64)
pub const WAVEFORM_BARS: usize = 64;

/// Hauteur dont une note a besoin pour montrer tout son texte, mesurée par la page
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct NoteHeight {
    pub id: Id,
    pub height: f64,
}

/// Une modification du canvas, envoyée par la page.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CanvasEdit {
    /// Déplace des éléments (et tout ce qu'ils contiennent), puis les range dans le conteneur où tombe leur
    /// centre ; les conteneurs d'arrivée s'agrandissent au besoin. Sert au glisser et aux flèches du clavier.
    Move { ids: Vec<Id>, dx: f64, dy: f64 },
    /// Nouveau cadre d'un élément. Les tailles minimales sont imposées ici aussi ; un conteneur accueille
    /// ensuite les voisins qui sont maintenant dedans et laisse sortir les autres.
    Resize { id: Id, frame: Rect },
    /// Relie deux éléments (pas de boucle). Côtés absents : calculés par Nuvora. S'ils sont déjà reliés,
    /// dans un sens ou dans l'autre, pas de second lien : le lien existant reçoit les côtés choisis (et
    /// garde les siens si aucun n'est choisi), puis il est sélectionné.
    Connect {
        from: Id,
        to: Id,
        direction: LinkDirection,
        style: LinkStyle,
        color: ItemColor,
        #[serde(default)]
        from_side: Option<LinkSide>,
        #[serde(default)]
        to_side: Option<LinkSide>,
    },
    /// Côtés d'un lien choisis à la main, ou rendus à Nuvora (`None`)
    SetConnectionSides {
        id: Id,
        #[serde(default)]
        from_side: Option<LinkSide>,
        #[serde(default)]
        to_side: Option<LinkSide>,
    },
    /// Supprime des éléments, leur contenu et leurs liens
    Delete { ids: Vec<Id> },
    DeleteConnection { id: Id },
    /// Réduit ou développe un conteneur
    ToggleCollapse { id: Id },
    /// Nouvelle note (rangée dans le conteneur où elle tombe, tout en haut de la pile)
    AddNote { frame: Rect, text: String },
    /// Colle des éléments venus d'un autre canvas (`CanvasDocument::extract`), sous le contenu existant
    Paste { content: CanvasDocument },
    /// Nouveau texte libre, sans carte (rangé comme une note)
    AddText {
        frame: Rect,
        text: String,
        #[serde(default)]
        size: Option<TextSize>,
    },
    /// Nouvel émoji, sans carte (rangé dans le conteneur où il tombe, qui s'agrandit au besoin). Rien n'est
    /// créé si `emoji` est vide.
    AddEmoji { frame: Rect, emoji: String },
    /// Nouveau surligneur, jaune (rangé comme une note)
    AddHighlight { frame: Rect },
    /// Taille des caractères de textes libres
    SetTextSize { ids: Vec<Id>, size: TextSize },
    /// Texte d'une note ou d'un texte libre, titre d'un conteneur, émoji (jamais vide)
    SetText { id: Id, text: String },
    /// Coche ou décoche la tâche de la ligne `line` d'une note
    ToggleTask { id: Id, line: usize },
    /// Les notes s'agrandissent pour montrer tout leur texte (jamais plus de 1 400, jamais en rétrécissant) ;
    /// un texte libre prend exactement la hauteur de son texte.
    /// Hors historique, comme `noteContentMeasured` en Swift.
    FitNotes { heights: Vec<NoteHeight> },
    /// Nouveau conteneur (rangé dans le conteneur où il tombe, qui s'agrandit au besoin)
    AddContainer { frame: Rect, title: String },
    /// Range des éléments dans un nouveau conteneur (⌘G)
    Group { ids: Vec<Id>, title: String },
    /// Supprime des conteneurs en gardant leur contenu (⇧⌘G)
    Ungroup { ids: Vec<Id> },
    /// Copies décalées de 24 points, avec leur contenu et les liens entre eux (⌘D)
    Duplicate { ids: Vec<Id> },
    SetColor { ids: Vec<Id>, color: ItemColor },
    BringToFront { ids: Vec<Id> },
    SendToBack { ids: Vec<Id> },
    /// Change le sens, le trait, la couleur ou le libellé d'un lien (ce qui est absent ne change pas)
    UpdateConnection {
        id: Id,
        #[serde(default)]
        direction: Option<LinkDirection>,
        #[serde(default)]
        style: Option<LinkStyle>,
        #[serde(default)]
        color: Option<ItemColor>,
        #[serde(default)]
        label: Option<String>,
    },
    /// Inverse un lien : la source devient la cible (avec ses côtés choisis)
    ReverseConnection { id: Id },
    /// Ce conteneur ne suit plus les autres canvas (son contenu reste)
    DetachShared { id: Id },
    /// Fichier importé (image, vidéo, son, document), déjà copié dans `assets/` (`addFileItem` en Swift) : rangé
    /// dans le conteneur où il tombe, tout en haut de la pile. Préparé par Rust (`Library::import_files`).
    AddFile {
        frame: Rect,
        kind: ItemKind,
        asset: String,
        #[serde(default)]
        original_name: Option<String>,
        #[serde(default)]
        media: Option<MediaInfo>,
    },
    /// Informations lues après coup sur un média (durée, taille d'une vidéo, lues par la page). Hors historique,
    /// comme `updateSilently` en Swift. Une vidéo prend les proportions de son image, à largeur égale.
    SetMedia {
        id: Id,
        #[serde(default)]
        duration: Option<f64>,
        #[serde(default)]
        pixel_width: Option<f64>,
        #[serde(default)]
        pixel_height: Option<f64>,
    },
    /// Renomme un élément (`renameContainer` en Swift) : le texte d'un conteneur, d'une note ou d'un lien, le nom
    /// d'origine d'un fichier
    Rename { id: Id, name: String },
    /// Nouveau lien web (`addLink` en Swift), rangé dans le conteneur où il tombe, tout en haut de la pile.
    /// Rien n'est créé si `url` n'est pas une adresse web (`WebAddress::parse`).
    AddLink { frame: Rect, url: String },
    /// Nouvelle adresse d'un lien web (`setAddress`) : l'aperçu est effacé, il sera récupéré de nouveau
    SetAddress { id: Id, url: String },
    /// Aperçu d'un lien web, lu par Rust (`refreshPreview`). Hors historique, et ignoré si l'adresse du lien a
    /// changé entre-temps. Une carte restée à sa taille d'origine s'abaisse s'il n'y a pas d'image, et inversement.
    SetLinkPreview { id: Id, url: String, preview: LinkPreview },
    /// Forme d'onde d'une note vocale (`WaveformReader` en Swift) : la page décode l'audio et envoie environ
    /// 8 000 échantillons, ramenés ici à 64 barres. Hors historique.
    SetWaveform { id: Id, samples: Vec<f32> },
    /// Transcription d'une note vocale (`transcribe`), faite par macOS. Hors historique.
    SetTranscript { id: Id, transcript: String },
    /// Étiquettes : ajoute `add` et retire `remove` sur chaque élément (pas les conteneurs). Sans tenir compte des
    /// majuscules : une étiquette déjà là n'est pas ajoutée deux fois.
    SetTags {
        ids: Vec<Id>,
        #[serde(default)]
        add: Vec<String>,
        #[serde(default)]
        remove: Vec<String>,
    },
    /// Conteneur venu d'un autre canvas (`insertContainer` en Swift), centré sur (`center_x`, `center_y`),
    /// au premier plan. Le contenu est préparé par `Library::prepare_container_insert` (la page ne l'envoie
    /// pas : voir la commande `container_insert`). Conteneur synchronisé déjà présent dans ce canvas : rien
    /// ne change, il est sélectionné.
    InsertContainer {
        center_x: f64,
        center_y: f64,
        content: SharedContent,
        /// `None` : copie indépendante
        #[serde(default, rename = "sharedID")]
        shared_id: Option<Id>,
        #[serde(default)]
        stamp: Option<String>,
    },
}

/// Ce que la page doit savoir après une modification, en plus de la nouvelle scène
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditOutcome {
    /// Le document a changé (sinon rien à enregistrer)
    pub changed: bool,
    /// Lien à sélectionner : celui qui vient d'être créé, ou le lien existant qu'on a retracé
    pub selected_link: Option<Id>,
    /// Élément créé (nouvelle note, nouveau conteneur), à sélectionner
    pub created_item: Option<Id>,
    /// Éléments à sélectionner après la modification (copies, contenu d'un conteneur dégroupé)
    pub select: Option<Vec<Id>>,
}

impl CanvasEdit {
    /// Nature de la modification, inscrite dans l'historique (la page la traduit : « Annuler Déplacer »)
    pub fn kind(&self) -> &'static str {
        match self {
            CanvasEdit::Move { .. } => "move",
            CanvasEdit::Resize { .. } => "resize",
            CanvasEdit::Connect { .. } => "connect",
            CanvasEdit::SetConnectionSides { .. } => "connectionSides",
            CanvasEdit::Delete { .. } => "delete",
            CanvasEdit::DeleteConnection { .. } => "deleteConnection",
            CanvasEdit::ToggleCollapse { .. } => "toggleCollapse",
            CanvasEdit::AddNote { .. } => "addNote",
            CanvasEdit::Paste { .. } => "paste",
            CanvasEdit::AddText { .. } => "addText",
            CanvasEdit::AddEmoji { .. } => "addEmoji",
            CanvasEdit::AddHighlight { .. } => "addHighlight",
            CanvasEdit::SetTextSize { .. } => "setTextSize",
            CanvasEdit::SetText { .. } => "setText",
            CanvasEdit::ToggleTask { .. } => "toggleTask",
            CanvasEdit::FitNotes { .. } => "fitNotes",
            CanvasEdit::AddContainer { .. } => "addContainer",
            CanvasEdit::Group { .. } => "group",
            CanvasEdit::Ungroup { .. } => "ungroup",
            CanvasEdit::Duplicate { .. } => "duplicate",
            CanvasEdit::SetColor { .. } => "setColor",
            CanvasEdit::BringToFront { .. } => "bringToFront",
            CanvasEdit::SendToBack { .. } => "sendToBack",
            CanvasEdit::UpdateConnection { .. } => "updateConnection",
            CanvasEdit::ReverseConnection { .. } => "reverseConnection",
            CanvasEdit::DetachShared { .. } => "detachShared",
            CanvasEdit::InsertContainer { .. } => "insertContainer",
            CanvasEdit::AddFile { kind, .. } => match kind {
                ItemKind::Image => "addImage",
                ItemKind::Video => "addVideo",
                ItemKind::Voice => "addVoice",
                _ => "addDocument",
            },
            CanvasEdit::SetMedia { .. } => "setMedia",
            CanvasEdit::Rename { .. } => "rename",
            CanvasEdit::AddLink { .. } => "addLink",
            CanvasEdit::SetAddress { .. } => "setAddress",
            CanvasEdit::SetLinkPreview { .. } => "setLinkPreview",
            CanvasEdit::SetWaveform { .. } => "setWaveform",
            CanvasEdit::SetTranscript { .. } => "setTranscript",
            CanvasEdit::SetTags { .. } => "setTags",
        }
    }

    /// Modification qui ne passe pas par l'historique (`updateSilently` en Swift)
    pub fn is_silent(&self) -> bool {
        matches!(
            self,
            CanvasEdit::FitNotes { .. }
                | CanvasEdit::SetMedia { .. }
                | CanvasEdit::SetLinkPreview { .. }
                | CanvasEdit::SetWaveform { .. }
                | CanvasEdit::SetTranscript { .. }
        )
    }

    /// Modification silencieuse à garder quand on annule (`History::apply_silent`). Pas la hauteur des notes :
    /// elle dépend de leur texte, que l'annulation change.
    pub fn survives_undo(&self) -> bool {
        self.is_silent() && !matches!(self, CanvasEdit::FitNotes { .. })
    }
}

impl CanvasDocument {
    /// Applique une modification.
    pub fn apply(&mut self, edit: &CanvasEdit) -> EditOutcome {
        let before = self.clone();
        let mut outcome = EditOutcome::default();
        match edit {
            CanvasEdit::Move { ids, dx, dy } => self.move_items(&ids.iter().copied().collect(), *dx, *dy),
            CanvasEdit::Resize { id, frame } => self.resize_item(*id, *frame),
            CanvasEdit::Connect { from, to, direction, style, color, from_side, to_side } => {
                let existing = self
                    .connections
                    .iter_mut()
                    .find(|c| (c.from == *from && c.to == *to) || (c.from == *to && c.to == *from));
                if let Some(link) = existing {
                    if from_side.is_some() || to_side.is_some() {
                        // Lien enregistré dans l'autre sens : les côtés s'échangent
                        let (a, b) = if link.from == *from { (*from_side, *to_side) } else { (*to_side, *from_side) };
                        link.from_side = a;
                        link.to_side = b;
                    }
                    outcome.selected_link = Some(link.id);
                } else if let Some(link) = self.connect(*from, *to, *direction) {
                    if let Some(created) = self.connections.iter_mut().find(|c| c.id == link.id) {
                        created.style = *style;
                        created.color = *color;
                        created.from_side = *from_side;
                        created.to_side = *to_side;
                    }
                    outcome.selected_link = Some(link.id);
                }
            }
            CanvasEdit::Delete { ids } => self.remove(&ids.iter().copied().collect()),
            CanvasEdit::DeleteConnection { id } => self.connections.retain(|c| c.id != *id),
            CanvasEdit::SetConnectionSides { id, from_side, to_side } => {
                if let Some(link) = self.connections.iter_mut().find(|c| c.id == *id) {
                    link.from_side = *from_side;
                    link.to_side = *to_side;
                }
            }
            CanvasEdit::ToggleCollapse { id } => self.toggle_collapse(*id),
            CanvasEdit::AddNote { frame, text } => outcome.created_item = self.add_note(*frame, text),
            CanvasEdit::AddText { frame, text, size } => {
                outcome.created_item = self.add_note(*frame, text);
                if let Some(item) = outcome.created_item.and_then(|id| self.item_mut(id)) {
                    item.kind = ItemKind::Text;
                    item.text_size = size.filter(|s| *s != TextSize::Medium);
                }
            }
            CanvasEdit::AddEmoji { frame, emoji } => outcome.created_item = self.add_emoji(*frame, emoji),
            CanvasEdit::AddHighlight { frame } => outcome.created_item = self.add_highlight(*frame),
            CanvasEdit::Paste { content } => {
                let roots = self.paste(content, None);
                if !roots.is_empty() {
                    outcome.select = Some(roots);
                }
            }
            CanvasEdit::SetTextSize { ids, size } => {
                for item in self.items.iter_mut().filter(|i| i.kind == ItemKind::Text && ids.contains(&i.id)) {
                    item.text_size = (*size != TextSize::Medium).then_some(*size);
                }
            }
            CanvasEdit::SetText { id, text } => {
                if let Some(item) = self.item_mut(*id) {
                    let emoji = text.trim();
                    if item.kind != ItemKind::Emoji {
                        item.text = text.clone();
                    } else if !emoji.is_empty() {
                        item.text = emoji.to_string();
                    }
                }
            }
            CanvasEdit::ToggleTask { id, line } => {
                if let Some(item) = self.item_mut(*id).filter(|i| matches!(i.kind, ItemKind::Note | ItemKind::Text)) {
                    item.text = NoteMarkdown::toggle_task(&item.text, *line);
                }
            }
            CanvasEdit::FitNotes { heights } => self.fit_notes(heights),
            CanvasEdit::AddContainer { frame, title } => outcome.created_item = self.add_container(*frame, title),
            CanvasEdit::Group { ids, title } => {
                outcome.created_item = self.group(&ids.iter().copied().collect(), title, GROUP_PADDING);
            }
            CanvasEdit::Ungroup { ids } => {
                let mut children = Vec::new();
                for &id in ids {
                    if self.item(id).is_some_and(|i| i.is_container()) {
                        children.extend(self.children(id).iter().map(|c| c.id));
                        self.ungroup(id);
                    }
                }
                outcome.select = Some(children);
            }
            CanvasEdit::Duplicate { ids } => {
                let copies = self.duplicate(&ids.iter().copied().collect(), Size::new(DUPLICATE_OFFSET, DUPLICATE_OFFSET));
                let mut copies: Vec<Id> = copies.into_iter().collect();
                copies.sort();
                outcome.select = Some(copies);
            }
            CanvasEdit::SetColor { ids, color } => {
                for item in self.items.iter_mut().filter(|i| ids.contains(&i.id)) {
                    item.color = *color;
                }
            }
            CanvasEdit::BringToFront { ids } => self.bring_to_front(&ids.iter().copied().collect()),
            CanvasEdit::SendToBack { ids } => self.send_to_back(&ids.iter().copied().collect()),
            CanvasEdit::UpdateConnection { id, direction, style, color, label } => {
                if let Some(link) = self.connections.iter_mut().find(|c| c.id == *id) {
                    if let Some(v) = direction {
                        link.direction = *v;
                    }
                    if let Some(v) = style {
                        link.style = *v;
                    }
                    if let Some(v) = color {
                        link.color = *v;
                    }
                    if let Some(v) = label {
                        link.label = v.trim().to_string();
                    }
                }
            }
            CanvasEdit::ReverseConnection { id } => {
                if let Some(link) = self.connections.iter_mut().find(|c| c.id == *id) {
                    std::mem::swap(&mut link.from, &mut link.to);
                    std::mem::swap(&mut link.from_side, &mut link.to_side);
                }
            }
            CanvasEdit::AddFile { frame, kind, asset, original_name, media } => {
                outcome.created_item = self.add_file(*frame, *kind, asset, original_name.clone(), media.clone())
            }
            CanvasEdit::SetMedia { id, duration, pixel_width, pixel_height } => {
                self.set_media(*id, *duration, *pixel_width, *pixel_height)
            }
            CanvasEdit::Rename { id, name } => {
                if let Some(item) = self.item_mut(*id) {
                    match item.kind {
                        ItemKind::Container | ItemKind::Note | ItemKind::Link | ItemKind::Text => item.text = name.clone(),
                        ItemKind::Emoji => {
                            if !name.trim().is_empty() {
                                item.text = name.trim().to_string();
                            }
                        }
                        _ => item.original_name = (!name.is_empty()).then(|| name.clone()),
                    }
                }
            }
            CanvasEdit::AddLink { frame, url } => outcome.created_item = self.add_link(*frame, url),
            CanvasEdit::SetAddress { id, url } => self.set_address(*id, url),
            CanvasEdit::SetLinkPreview { id, url, preview } => self.set_link_preview(*id, url, preview),
            CanvasEdit::SetWaveform { id, samples } => {
                if let Some(item) = self.item_mut(*id).filter(|i| i.kind == ItemKind::Voice) {
                    if !samples.is_empty() && samples.iter().all(|s| s.is_finite()) {
                        item.waveform = Some(crate::helpers::waveform_bars(samples, WAVEFORM_BARS));
                    }
                }
            }
            CanvasEdit::SetTags { ids, add, remove } => self.set_tags(ids, add, remove),
            CanvasEdit::SetTranscript { id, transcript } => {
                if let Some(item) = self.item_mut(*id).filter(|i| i.kind == ItemKind::Voice) {
                    let text = transcript.trim();
                    item.transcript = (!text.is_empty()).then(|| text.to_string());
                }
            }
            CanvasEdit::DetachShared { id } => {
                if let Some(item) = self.item_mut(*id) {
                    item.shared_id = None;
                    item.shared_stamp = None;
                }
            }
            CanvasEdit::InsertContainer { center_x, center_y, content, shared_id, stamp } => {
                let existing = shared_id.and_then(|s| self.items.iter().find(|i| i.shared_id == Some(s)).map(|i| i.id));
                if let Some(existing) = existing {
                    outcome.select = Some(vec![existing]);
                } else {
                    outcome.created_item = self.insert_container(*center_x, *center_y, content, *shared_id, stamp.clone());
                }
            }
        }
        outcome.changed = *self != before;
        outcome
    }

    /// Déplacement (`releaseItem` et `nudge` en Swift)
    fn move_items(&mut self, ids: &HashSet<Id>, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let roots = self.top_level(&ids.iter().copied().filter(|&id| self.item(id).is_some()).collect());
        let mut moving = roots.clone();
        for &root in &roots {
            moving.extend(self.descendants(root));
        }
        for item in self.items.iter_mut().filter(|i| moving.contains(&i.id)) {
            item.frame = item.frame.offset_by(dx, dy);
        }
        self.recompute_parents(&roots);
        // Ordre stable : les conteneurs grandissent de la même façon d'une fois sur l'autre
        let mut ordered: Vec<Id> = roots.into_iter().collect();
        ordered.sort();
        for root in ordered {
            self.grow_containers(root, GROW_PADDING);
        }
    }

    /// Nouvelle note (`addNote` en Swift : rangée dans son conteneur, sans l'agrandir)
    fn add_note(&mut self, frame: Rect, text: &str) -> Option<Id> {
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut item = CanvasItem::new(ItemKind::Note, frame);
        let minimum = item.minimum_size();
        item.frame.width = item.frame.width.max(minimum.width);
        item.frame.height = item.frame.height.max(minimum.height);
        item.z_index = self.max_z() + 1.0;
        item.text = text.to_string();
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        Some(id)
    }

    /// Nouveau surligneur : jaune, au-dessus de tout, rangé là où il tombe (sans agrandir le conteneur)
    fn add_highlight(&mut self, frame: Rect) -> Option<Id> {
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut item = CanvasItem::new(ItemKind::Highlight, frame);
        let minimum = item.minimum_size();
        item.frame.width = item.frame.width.max(minimum.width);
        item.frame.height = item.frame.height.max(minimum.height);
        item.z_index = self.max_z() + 1.0;
        item.color = ItemColor::Yellow;
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        Some(id)
    }

    /// Nouvel émoji : carré, rangé là où il tombe, conteneurs agrandis
    fn add_emoji(&mut self, frame: Rect, emoji: &str) -> Option<Id> {
        let emoji = emoji.trim();
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) || emoji.is_empty() {
            return None;
        }
        let mut item = CanvasItem::new(ItemKind::Emoji, frame);
        let side = item.frame.width.max(item.frame.height).max(item.minimum_size().width);
        item.frame.width = side;
        item.frame.height = side;
        item.z_index = self.max_z() + 1.0;
        item.text = emoji.to_string();
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        self.grow_containers(id, GROW_PADDING);
        Some(id)
    }

    /// Nouveau conteneur (`addContainer` / `insert` en Swift : rangé là où il tombe, conteneurs agrandis)
    fn add_container(&mut self, frame: Rect, title: &str) -> Option<Id> {
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut item = CanvasItem::new(ItemKind::Container, frame);
        let minimum = item.minimum_size();
        item.frame.width = item.frame.width.max(minimum.width);
        item.frame.height = item.frame.height.max(minimum.height);
        item.z_index = self.max_z() + 1.0;
        item.text = title.to_string();
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        self.grow_containers(id, GROW_PADDING);
        Some(id)
    }

    /// Fichier importé, rangé dans le conteneur où il tombe (`insert` en Swift)
    fn add_file(&mut self, frame: Rect, kind: ItemKind, asset: &str, original_name: Option<String>, media: Option<MediaInfo>) -> Option<Id> {
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) || asset.is_empty() {
            return None;
        }
        let mut item = CanvasItem::new(kind, frame);
        let minimum = item.minimum_size();
        item.frame.width = item.frame.width.max(minimum.width);
        item.frame.height = item.frame.height.max(minimum.height);
        item.z_index = self.max_z() + 1.0;
        item.asset = Some(asset.to_string());
        item.original_name = original_name.filter(|n| !n.is_empty());
        item.media = media;
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        self.grow_containers(id, GROW_PADDING);
        Some(id)
    }

    /// Ajoute et retire des étiquettes
    fn set_tags(&mut self, ids: &[Id], add: &[String], remove: &[String]) {
        let add: Vec<String> = add.iter().filter_map(|t| crate::helpers::normalize_tag(t)).collect();
        let remove: Vec<String> = remove.iter().filter_map(|t| crate::helpers::normalize_tag(t)).collect();
        for id in ids {
            let Some(item) = self.item_mut(*id).filter(|i| !i.is_container() && !i.is_highlight()) else { continue };
            item.tags.retain(|t| !remove.iter().any(|r| crate::helpers::same_tag(t, r)));
            for tag in &add {
                if !item.tags.iter().any(|t| crate::helpers::same_tag(t, tag)) {
                    item.tags.push(tag.clone());
                }
            }
        }
    }

    /// Nouveau lien web (`addLink` en Swift)
    fn add_link(&mut self, frame: Rect, url: &str) -> Option<Id> {
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return None;
        }
        let address = WebAddress::parse(url)?;
        let mut item = CanvasItem::new(ItemKind::Link, frame);
        let minimum = item.minimum_size();
        item.frame.width = item.frame.width.max(minimum.width);
        item.frame.height = item.frame.height.max(minimum.height);
        item.z_index = self.max_z() + 1.0;
        item.url = Some(address.href);
        let id = item.id;
        self.items.push(item);
        self.recompute_parents(&HashSet::from([id]));
        self.grow_containers(id, GROW_PADDING);
        Some(id)
    }

    /// Nouvelle adresse d'un lien (`setAddress`) ; une adresse invalide ne change rien
    fn set_address(&mut self, id: Id, url: &str) {
        let Some(address) = WebAddress::parse(url) else { return };
        let Some(item) = self.item_mut(id).filter(|i| i.kind == ItemKind::Link) else { return };
        item.url = Some(address.href);
        item.preview = None;
    }

    /// Aperçu récupéré (`refreshPreview`), pour l'adresse que le lien a encore
    fn set_link_preview(&mut self, id: Id, url: &str, preview: &LinkPreview) {
        let Some(item) = self.item_mut(id).filter(|i| i.kind == ItemKind::Link) else { return };
        if item.url.as_deref() != Some(url) {
            return;
        }
        item.preview = Some(preview.clone());
        // Carte plus basse sans image, tant qu'on ne l'a pas redimensionnée
        let has_image = preview.image_asset.is_some();
        let frame = &mut item.frame;
        if frame.width == LINK_CARD_WIDTH {
            if !has_image && frame.height == LINK_CARD_HEIGHT_WITH_IMAGE {
                frame.height = LINK_CARD_HEIGHT;
            } else if has_image && frame.height == LINK_CARD_HEIGHT {
                frame.height = LINK_CARD_HEIGHT_WITH_IMAGE;
            }
        }
    }

    /// Durée et taille lues après coup (`enrich` en Swift)
    fn set_media(&mut self, id: Id, duration: Option<f64>, pixel_width: Option<f64>, pixel_height: Option<f64>) {
        let Some(item) = self.item_mut(id) else { return };
        let media = item.media.get_or_insert_with(MediaInfo::default);
        if let Some(d) = duration.filter(|d| d.is_finite() && *d >= 0.0) {
            media.duration = Some(d);
        }
        if let (Some(w), Some(h)) = (pixel_width, pixel_height) {
            if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
                media.pixel_width = Some(w);
                media.pixel_height = Some(h);
                if item.kind == ItemKind::Video {
                    let display = crate::helpers::media_display_size(Some(Size { width: w, height: h }), 360.0);
                    item.frame.height = (item.frame.width * display.height / display.width).round();
                }
            }
        }
    }

    /// Conteneur venu d'un autre canvas (`insertContainer` en Swift : posé tel quel, pas rangé dans un autre)
    fn insert_container(&mut self, x: f64, y: f64, content: &SharedContent, shared_id: Option<Id>, stamp: Option<String>) -> Option<Id> {
        if ![x, y, content.width, content.height].iter().all(|v| v.is_finite()) {
            return None;
        }
        let frame = Rect::new(x - content.width / 2.0, y - content.height / 2.0, content.width, content.height);
        let mut item = CanvasItem::new(ItemKind::Container, frame);
        item.z_index = self.max_z() + 1.0;
        item.color = content.color;
        item.text = content.title.clone();
        item.shared_id = shared_id;
        item.shared_stamp = stamp;
        let id = item.id;
        self.items.push(item);
        self.apply_shared(content, id);
        Some(id)
    }

    /// Notes agrandies à la hauteur de leur texte (`noteContentMeasured` en Swift)
    fn fit_notes(&mut self, heights: &[NoteHeight]) {
        for &NoteHeight { id, height } in heights {
            if !height.is_finite() {
                continue;
            }
            let needed = height.ceil().min(MAX_NOTE_HEIGHT);
            let Some(item) = self.item_mut(id).filter(|i| matches!(i.kind, ItemKind::Note | ItemKind::Text)) else { continue };
            if item.kind == ItemKind::Text {
                // Texte libre : sa hauteur est celle de son texte, dans les deux sens
                let fitted = needed.max(item.minimum_size().height);
                if (fitted - item.frame.height).abs() > 0.5 {
                    item.frame.height = fitted;
                    self.grow_containers(id, GROW_PADDING);
                }
            } else if needed > item.frame.height + 0.5 {
                item.frame.height = needed;
                self.grow_containers(id, GROW_PADDING);
            }
        }
    }

    /// Redimensionnement (`resizeItem` + `endResize` en Swift)
    fn resize_item(&mut self, id: Id, frame: Rect) {
        let Some(i) = self.index_of(id) else { return };
        if ![frame.x, frame.y, frame.width, frame.height].iter().all(|v| v.is_finite()) {
            return;
        }
        let item = &self.items[i];
        let minimum = item.minimum_size();
        let mut frame = frame;
        frame.width = frame.width.max(minimum.width);
        frame.height = frame.height.max(minimum.height);
        if item.is_container() && item.collapsed {
            frame.height = CONTAINER_HEADER_HEIGHT;
        }
        if item.kind == ItemKind::Emoji {
            let side = frame.width.max(frame.height);
            frame.width = side;
            frame.height = side;
        }
        self.items[i].frame = frame;
        self.grow_containers(id, GROW_PADDING);
        self.refresh_membership(id);
    }
}
