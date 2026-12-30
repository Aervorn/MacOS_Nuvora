//! La bibliothèque : dossiers et canvas (porté de `LibraryStore.swift`).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use nuvora_core::library::{standard_compare, standard_contains};
use nuvora_core::{json, CanvasDocument, CanvasEntry, CanvasFile, Id, ItemColor, LibraryFolder, LibraryIndex, SharedContent, Timestamp};
use serde::{Deserialize, Serialize};

use crate::fsutil::{copy_atomic, copy_dir, move_to_trash, write_atomic};
use crate::{shared, welcome, Result};

/// Langue des textes créés par l'app (noms par défaut, canvas d'accueil)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

impl Language {
    pub(crate) fn pick(self, fr: &'static str, en: &'static str) -> &'static str {
        match self {
            Language::Fr => fr,
            Language::En => en,
        }
    }
}

/// Ce qui s'est passé au chargement, pour l'annoncer dans l'app
#[derive(Clone, Debug, Default, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoadReport {
    /// `library.json` ne se lisait pas : il est gardé sous ce nom (dans le dossier des données)
    pub set_aside: Option<String>,
    /// Nombre de canvas retrouvés sur le disque pour reconstruire la bibliothèque (0 si `set_aside` est vide)
    pub rebuilt_canvases: usize,
    /// Canvas retirés de la liste parce que leur dossier a disparu
    pub missing_canvases: Vec<String>,
    /// Bibliothèque vide : le canvas « Bienvenue » a été créé
    pub welcome_created: bool,
}

/// Un conteneur d'un canvas, pour la liste « Conteneurs » de la barre latérale
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ContainerRef {
    pub id: Id,
    #[serde(rename = "canvasID")]
    pub canvas_id: Id,
    pub canvas_name: String,
    pub title: String,
    /// Nombre d'éléments contenus (à toutes les profondeurs)
    pub count: usize,
    /// Identifiant commun quand le conteneur est synchronisé entre plusieurs canvas
    #[serde(rename = "sharedID")]
    pub shared_id: Option<Id>,
    /// Nombre de canvas où il apparaît
    pub canvas_count: usize,
}

/// Images acceptées comme icône de canvas (celles que WebKit affiche)
pub const ICON_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "heic", "svg"];

/// Contenu prêt à être inséré dans le canvas ouvert (voir `Library::prepare_container_insert`)
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ContainerInsert {
    pub content: SharedContent,
    /// `None` : copie indépendante
    #[serde(rename = "sharedID")]
    pub shared_id: Option<Id>,
    pub stamp: Option<String>,
}

#[derive(Clone)]
struct Summary {
    stamp: Timestamp,
    text: String,
    containers: Vec<(Id, String, usize, Option<Id>)>,
    cards: Vec<TimelineCard>,
}

/// Une carte dans la vue chronologique (décembre 2026) : toutes les cartes de tous les canvas, par date
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TimelineCard {
    #[serde(rename = "canvasID")]
    pub canvas_id: Id,
    pub id: Id,
    pub kind: nuvora_core::ItemKind,
    /// Titre court (`None` : le nom du type, traduit par la page)
    pub title: Option<String>,
    /// Début du texte, sans le titre (notes, textes libres, transcriptions, adresses)
    pub excerpt: String,
    pub tags: Vec<String>,
    pub color: ItemColor,
    pub created_at: Timestamp,
    /// Image à montrer en miniature (fichier d'`assets/` du canvas)
    pub image: Option<String>,
}

/// Extrait lisible : les lignes après la première, sans marques Markdown, coupées à 180 caractères
fn excerpt(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            l.trim()
                .trim_start_matches('#')
                .trim_start_matches("- [ ] ")
                .trim_start_matches("- [x] ")
                .trim_start_matches("- ")
                .trim_start_matches("> ")
                .replace("**", "")
                .replace('`', "")
                .trim()
                .to_string()
        })
        .filter(|l| !l.is_empty())
        .skip(1)
        .collect();
    let joined = lines.join(" · ");
    if joined.chars().count() > 180 {
        format!("{}…", joined.chars().take(179).collect::<String>().trim_end())
    } else {
        joined
    }
}

