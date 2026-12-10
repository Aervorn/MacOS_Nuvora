//! Modèle de données d'un canvas (porté de `CanvasModel.swift`).
//!
//! Lecture **tolérante**, comme en Swift : un champ absent prend sa valeur par défaut, un type d'élément
//! inconnu devient une note, une couleur inconnue devient « neutre ». Écriture : les champs facultatifs
//! vides sont omis, comme le fait `JSONEncoder`.

use serde::{Deserialize, Deserializer, Serialize};

use crate::geometry::{Rect, Size};
use crate::ids::{Id, Timestamp};

/// Hauteur de l'en-tête d'un conteneur (et de tout le conteneur quand il est réduit)
pub const CONTAINER_HEADER_HEIGHT: f64 = 44.0;
pub const MIN_ZOOM: f64 = 0.1;
pub const MAX_ZOOM: f64 = 4.0;

/// Nature d'un élément posé sur un canvas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    #[default]
    Note,
    Voice,
    Image,
    Video,
    Document,
    Link,
    Container,
    /// Texte libre posé sur le canvas, sans carte (Markdown, comme une note)
    Text,
    /// Émoji posé sur le canvas, sans carte (dans `text`)
    Emoji,
    /// Surligneur : rectangle de couleur semi-transparent, libre, dessiné au-dessus de tout, sans lien
    Highlight,
}

impl ItemKind {
    pub const ALL: [ItemKind; 10] = [
        ItemKind::Note,
        ItemKind::Voice,
        ItemKind::Image,
        ItemKind::Video,
        ItemKind::Document,
        ItemKind::Link,
        ItemKind::Container,
        ItemKind::Text,
        ItemKind::Emoji,
        ItemKind::Highlight,
    ];
}

/// Taille des caractères d'un texte libre.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Medium,
    Large,
    Huge,
}

impl TextSize {
    /// Corps du texte, en points du canvas
    pub fn points(self) -> f64 {
        match self {
            TextSize::Small => 13.0,
            TextSize::Medium => 17.0,
            TextSize::Large => 26.0,
            TextSize::Huge => 40.0,
        }
    }
}

/// Teinte d'un élément ou d'un lien (traduite en couleur par l'interface).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemColor {
    #[default]
    Plain,
    Yellow,
    Orange,
    Red,
    Pink,
    Purple,
    Blue,
    Teal,
    Green,
    Gray,
}

/// Sens d'un lien entre deux éléments.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkDirection {
    /// Sans flèche
    None,
    /// De la source vers la cible
    #[default]
    Forward,
    /// De la cible vers la source
    Backward,
    /// Dans les deux sens
    Both,
}

impl LinkDirection {
    pub fn arrow_at_end(self) -> bool {
        matches!(self, LinkDirection::Forward | LinkDirection::Both)
    }
    pub fn arrow_at_start(self) -> bool {
        matches!(self, LinkDirection::Backward | LinkDirection::Both)
    }
}

/// Trait plein, tirets, pointillés
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

/// Côté d'un élément où un lien est accroché, quand on l'a choisi (étape 3c, absent de la version Swift).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkSide {
    Top,
    Right,
    Bottom,
    Left,
}

impl LinkSide {
    pub const ALL: [LinkSide; 4] = [LinkSide::Top, LinkSide::Right, LinkSide::Bottom, LinkSide::Left];

    /// Côté gauche ou droit : le lien en part à l'horizontale
    pub fn is_horizontal(self) -> bool {
        matches!(self, LinkSide::Left | LinkSide::Right)
    }

    /// Direction vers l'extérieur de l'élément
    pub fn normal(self) -> (f64, f64) {
        match self {
            LinkSide::Top => (0.0, -1.0),
            LinkSide::Right => (1.0, 0.0),
            LinkSide::Bottom => (0.0, 1.0),
            LinkSide::Left => (-1.0, 0.0),
        }
    }
}

/// Lit une valeur d'énumération ; tout ce qui ne se lit pas (valeur inconnue, mauvais type) donne la
/// valeur par défaut. Équivalent de `(try? c.decode(…)) ?? défaut` en Swift.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// Version facultative de `lenient` : valeur inconnue → absente.
pub(crate) fn lenient_opt<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}


