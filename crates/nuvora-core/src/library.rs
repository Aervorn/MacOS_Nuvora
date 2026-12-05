//! Bibliothèque : dossiers et canvas (porté de `LibraryIndex.swift`), fichier `library.json`.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

use crate::ids::{Id, Timestamp};
use crate::model::{lenient_opt, ItemColor};

/// Un dossier de la bibliothèque. Les dossiers peuvent s'imbriquer.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolder {
    #[serde(default)]
    pub id: Id,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "parentID", default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<Id>,
    #[serde(default = "yes")]
    pub is_expanded: bool,
}

fn yes() -> bool {
    true
}

impl LibraryFolder {
    pub fn new(name: &str, parent_id: Option<Id>) -> Self {
        LibraryFolder { id: Id::new(), name: name.to_string(), parent_id, is_expanded: true }
    }
}

/// Un canvas de la bibliothèque (son contenu est dans son propre dossier sur le disque).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasEntry {
    #[serde(default)]
    pub id: Id,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "folderID", default, skip_serializing_if = "Option::is_none")]
    pub folder_id: Option<Id>,
    #[serde(default)]
    pub created_at: Timestamp,
    #[serde(default)]
    pub modified_at: Timestamp,
    /// Nombre de cartes, affiché dans la barre latérale (`None` : pas encore compté)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_count: Option<i64>,
    /// Icône : symbole SF (`star`), emoji (`emoji:😀`) ou image personnelle (`file:nom.png`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "lenient_opt")]
    pub color: Option<ItemColor>,
}

impl CanvasEntry {
    pub fn new(name: &str, folder_id: Option<Id>) -> Self {
        let now = Timestamp::now();
        CanvasEntry {
            id: Id::new(),
            name: name.to_string(),
            folder_id,
            created_at: now,
            modified_at: now,
            card_count: None,
            icon: None,
            color: None,
        }
    }
}

/// Fichier `library.json` : l'arborescence des dossiers et la liste des canvas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(optional_fields))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct LibraryIndex {
    #[serde(default = "one")]
    pub version: i64,
    #[serde(default)]
    pub folders: Vec<LibraryFolder>,
    #[serde(default)]
    pub canvases: Vec<CanvasEntry>,
    /// Étiquettes déjà utilisées dans la bibliothèque, avec leur couleur (suggestions, filtre). Une étiquette y
    /// entre la première fois qu'on la pose ; elle y reste, avec sa couleur, si on la retire partout.
    // Absent du JSON quand il est vide : facultatif pour la page
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<LibraryTag>>", optional))]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<LibraryTag>,
    /// Canvas « Boîte de réception » qui reçoit les captures rapides (décembre 2026)
    #[cfg_attr(feature = "ts", ts(optional))]
    #[serde(rename = "inboxID", default, skip_serializing_if = "Option::is_none")]
    pub inbox_id: Option<crate::ids::Id>,
}

/// Une étiquette de la bibliothèque et sa couleur
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct LibraryTag {
    pub name: String,
    pub color: crate::model::ItemColor,
}

fn one() -> i64 {
    1
}

impl Default for LibraryIndex {
    fn default() -> Self {
        LibraryIndex { version: 1, folders: Vec::new(), canvases: Vec::new(), tags: Vec::new(), inbox_id: None }
    }
}

impl LibraryIndex {
    /// Inscrit des étiquettes nouvelles, avec leur couleur d'office (renvoie `true` s'il y en avait)
    pub fn register_tags(&mut self, names: &[String]) -> bool {
        let mut changed = false;
        for name in names.iter().filter_map(|n| crate::helpers::normalize_tag(n)) {
            if !self.tags.iter().any(|t| crate::helpers::same_tag(&t.name, &name)) {
                let color = crate::helpers::tag_color(&name);
                self.tags.push(LibraryTag { name, color });
                changed = true;
            }
        }
        if changed {
            self.tags.sort_by_key(|t| t.name.to_lowercase());
        }
        changed
    }

    /// Change la couleur d'une étiquette (inscrite au besoin)
    pub fn set_tag_color(&mut self, name: &str, color: crate::model::ItemColor) -> bool {
        let Some(name) = crate::helpers::normalize_tag(name) else { return false };
        let added = self.register_tags(std::slice::from_ref(&name));
        match self.tags.iter_mut().find(|t| crate::helpers::same_tag(&t.name, &name)) {
            Some(tag) if tag.color != color => {
                tag.color = color;
                true
            }
            _ => added,
        }
    }

