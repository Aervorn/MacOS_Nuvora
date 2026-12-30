//! Canvas ouvert : son document reste dans Rust pendant qu'on l'utilise (décision de l'étape 3).
//!
//! La page ne garde qu'une copie à dessiner (`CanvasScene`) ; chaque modification (`CanvasEdit`) est
//! appliquée ici, puis la nouvelle scène repart vers la page. L'enregistrement écrit le document de la
//! session : la page n'envoie jamais le document entier.

use nuvora_core::model::{MAX_ZOOM, MIN_ZOOM};
use nuvora_core::{CanvasEdit, CanvasEntry, CanvasFile, CanvasScene, EditOutcome, History, HistoryState, Id, Viewport};
use serde::Serialize;

use crate::canvas::SavedCanvas;
use crate::library::Library;
use crate::Result;

/// Un canvas ouvert
#[derive(Clone, Debug)]
pub struct CanvasSession {
    id: Id,
    file: CanvasFile,
    /// Le contenu a changé depuis le dernier enregistrement (pas seulement la vue)
    dirty: bool,
    /// Annuler / rétablir, propre à ce canvas (vidé quand on en ouvre un autre)
    history: History,
}

/// Ce que la page reçoit à l'ouverture d'un canvas
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OpenedSession {
    pub entry: CanvasEntry,
    /// `None` : jamais ouvert, la page cadre tout le contenu
    pub viewport: Option<Viewport>,
    pub scene: CanvasScene,
    /// Fichiers d'`assets/` mis à la corbeille parce que plus aucun élément ne les utilise
    pub pruned_assets: Vec<String>,
    /// Conteneurs partagés mis à jour depuis un autre canvas (déjà enregistré)
    pub pulled_shared: usize,
}

impl CanvasSession {
    pub fn id(&self) -> Id {
        self.id
    }

    pub fn file(&self) -> &CanvasFile {
        &self.file
    }

    pub fn scene(&self) -> CanvasScene {
        self.file.document.scene()
    }

    /// Le contenu a changé depuis le dernier enregistrement
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Applique une modification envoyée par la page et l'inscrit dans l'historique. Les modifications d'un
    /// même `group` (un geste continu) ne font qu'une entrée.
    pub fn apply(&mut self, edit: &CanvasEdit, group: Option<&str>) -> EditOutcome {
        let before = self.file.document.clone();
        let outcome = self.file.document.apply(edit);
        if outcome.changed {
            self.dirty = true;
            if !edit.is_silent() {
                self.history.record(edit.kind(), before, &self.file.document, group);
            } else if edit.survives_undo() {
                self.history.apply_silent(edit);
            }
        }
        outcome
    }

    /// ⌘Z : rend le document d'avant la dernière modification (`None` : rien à annuler)
    pub fn undo(&mut self) -> Option<String> {
        let (document, kind) = self.history.undo(&self.file.document)?;
        self.file.document = document;
        self.dirty = true;
        Some(kind)
    }

    /// ⇧⌘Z : rétablit la dernière modification annulée
    pub fn redo(&mut self) -> Option<String> {
        let (document, kind) = self.history.redo(&self.file.document)?;
        self.file.document = document;
        self.dirty = true;
        Some(kind)
    }

    /// Fin d'un geste continu : la suite fera une nouvelle entrée dans l'historique
    pub fn close_group(&mut self) {
        self.history.close_group();
    }

    pub fn history(&self) -> HistoryState {
        self.history.state()
    }

    /// Nouvelle position de la vue. Une valeur incohérente (zoom nul, NaN) est refusée plutôt qu'écrite.
    pub fn set_viewport(&mut self, viewport: Viewport) -> Result<()> {
        let Viewport { offset_x, offset_y, zoom } = viewport;
        if !(offset_x.is_finite() && offset_y.is_finite() && zoom.is_finite() && zoom > 0.0) {
            return Err(format!("position de la vue invalide : {offset_x}, {offset_y}, zoom {zoom}"));
        }
        self.file.viewport = Some(Viewport { offset_x, offset_y, zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM) });
        Ok(())
    }
}

impl Library {
    /// Ouvre un canvas et le garde en session (voir `open_canvas` : nettoyage, conteneurs partagés,
    /// fichier illisible jamais ouvert).
    pub fn open_session(&mut self, id: Id) -> Result<(CanvasSession, OpenedSession)> {
        let opened = self.open_canvas(id)?;
        let session = CanvasSession { id, file: opened.file, dirty: false, history: History::default() };
        let view = OpenedSession {
            entry: opened.entry,
            viewport: session.file.viewport,
            scene: session.scene(),
            pruned_assets: opened.pruned_assets,
            pulled_shared: opened.pulled_shared,
        };
        Ok((session, view))
    }

    /// Enregistre le canvas de la session (la date et le nombre de cartes de la bibliothèque ne changent que
    /// si le contenu a changé). Les nouvelles versions des conteneurs partagés sont reportées dans le
    /// document de la session.
    pub fn save_session(&mut self, session: &mut CanvasSession) -> Result<SavedCanvas> {
        let saved = self.save_canvas(session.id, session.file.clone(), session.dirty)?;
        session.dirty = false;
        for stamp in &saved.shared_stamps {
            if let Some(item) = session.file.document.item_mut(stamp.item_id) {
                item.shared_stamp = Some(stamp.stamp.clone());
            }
        }
        session.file.version = CanvasFile::CURRENT_VERSION;
        Ok(saved)
    }
}