fn timeline_card(canvas_id: Id, item: &nuvora_core::CanvasItem) -> TimelineCard {
    use nuvora_core::ItemKind;
    let excerpt = match item.kind {
        ItemKind::Note | ItemKind::Text => excerpt(&item.text),
        // Le titre est le nom de la note : la transcription se lit depuis sa première ligne
        ItemKind::Voice => item.transcript.as_deref().map(|t| excerpt(&format!("—\n{t}"))).unwrap_or_default(),
        ItemKind::Link => item.url.clone().unwrap_or_default(),
        _ => String::new(),
    };
    let image = match item.kind {
        ItemKind::Image => item.asset.clone(),
        ItemKind::Link => item.preview.as_ref().and_then(|p| p.image_asset.clone()),
        _ => None,
    };
    TimelineCard {
        canvas_id,
        id: item.id,
        kind: item.kind,
        title: item.display_title(),
        excerpt,
        tags: item.tags.clone(),
        color: item.color,
        created_at: item.created_at,
        image,
    }
}

/// La bibliothèque ouverte. Un seul objet par dossier de données.
pub struct Library {
    root: PathBuf,
    pub(crate) index: LibraryIndex,
    pub(crate) language: Language,
    summaries: HashMap<Id, Summary>,
}

impl Library {
    // ── Chemins ──────────────────────────────────────────────────────────────

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn index_path(&self) -> PathBuf {
        self.root.join("library.json")
    }
    pub fn canvases_dir(&self) -> PathBuf {
        self.root.join("Canvases")
    }
    pub fn canvas_dir(&self, id: Id) -> PathBuf {
        self.canvases_dir().join(id.to_string())
    }
    pub fn canvas_file(&self, id: Id) -> PathBuf {
        self.canvas_dir(id).join("canvas.json")
    }
    pub fn assets_dir(&self, id: Id) -> PathBuf {
        self.canvas_dir(id).join("assets")
    }
    pub fn shared_dir(&self) -> PathBuf {
        self.root.join("Shared")
    }
    pub fn icons_dir(&self) -> PathBuf {
        self.root.join("Icons")
    }

    // ── Lecture et écriture ──────────────────────────────────────────────────