    pub fn folder(&self, id: Id) -> Option<&LibraryFolder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn canvas(&self, id: Id) -> Option<&CanvasEntry> {
        self.canvases.iter().find(|c| c.id == id)
    }

    /// Sous-dossiers directs, triés par nom (`None` : la racine)
    pub fn subfolders(&self, parent: Option<Id>) -> Vec<&LibraryFolder> {
        let mut result: Vec<&LibraryFolder> = self.folders.iter().filter(|f| f.parent_id == parent).collect();
        result.sort_by(|a, b| standard_compare(&a.name, &b.name));
        result
    }

    /// Canvas d'un dossier, triés par nom (`None` : la racine)
    pub fn canvases_in(&self, folder: Option<Id>) -> Vec<&CanvasEntry> {
        let mut result: Vec<&CanvasEntry> = self.canvases.iter().filter(|c| c.folder_id == folder).collect();
        result.sort_by(|a, b| standard_compare(&a.name, &b.name));
        result
    }

    /// Le dossier et tous ses sous-dossiers
    pub fn folder_tree(&self, id: Id) -> HashSet<Id> {
        let mut result = HashSet::from([id]);
        let mut queue = vec![id];
        while let Some(current) = queue.pop() {
            for sub in &self.folders {
                if sub.parent_id == Some(current) && result.insert(sub.id) {
                    queue.push(sub.id);
                }
            }
        }
        result
    }

    /// Un dossier peut aller dans `parent` s'il n'en est pas un ancêtre (pas de boucle).
    pub fn can_move(&self, folder: Id, parent: Option<Id>) -> bool {
        match parent {
            None => true,
            Some(parent) => !self.folder_tree(folder).contains(&parent),
        }
    }

    /// Chemin d'un dossier, de la racine jusqu'à lui (« Projets › Maison »)
    pub fn path(&self, folder_id: Option<Id>) -> Vec<&LibraryFolder> {
        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut current = folder_id;
        while let Some(id) = current {
            let Some(folder) = self.folder(id) else { break };
            if !seen.insert(id) {
                break;
            }
            result.insert(0, folder);
            current = folder.parent_id;
        }
        result
    }

    /// Nom libre de la forme « Base », « Base 2 », « Base 3 »… parmi des noms existants
    pub fn unique_name(base: &str, names: &[&str]) -> String {
        let taken: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
        if !taken.contains(&base.to_lowercase()) {
            return base.to_string();
        }
        let mut n = 2;
        while taken.contains(&format!("{base} {n}").to_lowercase()) {
            n += 1;
        }
        format!("{base} {n}")
    }
}

/// Clé de comparaison : minuscules, sans accents (comme le Finder)
fn fold(s: &str) -> Vec<char> {
    s.nfd().filter(|c| !('\u{0300}'..='\u{036F}').contains(c)).flat_map(char::to_lowercase).collect()
}

/// Équivalent de `localizedStandardContains` : le texte contient-il la recherche, sans tenir compte de la
/// casse ni des accents ?
pub fn standard_contains(text: &str, query: &str) -> bool {
    let (haystack, needle) = (fold(text), fold(query));
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle.as_slice())
}

/// Équivalent de `localizedStandardCompare` : sans tenir compte de la casse ni des accents, les nombres
/// comparés par leur valeur (« b2 » avant « b10 »).
pub fn standard_compare(a: &str, b: &str) -> Ordering {
    let (x, y) = (fold(a), fold(b));
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let si = i;
            while i < x.len() && x[i].is_ascii_digit() {
                i += 1;
            }
            let sj = j;
            while j < y.len() && y[j].is_ascii_digit() {
                j += 1;
            }
            let nx: String = x[si..i].iter().collect::<String>().trim_start_matches('0').to_string();
            let ny: String = y[sj..j].iter().collect::<String>().trim_start_matches('0').to_string();
            let order = nx.len().cmp(&ny.len()).then_with(|| nx.cmp(&ny));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = x[i].cmp(&y[j]);
            if order != Ordering::Equal {
                return order;
            }
            i += 1;
            j += 1;
        }
    }
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| a.cmp(b))
}
