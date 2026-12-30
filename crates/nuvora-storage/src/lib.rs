//! Stockage de Nuvora sur le disque, sans interface (porté de `LibraryStore`, `SharedStore` et de la partie
//! « enregistrement » de `CanvasStore` en Swift).
//!
//! ```text
//! <racine>/                     ~/Library/Application Support/Nuvora (ou Nuvora-dev pendant la migration)
//! ├── library.json              dossiers et liste des canvas
//! ├── library-<horodatage>.json ancien library.json illisible, mis de côté
//! ├── Canvases/<id>/
//! │   ├── canvas.json           éléments, liens, position de la vue
//! │   └── assets/               fichiers importés, notes vocales, aperçus de liens
//! ├── Shared/<id>.json          dernière version publiée de chaque conteneur partagé
//! ├── Shared/assets/            fichiers des conteneurs partagés
//! ├── Icons/                    images choisies comme icônes de canvas
//! └── settings.json             réglages de l'app (étape 5d ; `UserDefaults` dans la version Swift)
//! ```
//!
//! Règles reprises de la version Swift :
//! - toutes les écritures sont atomiques (fichier temporaire puis renommage) ;
//! - un fichier illisible n'est jamais écrasé : `library.json` est mis de côté et la bibliothèque
//!   reconstruite à partir des canvas (`recover.rs`), un canvas illisible n'est pas ouvert ;
//! - supprimer met à la corbeille de macOS (récupérable) ;
//! - à l'ouverture d'un canvas, les fichiers d'`assets/` que plus rien n'utilise vont aussi à la corbeille.

mod canvas;
pub mod capture;
pub mod backup;
pub mod dev;
pub mod files;
pub mod fonts;
pub mod fsutil;
mod import;
mod library;
mod recover;
pub mod markdown_io;
pub mod mcp;
pub mod media;
mod session;
pub mod settings;
pub mod shared;
pub mod web;
mod welcome;

pub use canvas::{OpenedCanvas, SavedCanvas, SharedStamp};
pub use import::{import_from, ImportReport, SourceStatus};
pub use library::{ContainerInsert, ContainerRef, Language, Library, LoadReport, TimelineCard, ICON_EXTENSIONS};
pub use session::{CanvasSession, OpenedSession};
pub use settings::{LoadedSettings, Settings};

/// Erreur lisible, affichée telle quelle dans l'app
pub type Result<T> = std::result::Result<T, String>;

/// Types TypeScript de l'interface, générés à chaque `cargo test` dans `src/bindings/` (à la racine du
/// dépôt). Ne pas modifier ces fichiers à la main.
#[cfg(test)]
mod bindings {
    use std::path::PathBuf;

    use ts_rs::{Config, TS};

    #[test]
    fn export_typescript_bindings() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src/bindings");
        // Les entiers 64 bits arrivent en `number` par JSON (jamais au-delà de 2^53 ici)
        let config = Config::new().with_out_dir(&dir).with_large_int("number");
        // Chaque type exporte aussi ceux dont il dépend
        nuvora_core::LibraryIndex::export_all(&config).unwrap();
        nuvora_core::CanvasFile::export_all(&config).unwrap();
        nuvora_core::SharedFile::export_all(&config).unwrap();
        nuvora_core::MarkdownBlock::export_all(&config).unwrap();
        nuvora_core::CanvasEdit::export_all(&config).unwrap();
        nuvora_core::EditOutcome::export_all(&config).unwrap();
        nuvora_core::HistoryState::export_all(&config).unwrap();
        nuvora_core::NoteHeight::export_all(&config).unwrap();
        nuvora_core::InspectTarget::export_all(&config).unwrap();
        nuvora_core::Inspection::export_all(&config).unwrap();
        nuvora_core::markdown::Edit::export_all(&config).unwrap();
        nuvora_core::markdown::TextRange::export_all(&config).unwrap();
        nuvora_core::markdown::NoteTask::export_all(&config).unwrap();
        nuvora_core::markdown::Edit::export_all(&config).unwrap();
        nuvora_core::markdown::TextRange::export_all(&config).unwrap();
        crate::Language::export_all(&config).unwrap();
        crate::LoadReport::export_all(&config).unwrap();
        crate::ContainerRef::export_all(&config).unwrap();
        crate::ContainerInsert::export_all(&config).unwrap();
        crate::LoadedSettings::export_all(&config).unwrap();
        crate::OpenedCanvas::export_all(&config).unwrap();
        crate::OpenedSession::export_all(&config).unwrap();
        crate::SavedCanvas::export_all(&config).unwrap();
        crate::SourceStatus::export_all(&config).unwrap();
        crate::ImportReport::export_all(&config).unwrap();
        crate::TimelineCard::export_all(&config).unwrap();
    }
}
