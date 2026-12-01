//! Canvas ouvert : son document reste dans Rust pendant qu'on l'utilise (décision de l'étape 3).
//!
//! La page ne garde qu'une copie à dessiner (`CanvasScene`) ; chaque modification passera par une
//! commande qui agit sur la session, puis renvoie la nouvelle scène (à partir de l'étape 3b).
//! L'enregistrement écrit le document de la session : la page n'envoie plus le document entier.

use nuvora_core::model::{MAX_ZOOM, MIN_ZOOM};
use nuvora_core::{CanvasEntry, CanvasFile, CanvasScene, Id, Viewport};
use serde::Serialize;

use crate::canvas::SavedCanvas;
use crate::library::Library;
use crate::Result;

/// Un canvas ouvert
#[derive(Clone, Debug)]
pub struct CanvasSession {
    id: Id,
    file: CanvasFile,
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
    /// Fichiers d'`assets/` supprimés parce que plus aucun élément ne les utilise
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
        let session = CanvasSession { id, file: opened.file };
        let view = OpenedSession {
            entry: opened.entry,
            viewport: session.file.viewport,
            scene: session.scene(),
            pruned_assets: opened.pruned_assets,
            pulled_shared: opened.pulled_shared,
        };
        Ok((session, view))
    }

    /// Enregistre le canvas de la session. Les nouvelles versions des conteneurs partagés sont reportées
    /// dans le document de la session.
    pub fn save_session(&mut self, session: &mut CanvasSession, content_changed: bool) -> Result<SavedCanvas> {
        let saved = self.save_canvas(session.id, session.file.clone(), content_changed)?;
        for stamp in &saved.shared_stamps {
            if let Some(item) = session.file.document.item_mut(stamp.item_id) {
                item.shared_stamp = Some(stamp.stamp.clone());
            }
        }
        session.file.version = CanvasFile::CURRENT_VERSION;
        Ok(saved)
    }
}
