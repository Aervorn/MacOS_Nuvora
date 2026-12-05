//! Modifications venues d'ailleurs que la page : capture rapide (`capture.rs`) et serveur MCP (`mcp.rs`).
//!
//! Si le canvas visé est celui qui est ouvert, la modification passe par sa session (comme une modification de
//! la page : elle entre dans l'historique, ⌘Z l'annule), le canvas est enregistré, et la page relit sa scène
//! (`canvas-external`). Sinon, le fichier est lu, modifié et réécrit. Dans les deux cas, la barre latérale se met
//! à jour (`library-changed`).

use std::sync::MutexGuard;

use nuvora_core::{CanvasDocument, CanvasEdit, EditOutcome, Id};
use nuvora_storage::Library;
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{LibraryState, Workspace};

/// La bibliothèque et le canvas ouvert, verrouillés le temps d'un travail
pub struct Locked<'a> {
    app: &'a AppHandle,
    guard: MutexGuard<'a, Workspace>,
    /// Canvas modifiés pendant le verrou : la page est prévenue à la fin
    touched: Vec<Id>,
    /// La bibliothèque a peut-être changé (canvas créé, étiquettes) : la barre latérale est relue
    library_changed: bool,
}

pub fn lock(app: &AppHandle) -> Result<Locked<'_>, String> {
    let state = app.state::<LibraryState>();
    // Le verrou vit aussi longtemps que l'app (état géré par Tauri)
    let state: &LibraryState = state.inner();
    let guard = state.0.lock().map_err(|_| "bibliothèque indisponible".to_string())?;
    if guard.library.is_none() {
        return Err("la bibliothèque n'est pas encore chargée".into());
    }
    Ok(Locked { app, guard, touched: Vec::new(), library_changed: false })
}

impl Locked<'_> {
    /// La bibliothèque, pour la lire
    pub fn library(&mut self) -> &mut Library {
        self.guard.library.as_mut().expect("bibliothèque chargée (vérifié par `lock`)")
    }

    /// La bibliothèque, pour la modifier : la barre latérale sera relue
    pub fn library_mut(&mut self) -> &mut Library {
        self.library_changed = true;
        self.library()
    }

    /// Document actuel d'un canvas : celui de la session s'il est ouvert, sinon celui du disque
    pub fn document(&mut self, canvas: Id) -> Result<CanvasDocument, String> {
        if let Some(session) = self.guard.canvas.as_ref().filter(|s| s.id() == canvas) {
            return Ok(session.file().document.clone());
        }
        Ok(self.library().read_canvas(canvas)?.document)
    }

    pub fn edit(&mut self, canvas: Id, edits: &[CanvasEdit]) -> Result<Vec<EditOutcome>, String> {
        let Workspace { library, canvas: session } = &mut *self.guard;
        let library = library.as_mut().expect("bibliothèque chargée");
        let outcomes = match session.as_mut().filter(|s| s.id() == canvas) {
            Some(session) => {
                let outcomes: Vec<EditOutcome> = edits.iter().map(|e| session.apply(e, None)).collect();
                session.close_group();
                if outcomes.iter().any(|o| o.changed) {
                    library.save_session(session)?;
                }
                outcomes
            }
            None => library.edit_closed_canvas(canvas, edits)?,
        };
        if !self.touched.contains(&canvas) {
            self.touched.push(canvas);
        }
        self.library_changed = true;
        Ok(outcomes)
    }

    /// Montre un canvas (et une carte) dans la fenêtre principale, mise au premier plan
    pub fn reveal(&mut self, canvas: Id, card: Option<Id>) {
        // Hors du verrou : la fenêtre se manipule depuis le fil principal, qui attend peut-être ce verrou
        let app = self.app.clone();
        std::thread::spawn(move || {
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.show();
                let _ = main.unminimize();
                let _ = main.set_focus();
            }
        });
        let _ = self.app.emit_to(
            "main",
            "reveal-card",
            serde_json::json!({ "canvasID": canvas.to_string(), "cardID": card.map(|c| c.to_string()) }),
        );
    }
}

impl Drop for Locked<'_> {
    /// Verrou rendu : la page relit ce qui a changé
    fn drop(&mut self) {
        for canvas in self.touched.drain(..) {
            let _ = self.app.emit_to("main", "canvas-external", canvas.to_string());
        }
        if self.library_changed {
            let _ = self.app.emit_to("main", "library-changed", ());
        }
    }
}
