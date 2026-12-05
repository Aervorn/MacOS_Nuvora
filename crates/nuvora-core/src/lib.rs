//! Cœur de Nuvora : modèle de données et opérations, sans interface ni accès au disque.
//!
//! Portage du dossier `Nuvora/Core` de la version Swift. Les noms de fonctions suivent ceux de Swift
//! (en snake_case) pour qu'on retrouve facilement l'original. Comme en Swift, rien ici ne touche au
//! disque, au réseau ou à l'interface : la crate se teste seule (`cargo test -p nuvora-core`) et pourra
//! être compilée en WASM pour l'interface.
//!
//! Le format JSON est celui de la version Swift (`JSONEncoder` avec `.sortedKeys` et dates ISO 8601) :
//! identifiants en majuscules, dates à la seconde, rectangles `[[x, y], [largeur, hauteur]]`.

pub mod edit;
pub mod geometry;
pub mod history;
pub mod inspect;
pub mod helpers;
pub mod ids;
pub mod json;
pub mod library;
pub mod markdown;
pub mod model;
pub mod ops;
pub mod scene;
pub mod shared;

pub use edit::{CanvasEdit, EditOutcome, NoteHeight};
pub use history::{History, HistoryState};
pub use inspect::{InspectTarget, Inspection, ItemInspection, ItemRef, LinkInspection, Relation};
pub use geometry::{CanvasTransform, ConnectionCurve, Point, Rect, Size};
pub use ids::{Id, Timestamp};
pub use library::{CanvasEntry, LibraryFolder, LibraryIndex, LibraryTag};
pub use markdown::{MarkdownBlock, NoteMarkdown};
pub use model::{
    CanvasDocument, CanvasFile, CanvasItem, Connection, ItemColor, ItemKind, LinkDirection, LinkPreview, TextSize,
    LinkSide, LinkStyle, MediaInfo, Viewport, CONTAINER_HEADER_HEIGHT,
};
pub use scene::{CanvasScene, CollapsedSummary, VisibleConnection};
pub use shared::{SharedContent, SharedFile};