/// Écrit les valeurs `Float` comme Swift (`0.1` et pas `0.10000000149011612`) : chaque `f32` passe par
/// sa forme décimale la plus courte avant d'être converti en `f64`.
fn serialize_waveform<S: serde::Serializer>(values: &Option<Vec<f32>>, serializer: S) -> Result<S::Ok, S::Error> {
    let converted: Option<Vec<f64>> = values
        .as_ref()
        .map(|v| v.iter().map(|f| f.to_string().parse::<f64>().unwrap_or(*f as f64)).collect());
    converted.serialize(serializer)
}

/// Informations sur un fichier importé (image, vidéo, audio, document).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel_height: Option<f64>,
    /// Durée en secondes (audio, vidéo)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// Taille du fichier en octets
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_size: Option<i64>,
    /// Nombre de pages (PDF)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_count: Option<i64>,
}

/// Aperçu d'une page web, récupéré une fois puis gardé avec le canvas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkPreview {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Image de la page, enregistrée dans les fichiers du canvas
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_asset: Option<String>,
    /// Icône du site, enregistrée dans les fichiers du canvas
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched_at: Option<Timestamp>,
    /// La dernière récupération a échoué
    #[serde(default)]
    pub failed: bool,
}

/// Un élément du canvas. Une seule structure pour tous les types : chaque type n'utilise que les champs
/// qui le concernent.
///
/// Ajouter un champ : lui donner `#[serde(default)]` (et `skip_serializing_if` s'il est facultatif),
/// sinon les fichiers des versions précédentes ne se liraient plus.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasItem {
    pub id: Id,
    #[serde(default, deserialize_with = "lenient")]
    pub kind: ItemKind,
    /// Position et taille, en coordonnées du canvas (indépendantes du zoom)
    pub frame: Rect,
    /// Conteneur qui contient l'élément
    #[serde(rename = "parentID", default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Id>,
    #[serde(default)]
    pub z_index: f64,
    #[serde(default, deserialize_with = "lenient")]
    pub color: ItemColor,
    /// Texte d'une note, titre d'un conteneur, titre personnalisé d'un lien
    #[serde(default)]
    pub text: String,
    /// Fichier dans le dossier `assets` du canvas
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    /// Nom d'origine d'un fichier importé
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_name: Option<String>,
    /// Adresse d'un lien web
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<LinkPreview>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<MediaInfo>,
    /// Transcription d'une note vocale
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// Forme d'onde d'une note vocale (valeurs entre 0 et 1)
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "serialize_waveform")]
    pub waveform: Option<Vec<f32>>,
    /// Conteneur réduit : son contenu est masqué
    #[serde(default)]
    pub collapsed: bool,
    /// Hauteur du conteneur développé, gardée pendant qu'il est réduit
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded_height: Option<f64>,
    /// Conteneur partagé entre plusieurs canvas : identifiant commun à toutes ses occurrences
    #[serde(rename = "sharedID", default, skip_serializing_if = "Option::is_none")]
    pub shared_id: Option<Id>,
    /// Version du contenu partagé que cette occurrence a reçue ou envoyée
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_stamp: Option<String>,
    #[serde(default)]
    pub created_at: Timestamp,
    /// Étiquettes (décembre 2026, version Tauri seulement : la version Swift les ignore, et les perd si elle
    /// réenregistre le canvas). Pas sur les conteneurs. Normalisées par `helpers::normalize_tag`.
    // Absent du JSON quand il est vide : facultatif pour la page
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Taille des caractères d'un texte libre (décembre 2026 ; absent : moyenne)
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_opt")]
    pub text_size: Option<TextSize>,
}

impl CanvasItem {
    pub fn new(kind: ItemKind, frame: Rect) -> Self {
        CanvasItem {
            id: Id::new(),
            kind,
            frame,
            parent_id: None,
            z_index: 0.0,
            color: ItemColor::Plain,
            text: String::new(),
            asset: None,
            original_name: None,
            url: None,
            preview: None,
            media: None,
            transcript: None,
            waveform: None,
            collapsed: false,
            expanded_height: None,
            shared_id: None,
            shared_stamp: None,
            created_at: Timestamp::now(),
            tags: Vec::new(),
            text_size: None,
        }
    }

