//! Panneau de détails (`InspectorView.swift`) : ce que la page ne peut pas tirer de la scène, qui ne
//! contient que ce qui est visible — tâches d'une note, contenu d'un conteneur, liens vers des éléments
//! masqués, conteneur synchronisé qui l'englobe.

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;
use crate::helpers::WebAddress;
use crate::ids::Id;
use crate::library::CanvasEntry;
use crate::markdown::{NoteMarkdown, NoteTask};
use crate::model::{CanvasDocument, CanvasItem, Connection, ItemKind, LinkDirection};

/// Ce que l'on veut voir dans le panneau
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum InspectTarget {
    Item { id: Id },
    Link { id: Id },
}

/// Un élément cité dans le panneau (au bout d'un lien) : de quoi afficher son titre
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct ItemRef {
    pub id: Id,
    pub kind: ItemKind,
    /// Titre court (`None` : la page affiche le nom du type, ou « Sans titre » pour un conteneur)
    pub title: Option<String>,
    /// Pour centrer la vue dessus
    pub frame: Rect,
}

/// Un autre élément relié à celui qu'on regarde
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    #[serde(rename = "linkID")]
    pub link_id: Id,
    pub other: ItemRef,
    pub label: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInspection {
    pub item: CanvasItem,
    pub title: Option<String>,
    /// Tâches d'une note
    pub tasks: Vec<NoteTask>,
    /// Éléments contenus (à toutes les profondeurs), pour un conteneur
    pub content_count: usize,
    /// Conteneur synchronisé : celui de l'élément, ou d'un conteneur qui l'englobe
    #[serde(rename = "sharedID")]
    pub shared_id: Option<Id>,
    /// Canvas où l'élément apparaît (rempli par la bibliothèque : ceux qui partagent son conteneur, sinon
    /// le canvas ouvert)
    pub canvases: Vec<CanvasEntry>,
    /// Au bout d'une flèche qui part de l'élément
    pub children: Vec<Relation>,
    /// À l'origine d'une flèche qui arrive sur l'élément
    pub parents: Vec<Relation>,
    /// Reliés par un trait sans flèche
    pub siblings: Vec<Relation>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct LinkInspection {
    pub link: Connection,
    pub from: Option<ItemRef>,
    pub to: Option<ItemRef>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Inspection {
    Item(Box<ItemInspection>),
    Link(Box<LinkInspection>),
}

impl CanvasItem {
    /// Titre court, pour les listes et le panneau de détails (`displayTitle` en Swift), sans les noms par
    /// défaut, que la page traduit (`None`)
    pub fn display_title(&self) -> Option<String> {
        let non_empty = |s: &str| (!s.is_empty()).then(|| s.to_string());
        match self.kind {
            ItemKind::Note | ItemKind::Text => non_empty(&NoteMarkdown::title(&self.text)),
            ItemKind::Emoji => non_empty(&self.text),
            ItemKind::Container => non_empty(&self.text),
            ItemKind::Link => non_empty(&self.text)
                .or_else(|| self.preview.as_ref().and_then(|p| p.title.clone()).filter(|t| !t.is_empty()))
                .or_else(|| self.url.as_deref().and_then(WebAddress::parse).map(|a| a.display_host())),
            _ => self.original_name.clone().filter(|n| !n.is_empty()),
        }
    }

    fn reference(&self) -> ItemRef {
        ItemRef { id: self.id, kind: self.kind, title: self.display_title(), frame: self.frame }
    }
}

impl CanvasDocument {
    /// Détails d'un élément ou d'un lien (`None` : il n'existe plus)
    pub fn inspect(&self, target: InspectTarget) -> Option<Inspection> {
        match target {
            InspectTarget::Item { id } => self.inspect_item(id).map(|i| Inspection::Item(Box::new(i))),
            InspectTarget::Link { id } => {
                let link = self.connections.iter().find(|c| c.id == id)?.clone();
                let from = self.item(link.from).map(CanvasItem::reference);
                let to = self.item(link.to).map(CanvasItem::reference);
                Some(Inspection::Link(Box::new(LinkInspection { link, from, to })))
            }
        }
    }

    fn inspect_item(&self, id: Id) -> Option<ItemInspection> {
        let item = self.item(id)?;
        let shared_id = item.shared_id.or_else(|| self.ancestors(id).iter().find_map(|&a| self.item(a)?.shared_id));
        let mut inspection = ItemInspection {
            item: item.clone(),
            title: item.display_title(),
            tasks: if matches!(item.kind, ItemKind::Note | ItemKind::Text) { NoteMarkdown::tasks(&item.text) } else { Vec::new() },
            content_count: if item.is_container() { self.descendants(id).len() } else { 0 },
            shared_id,
            canvases: Vec::new(),
            children: Vec::new(),
            parents: Vec::new(),
            siblings: Vec::new(),
        };
        // Un lien à double flèche compte dans les fils et dans les parents
        for link in self.connections.iter().filter(|c| c.from == id || c.to == id) {
            let outgoing = link.from == id;
            let Some(other) = self.item(if outgoing { link.to } else { link.from }) else { continue };
            let relation = Relation { link_id: link.id, other: other.reference(), label: link.label.clone() };
            match (link.direction, outgoing) {
                (LinkDirection::None, _) => inspection.siblings.push(relation),
                (LinkDirection::Both, _) => {
                    inspection.children.push(relation.clone());
                    inspection.parents.push(relation);
                }
                (LinkDirection::Forward, true) | (LinkDirection::Backward, false) => inspection.children.push(relation),
                (LinkDirection::Forward, false) | (LinkDirection::Backward, true) => inspection.parents.push(relation),
            }
        }
        Some(inspection)
    }
}