    /// Ouvre la bibliothèque d'un dossier de données (créé s'il n'existe pas).
    pub fn open(root: impl Into<PathBuf>, language: Language) -> Result<(Library, LoadReport)> {
        let root = root.into();
        let mut library = Library { root, index: LibraryIndex::default(), language, summaries: HashMap::new() };
        fs::create_dir_all(library.canvases_dir()).map_err(|e| format!("{} : {e}", library.root.display()))?;
        let mut report = LoadReport::default();

        let index_path = library.index_path();
        match fs::read(&index_path) {
            Ok(data) => match json::from_slice::<LibraryIndex>(&data) {
                Ok(index) => library.index = index,
                Err(_) => {
                    // Fichier illisible : une copie est mise de côté, puis la bibliothèque est reconstruite à partir
                    // des canvas du disque. L'original reste en place jusqu'à ce que le nouveau le remplace d'un
                    // coup : un arrêt entre les deux ne perd rien
                    let name = format!("library-{}.json", Timestamp::now().datetime().timestamp());
                    copy_atomic(&index_path, &library.root.join(&name))
                        .map_err(|e| format!("library.json illisible et impossible à mettre de côté : {e}"))?;
                    report.set_aside = Some(name);
                    library.rebuild_index(&data);
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{} : {e}", index_path.display())),
        }

        // Canvas dont le dossier a disparu : retirés de la liste
        let (kept, missing): (Vec<CanvasEntry>, Vec<CanvasEntry>) =
            std::mem::take(&mut library.index.canvases).into_iter().partition(|c| library.canvas_file(c.id).exists());
        library.index.canvases = kept;
        report.missing_canvases = missing.into_iter().map(|c| c.name).collect();
        if report.set_aside.is_some() {
            report.rebuilt_canvases = library.index.canvases.len();
            library.save_index()?;
        }

        if library.index.canvases.is_empty() && library.index.folders.is_empty() {
            let doc = welcome::document(language);
            library.create_canvas(Some(language.pick("Bienvenue", "Welcome").to_string()), None, doc)?;
            report.welcome_created = true;
        }
        // Langue changée depuis la dernière fois ; un nom resté dans l'autre langue n'empêche pas d'ouvrir
        let _ = library.translate_inbox();
        Ok((library, report))
    }

    pub fn index(&self) -> &LibraryIndex {
        &self.index
    }

    pub fn set_language(&mut self, language: Language) -> Result<()> {
        self.language = language;
        self.translate_inbox()
    }

    pub(crate) fn save_index(&self) -> Result<()> {
        let data = json::to_vec(&self.index).map_err(|e| e.to_string())?;
        write_atomic(&self.index_path(), &data)
    }

    fn canvas_mut(&mut self, id: Id) -> Result<&mut CanvasEntry> {
        self.index.canvases.iter_mut().find(|c| c.id == id).ok_or_else(|| "canvas introuvable".to_string())
    }

    fn folder_mut(&mut self, id: Id) -> Result<&mut LibraryFolder> {
        self.index.folders.iter_mut().find(|f| f.id == id).ok_or_else(|| "dossier introuvable".to_string())
    }

    /// Le canvas a été modifié : date et nombre de cartes à jour dans la bibliothèque.
    pub(crate) fn touch(&mut self, id: Id, card_count: i64) -> Result<CanvasEntry> {
        let entry = self.canvas_mut(id)?;
        entry.modified_at = Timestamp::now();
        entry.card_count = Some(card_count);
        let entry = entry.clone();
        self.summaries.remove(&id);
        self.save_index()?;
        Ok(entry)
    }

    // ── Canvas ───────────────────────────────────────────────────────────────

    /// Crée un canvas (nom unique dans son dossier). Renvoie son entrée.
    pub fn create_canvas(&mut self, name: Option<String>, folder: Option<Id>, document: CanvasDocument) -> Result<CanvasEntry> {
        let base = name.unwrap_or_else(|| self.language.pick("Nouveau canvas", "New Canvas").to_string());
        let unique = self.unique_canvas_name(&base, folder);
        let mut entry = CanvasEntry::new(&unique, folder);
        entry.card_count = Some(document.card_count() as i64);
        fs::create_dir_all(self.assets_dir(entry.id)).map_err(|e| e.to_string())?;
        let data = json::to_vec(&CanvasFile::new(document, None)).map_err(|e| e.to_string())?;
        write_atomic(&self.canvas_file(entry.id), &data)?;
        self.index.canvases.push(entry.clone());
        if let Some(folder) = folder {
            self.set_folder_expanded_quiet(folder, true);
        }
        self.save_index()?;
        Ok(entry)
    }

    pub(crate) fn unique_canvas_name(&self, base: &str, folder: Option<Id>) -> String {
        let names: Vec<&str> = self.index.canvases_in(folder).iter().map(|c| c.name.as_str()).collect();
        LibraryIndex::unique_name(base, &names)
    }

    pub fn rename_canvas(&mut self, id: Id, name: &str) -> Result<()> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.canvas_mut(id)?.name = trimmed.to_string();
        self.save_index()
    }

    pub fn move_canvas(&mut self, id: Id, folder: Option<Id>) -> Result<()> {
        let entry = self.canvas_mut(id)?;
        if entry.folder_id == folder {
            return Ok(());
        }
        entry.folder_id = folder;
        if let Some(folder) = folder {
            self.set_folder_expanded_quiet(folder, true);
        }
        self.save_index()
    }

    /// Copie le dossier entier du canvas (fichiers compris) sous un nouvel identifiant.
    /// Le canvas ouvert doit avoir été enregistré avant.
    pub fn duplicate_canvas(&mut self, id: Id) -> Result<CanvasEntry> {
        let entry = self.index.canvas(id).cloned().ok_or("canvas introuvable")?;
        let base = match self.language {
            Language::Fr => format!("{} (copie)", entry.name),
            Language::En => format!("{} (copy)", entry.name),
        };
        let mut copy = CanvasEntry::new(&self.unique_canvas_name(&base, entry.folder_id), entry.folder_id);
        copy.card_count = entry.card_count;
        copy_dir(&self.canvas_dir(id), &self.canvas_dir(copy.id))?;
        self.index.canvases.push(copy.clone());
        self.save_index()?;
        Ok(copy)
    }

    /// Met le canvas à la corbeille de macOS (récupérable depuis le Finder).
    pub fn delete_canvas(&mut self, id: Id) -> Result<()> {
        move_to_trash(&self.canvas_dir(id))?;
        self.index.canvases.retain(|c| c.id != id);
        self.summaries.remove(&id);
        self.save_index()
    }

    pub fn set_canvas_icon(&mut self, id: Id, icon: Option<String>) -> Result<()> {
        self.canvas_mut(id)?.icon = icon;
        self.save_index()
    }

    pub fn set_canvas_color(&mut self, id: Id, color: Option<ItemColor>) -> Result<()> {
        self.canvas_mut(id)?.color = color;
        self.save_index()
    }

    /// Image choisie comme icône d'un canvas (`IconStore.importImage` en Swift) : copiée dans `Icons/` sous un
    /// nouveau nom, puis donnée au canvas (`file:<nom>`). Renvoie le nom.
    pub fn import_canvas_icon(&mut self, id: Id, source: &Path) -> Result<String> {
        self.canvas_mut(id)?;
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "png".into());
        if !ICON_EXTENSIONS.contains(&ext.as_str()) {
            return Err(format!("« {ext} » : choisis une image PNG, JPEG, GIF, WebP, HEIC ou SVG."));
        }
        let data = fs::read(source).map_err(|e| format!("{} : {e}", source.display()))?;
        let name = format!("{}.{ext}", Id::new());
        write_atomic(&self.icons_dir().join(&name), &data)?;
        self.set_canvas_icon(id, Some(format!("file:{name}")))?;
        Ok(name)
    }