    pub fn is_container(&self) -> bool {
        self.kind == ItemKind::Container
    }

    /// Fichiers du canvas utilisés par l'élément
    pub fn referenced_assets(&self) -> Vec<String> {
        let mut result = Vec::new();
        if let Some(a) = &self.asset {
            result.push(a.clone());
        }
        if let Some(p) = &self.preview {
            if let Some(a) = &p.image_asset {
                result.push(a.clone());
            }
            if let Some(a) = &p.icon_asset {
                result.push(a.clone());
            }
        }
        result
    }

    /// Taille minimale quand on redimensionne
    pub fn minimum_size(&self) -> Size {
        match self.kind {
            ItemKind::Note => Size::new(120.0, 60.0),
            ItemKind::Voice => Size::new(220.0, 110.0),
            ItemKind::Image | ItemKind::Video => Size::new(80.0, 60.0),
            ItemKind::Document => Size::new(160.0, 120.0),
            ItemKind::Link => Size::new(200.0, 90.0),
            ItemKind::Container => Size::new(200.0, CONTAINER_HEADER_HEIGHT),
            ItemKind::Text => Size::new(40.0, 20.0),
            ItemKind::Emoji => Size::new(24.0, 24.0),
            ItemKind::Highlight => Size::new(16.0, 10.0),
        }
    }

    pub fn is_highlight(&self) -> bool {
        self.kind == ItemKind::Highlight
    }

    /// Les images, les vidéos et les émojis gardent leurs proportions quand on les redimensionne
    pub fn keeps_aspect_ratio(&self) -> bool {
        matches!(self.kind, ItemKind::Image | ItemKind::Video | ItemKind::Emoji)
    }

    /// Éléments sans carte : texte libre et émoji
    pub fn is_bare(&self) -> bool {
        matches!(self.kind, ItemKind::Text | ItemKind::Emoji)
    }
}

/// Lien entre deux éléments.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Connection {
    pub id: Id,
    pub from: Id,
    pub to: Id,
    #[serde(default, deserialize_with = "lenient")]
    pub direction: LinkDirection,
    #[serde(default, deserialize_with = "lenient")]
    pub style: LinkStyle,
    #[serde(default, deserialize_with = "lenient")]
    pub color: ItemColor,
    #[serde(default)]
    pub label: String,
    /// Côtés choisis à la main (`None` : côtés calculés par Nuvora, qui se font face). Absents des fichiers
    /// de la version Swift, qui les ignore à la lecture et les perd si elle réenregistre le canvas.
    #[serde(rename = "fromSide", default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_opt")]
    pub from_side: Option<LinkSide>,
    #[serde(rename = "toSide", default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_opt")]
    pub to_side: Option<LinkSide>,
}

impl Connection {
    pub fn new(from: Id, to: Id, direction: LinkDirection) -> Self {
        Connection {
            id: Id::new(),
            from,
            to,
            direction,
            style: LinkStyle::Solid,
            color: ItemColor::Plain,
            label: String::new(),
            from_side: None,
            to_side: None,
        }
    }
}

/// Position de la vue sur le canvas : point écran = point canvas × zoom + décalage.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Viewport {
    pub offset_x: f64,
    pub offset_y: f64,
    pub zoom: f64,
}

/// Contenu d'un canvas : ses éléments et leurs liens.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct CanvasDocument {
    #[serde(default)]
    pub items: Vec<CanvasItem>,
    #[serde(default)]
    pub connections: Vec<Connection>,
}

/// Fichier `canvas.json` d'un canvas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct CanvasFile {
    #[serde(default = "CanvasFile::current_version")]
    pub version: i64,
    pub document: CanvasDocument,
    /// `None` : jamais ouvert, la vue s'ajustera au contenu
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<Viewport>,
}

impl CanvasFile {
    pub const CURRENT_VERSION: i64 = 1;

    fn current_version() -> i64 {
        Self::CURRENT_VERSION
    }

    pub fn new(document: CanvasDocument, viewport: Option<Viewport>) -> Self {
        CanvasFile { version: Self::CURRENT_VERSION, document, viewport }
    }
}
