//! Annuler / rétablir (porté de `perform` / `registerUndo` de `CanvasStore.swift`) : un instantané complet
//! du document avant chaque modification, comme l'`UndoManager` de la version Swift.
//!
//! Un geste continu (la saisie d'un texte, par exemple) ne doit donner qu'une entrée : ses modifications
//! portent le même `group`, et seule la première garde son instantané. Si le geste ramène le document à
//! son état d'avant (note neuve laissée vide), l'entrée disparaît.

use serde::Serialize;

use crate::edit::CanvasEdit;
use crate::model::CanvasDocument;

/// Nombre d'entrées gardées (un canvas de 500 éléments fait environ 200 Ko : 20 Mo au plus)
pub const HISTORY_LIMIT: usize = 100;

#[derive(Clone, Debug)]
struct Entry {
    /// Nature de la modification (`CanvasEdit::kind`), pour les menus « Annuler Déplacer »
    kind: String,
    before: CanvasDocument,
    group: Option<String>,
}

/// Ce que la page affiche de l'historique
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryState {
    /// Modification que ⌘Z annulerait (`None` : rien à annuler)
    pub undo: Option<String>,
    /// Modification que ⇧⌘Z rétablirait
    pub redo: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}

impl History {
    /// Inscrit une modification déjà faite : `before` est le document d'avant, `after` celui d'après.
    pub fn record(&mut self, kind: &str, before: CanvasDocument, after: &CanvasDocument, group: Option<&str>) {
        if let (Some(g), Some(last)) = (group, self.undo.last()) {
            if self.redo.is_empty() && last.group.as_deref() == Some(g) {
                // Même geste : on garde l'instantané du début ; revenu au point de départ, plus rien à annuler
                if &last.before == after {
                    self.undo.pop();
                }
                return;
            }
        }
        if &before == after {
            return;
        }
        self.undo.push(Entry { kind: kind.to_string(), before, group: group.map(str::to_string) });
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Annule : rend le document d'avant la dernière modification, et la nature de celle-ci.
    pub fn undo(&mut self, current: &CanvasDocument) -> Option<(CanvasDocument, String)> {
        let entry = self.undo.pop()?;
        self.redo.push(Entry { kind: entry.kind.clone(), before: current.clone(), group: None });
        Some((entry.before, entry.kind))
    }

    /// Rétablit la dernière modification annulée.
    pub fn redo(&mut self, current: &CanvasDocument) -> Option<(CanvasDocument, String)> {
        let entry = self.redo.pop()?;
        self.undo.push(Entry { kind: entry.kind.clone(), before: current.clone(), group: None });
        Some((entry.before, entry.kind))
    }

    /// Information arrivée après coup (transcription, aperçu d'un lien, forme d'onde, durée) : reportée dans les
    /// instantanés, pour qu'annuler une autre modification ne la fasse pas disparaître.
    pub fn apply_silent(&mut self, edit: &CanvasEdit) {
        for entry in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            entry.before.apply(edit);
        }
    }

    /// Termine le geste en cours : la prochaine modification du même groupe ouvrira une nouvelle entrée.
    pub fn close_group(&mut self) {
        if let Some(last) = self.undo.last_mut() {
            last.group = None;
        }
    }

    pub fn state(&self) -> HistoryState {
        HistoryState {
            undo: self.undo.last().map(|e| e.kind.clone()),
            redo: self.redo.last().map(|e| e.kind.clone()),
        }
    }
}