    /// Chemin d'une image d'icône (`None` : nom qui sortirait du dossier `Icons/`, ou fichier absent)
    pub fn icon_path(&self, name: &str) -> Option<PathBuf> {
        let plain = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\']);
        let path = self.icons_dir().join(name);
        (plain && path.is_file()).then_some(path)
    }

    // ── Dossiers ─────────────────────────────────────────────────────────────

    pub fn create_folder(&mut self, name: Option<String>, parent: Option<Id>) -> Result<LibraryFolder> {
        let base = name.unwrap_or_else(|| self.language.pick("Nouveau dossier", "New Folder").to_string());
        let names: Vec<&str> = self.index.subfolders(parent).iter().map(|f| f.name.as_str()).collect();
        let folder = LibraryFolder::new(&LibraryIndex::unique_name(&base, &names), parent);
        self.index.folders.push(folder.clone());
        if let Some(parent) = parent {
            self.set_folder_expanded_quiet(parent, true);
        }
        self.save_index()?;
        Ok(folder)
    }

    pub fn rename_folder(&mut self, id: Id, name: &str) -> Result<()> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.folder_mut(id)?.name = trimmed.to_string();
        self.save_index()
    }

    /// Déplace un dossier. Refusé s'il irait dans lui-même ou un de ses sous-dossiers.
    pub fn move_folder(&mut self, id: Id, parent: Option<Id>) -> Result<()> {
        if Some(id) == parent || !self.index.can_move(id, parent) {
            return Err("un dossier ne peut pas aller dans lui-même".into());
        }
        let folder = self.folder_mut(id)?;
        if folder.parent_id == parent {
            return Ok(());
        }
        folder.parent_id = parent;
        if let Some(parent) = parent {
            self.set_folder_expanded_quiet(parent, true);
        }
        self.save_index()
    }

    /// Inscrit des étiquettes dans la bibliothèque (suggestions, couleurs), enregistré s'il y en avait de nouvelles
    pub fn register_tags(&mut self, names: &[String]) -> Result<()> {
        if self.index.register_tags(names) {
            self.save_index()?;
        }
        Ok(())
    }

    /// Couleur d'une étiquette, pour toute la bibliothèque
    pub fn set_tag_color(&mut self, name: &str, color: nuvora_core::ItemColor) -> Result<()> {
        if self.index.set_tag_color(name, color) {
            self.save_index()?;
        }
        Ok(())
    }

    pub fn set_folder_expanded(&mut self, id: Id, expanded: bool) -> Result<()> {
        if self.set_folder_expanded_quiet(id, expanded) {
            self.save_index()?;
        }
        Ok(())
    }

    fn set_folder_expanded_quiet(&mut self, id: Id, expanded: bool) -> bool {
        match self.index.folders.iter_mut().find(|f| f.id == id) {
            Some(f) if f.is_expanded != expanded => {
                f.is_expanded = expanded;
                true
            }
            _ => false,
        }
    }

    /// Nombre de canvas dans un dossier et ses sous-dossiers
    pub fn canvas_count_in_tree(&self, id: Id) -> usize {
        let tree = self.index.folder_tree(id);
        self.index.canvases.iter().filter(|c| c.folder_id.is_some_and(|f| tree.contains(&f))).count()
    }

    /// Supprime un dossier, ses sous-dossiers et leurs canvas (mis à la corbeille).
    pub fn delete_folder(&mut self, id: Id) -> Result<()> {
        let tree = self.index.folder_tree(id);
        let doomed: Vec<Id> =
            self.index.canvases.iter().filter(|c| c.folder_id.is_some_and(|f| tree.contains(&f))).map(|c| c.id).collect();
        for canvas in doomed {
            self.delete_canvas(canvas)?;
        }
        self.index.folders.retain(|f| !tree.contains(&f.id));
        self.save_index()
    }

    // ── Recherche et conteneurs ──────────────────────────────────────────────

    /// Résumé d'un canvas, gardé tant que sa date de modification ne change pas.
    /// Le canvas ouvert est relu depuis le disque : l'enregistrement continu (600 ms) le tient à jour.
    fn summary(&mut self, entry: &CanvasEntry) -> Summary {
        if let Some(hit) = self.summaries.get(&entry.id).filter(|s| s.stamp == entry.modified_at) {
            return hit.clone();
        }
        let mut result = Summary { stamp: entry.modified_at, text: String::new(), containers: Vec::new(), cards: Vec::new() };
        if let Some(file) = fs::read(self.canvas_file(entry.id)).ok().and_then(|d| json::from_slice::<CanvasFile>(&d).ok()) {
            let doc = &file.document;
            result.text = doc.search_text();
            result.cards = doc.items.iter().filter(|i| !i.is_container() && !i.is_highlight()).map(|i| timeline_card(entry.id, i)).collect();
            result.containers = doc
                .items
                .iter()
                .filter(|i| i.is_container())
                .map(|i| (i.id, i.text.clone(), doc.descendants(i.id).len(), i.shared_id))
                .collect();
        }
        self.summaries.insert(entry.id, result.clone());
        result
    }

    /// Canvas dont le nom ou le contenu (notes, transcriptions, noms de fichiers, liens, libellés) contient le
    /// texte, sans tenir compte de la casse ni des accents. Triés par nom.
    pub fn search(&mut self, query: &str) -> Vec<CanvasEntry> {
        let text = query.trim();
        if text.is_empty() {
            return Vec::new();
        }
        let entries = self.index.canvases.clone();
        let mut result: Vec<CanvasEntry> = entries
            .into_iter()
            .filter(|e| standard_contains(&e.name, text) || standard_contains(&self.summary(e).text, text))
            .collect();
        result.sort_by(|a, b| standard_compare(&a.name, &b.name));
        result
    }

    /// Toutes les cartes de tous les canvas, des plus récentes aux plus anciennes (vue chronologique)
    pub fn timeline(&mut self) -> Vec<TimelineCard> {
        let entries = self.index.canvases.clone();
        let mut cards: Vec<TimelineCard> = entries.iter().flat_map(|e| self.summary(e).cards).collect();
        cards.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
        cards
    }

    /// Tous les conteneurs de tous les canvas, triés par titre. Un conteneur synchronisé n'apparaît qu'une
    /// fois, avec le nombre de canvas qui le montrent ; le canvas `selected` passe en premier.
    pub fn all_containers(&mut self, selected: Option<Id>) -> Vec<ContainerRef> {
        let mut entries: Vec<CanvasEntry> = self.index.canvases.iter().filter(|c| Some(c.id) == selected).cloned().collect();
        entries.extend(self.index.canvases.iter().filter(|c| Some(c.id) != selected).cloned());
        let mut result: Vec<ContainerRef> = Vec::new();
        let mut shared_position: HashMap<Id, usize> = HashMap::new();
        for entry in entries {
            for (id, title, count, shared_id) in self.summary(&entry).containers {
                if let Some(position) = shared_id.and_then(|s| shared_position.get(&s)) {
                    result[*position].canvas_count += 1;
                    continue;
                }
                if let Some(s) = shared_id {
                    shared_position.insert(s, result.len());
                }
                result.push(ContainerRef {
                    id,
                    canvas_id: entry.id,
                    canvas_name: entry.name.clone(),
                    title,
                    count,
                    shared_id,
                    canvas_count: 1,
                });
            }
        }
        result.sort_by(|a, b| standard_compare(&a.title, &b.title));
        result
    }

    /// Canvas qui montrent un conteneur synchronisé
    pub fn canvases_sharing(&mut self, shared_id: Id) -> Vec<CanvasEntry> {
        let entries = self.index.canvases.clone();
        let mut result: Vec<CanvasEntry> = entries
            .into_iter()
            .filter(|e| self.summary(e).containers.iter().any(|c| c.3 == Some(shared_id)))
            .collect();
        result.sort_by(|a, b| standard_compare(&a.name, &b.name));
        result
    }

    /// Prépare l'ajout d'un conteneur d'un **autre** canvas au canvas `target` : synchronisé avec l'original
    /// (`linked`) ou copie indépendante. Copie les fichiers nécessaires dans `target`.
    ///
    /// Si l'original n'était pas encore partagé, il le devient : son canvas reçoit un `sharedID`, et le contenu
    /// est publié dans `Shared/`. S'il l'était, la version publiée fait foi.
    /// L'interface doit avoir enregistré les deux canvas avant, puis insérer le résultat (`perform`).
    pub fn prepare_container_insert(&mut self, source_canvas: Id, container: Id, target: Id, linked: bool) -> Result<ContainerInsert> {
        let source_path = self.canvas_file(source_canvas);
        let source_assets = self.assets_dir(source_canvas);
        let target_assets = self.assets_dir(target);
        let data = fs::read(&source_path).map_err(|e| e.to_string())?;
        let mut file: CanvasFile = json::from_slice(&data).map_err(|e| e.to_string())?;
        let i = file.document.index_of(container).ok_or("conteneur introuvable")?;
        let mut content = file.document.shared_content(container).ok_or("ce n'est pas un conteneur")?;

        if !linked {
            let copy = content.detached_copy();
            shared::copy_assets(&copy.referenced_assets(), &source_assets, &target_assets);
            return Ok(ContainerInsert { content: copy, shared_id: None, stamp: None });
        }

        let shared_dir = self.shared_dir();
        let shared_id = file.document.items[i].shared_id.unwrap_or_default();
        let stamp = match shared::read(&shared_dir, shared_id) {
            Some(published) => {
                content = published.content;
                published.stamp
            }
            None => shared::write(&shared_dir, shared_id, &content)?,
        };
        shared::copy_assets(&content.referenced_assets(), &source_assets, &shared::assets_dir(&shared_dir));
        if file.document.items[i].shared_id.is_none() {
            file.document.items[i].shared_id = Some(shared_id);
            file.document.items[i].shared_stamp = Some(stamp.clone());
            let data = json::to_vec(&file).map_err(|e| e.to_string())?;
            write_atomic(&source_path, &data)?;
            self.summaries.remove(&source_canvas);
        }
        shared::copy_assets(&content.referenced_assets(), &shared::assets_dir(&shared_dir), &target_assets);
        Ok(ContainerInsert { content, shared_id: Some(shared_id), stamp: Some(stamp) })
    }
}
