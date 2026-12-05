//! Réglages de l'app (porté de `Prefs` / `AppSettings.swift`, étape 5d).
//!
//! La version Swift les gardait dans `UserDefaults` ; la version Tauri les écrit dans `settings.json`, à la
//! racine du dossier des données. Au premier lancement, ils sont repris des préférences de la version Swift
//! (`~/Library/Preferences/io.github.aervorn.nuvora.plist`, lu sans être modifié).
//!
//! Lecture tolérante : une valeur absente ou inconnue reprend sa valeur par défaut sans toucher aux autres
//! (une faute de frappe dans le fichier ne remet pas tous les réglages à zéro).

use std::fs;
use std::path::{Path, PathBuf};

use nuvora_core::{Id, ItemColor, LinkDirection, LinkStyle};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::fsutil::write_atomic;
use crate::Result;

/// Apparence : celle de macOS, ou forcée en clair / sombre
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

/// Thème de couleur : la teinte des boutons et de la sélection (`AppTheme`)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Couleur d'accentuation de macOS
    #[default]
    System,
    Aurora,
    Ocean,
    Forest,
    Sunset,
    Rose,
    Graphite,
}

/// Langue de l'interface : celle du Mac, ou forcée
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    #[default]
    System,
    Fr,
    En,
}

/// Fond du canvas
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum GridStyle {
    #[default]
    Dots,
    Lines,
    Plain,
}

/// App qui montre les fichiers : détectée, le Finder, ou une app choisie (`fileManagerPath`)
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum FileManagerMode {
    #[default]
    Auto,
    Finder,
    Custom,
}

/// Enregistrement automatique en continu (`Prefs.autosaveContinuous`)
pub const AUTOSAVE_CONTINUOUS: i32 = 0;
/// Enregistrement automatique désactivé (`Prefs.autosaveOff`)
pub const AUTOSAVE_OFF: i32 = -1;
/// Choix proposés : en continu, toutes les 1, 2, 5, 10, 15 ou 30 minutes, désactivé
pub const AUTOSAVE_CHOICES: [i32; 8] = [AUTOSAVE_CONTINUOUS, 1, 2, 5, 10, 15, 30, AUTOSAVE_OFF];

/// Tous les réglages. Chaque champ se lit seul (`lenient`) : une valeur illisible prend sa valeur par défaut.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "lenient")]
    pub appearance: Appearance,
    #[serde(deserialize_with = "lenient")]
    pub theme: Theme,
    #[serde(deserialize_with = "lenient")]
    pub language: LanguageChoice,
    /// Famille de police de l'interface (vide : celle de macOS)
    #[serde(deserialize_with = "lenient")]
    pub ui_font: String,
    /// Famille de police du canvas : notes, titres des conteneurs, libellés des liens (vide : celle de macOS)
    #[serde(deserialize_with = "lenient")]
    pub canvas_font: String,
    #[serde(deserialize_with = "lenient")]
    pub file_manager: FileManagerMode,
    /// App choisie pour montrer les fichiers (`.app`), avec `FileManagerMode::Custom`
    #[serde(deserialize_with = "lenient")]
    pub file_manager_path: String,

    /// 0 : en continu ; -1 : désactivé ; sinon un intervalle en minutes
    #[serde(deserialize_with = "lenient_autosave")]
    pub autosave_minutes: i32,
    #[serde(deserialize_with = "lenient")]
    pub grid_style: GridStyle,
    #[serde(deserialize_with = "lenient")]
    pub snap_to_grid: bool,
    /// Repères d'alignement sur les éléments voisins pendant un déplacement (décembre 2026)
    #[serde(deserialize_with = "lenient_true")]
    pub alignment_guides: bool,
    #[serde(deserialize_with = "lenient_true")]
    pub show_minimap: bool,
    /// Sens, trait et couleur des prochains liens
    #[serde(deserialize_with = "lenient")]
    pub link_direction: LinkDirection,
    #[serde(deserialize_with = "lenient")]
    pub link_style: LinkStyle,
    #[serde(deserialize_with = "lenient")]
    pub link_color: ItemColor,

    #[serde(deserialize_with = "lenient")]
    pub show_inspector: bool,
    #[serde(deserialize_with = "lenient_true")]
    pub show_containers: bool,
    #[serde(deserialize_with = "lenient")]
    pub sidebar_collapsed: bool,
    #[serde(deserialize_with = "lenient", rename = "lastCanvas")]
    pub last_canvas: Option<Id>,

    #[serde(deserialize_with = "lenient_true")]
    pub auto_transcribe: bool,
    /// `system`, ou une langue (`fr-FR`, `en-US`, `en-GB`)
    #[serde(deserialize_with = "lenient_system")]
    pub transcription_locale: String,
    #[serde(deserialize_with = "lenient_true")]
    pub fetch_link_previews: bool,

    /// Recherche des mises à jour au lancement (étape 8 ; Sparkle : `SUEnableAutomaticChecks`)
    #[serde(deserialize_with = "lenient_true")]
    pub check_for_updates: bool,

    /// Capture rapide depuis n'importe quelle app : ⌃⌥⌘N (idée), ⌃⌥⌘S (onglet du navigateur) (décembre 2026)
    #[serde(deserialize_with = "lenient_true")]
    pub global_capture: bool,
    /// Boîte de réception toujours en haut de la barre latérale, même vide (créée au lancement)
    #[serde(deserialize_with = "lenient_true")]
    pub always_show_inbox: bool,
    /// Raccourcis de capture, au format de `tauri-plugin-global-shortcut` (`control+alt+super+KeyN`)
    #[serde(deserialize_with = "lenient_idea_shortcut")]
    pub capture_idea_shortcut: String,
    #[serde(deserialize_with = "lenient_tab_shortcut")]
    pub capture_tab_shortcut: String,
    /// Serveur MCP sur 127.0.0.1 pour Claude Desktop, Claude Code… (décembre 2026)
    #[serde(deserialize_with = "lenient")]
    pub mcp_enabled: bool,
    /// Jeton que les apps MCP envoient (`Authorization: Bearer …`) ; créé par la page à l'activation
    #[serde(deserialize_with = "lenient")]
    pub mcp_token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            appearance: Appearance::System,
            theme: Theme::System,
            language: LanguageChoice::System,
            ui_font: String::new(),
            canvas_font: String::new(),
            file_manager: FileManagerMode::Auto,
            file_manager_path: String::new(),
            autosave_minutes: AUTOSAVE_CONTINUOUS,
            grid_style: GridStyle::Dots,
            snap_to_grid: false,
            alignment_guides: true,
            show_minimap: true,
            link_direction: LinkDirection::Forward,
            link_style: LinkStyle::Solid,
            link_color: ItemColor::Plain,
            show_inspector: false,
            show_containers: true,
            sidebar_collapsed: false,
            last_canvas: None,
            auto_transcribe: true,
            transcription_locale: "system".into(),
            fetch_link_previews: true,
            check_for_updates: true,
            global_capture: true,
            always_show_inbox: true,
            capture_idea_shortcut: DEFAULT_IDEA_SHORTCUT.into(),
            capture_tab_shortcut: DEFAULT_TAB_SHORTCUT.into(),
            mcp_enabled: false,
            mcp_token: String::new(),
        }
    }
}

fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(deserializer: D) -> std::result::Result<T, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

fn lenient_true<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<bool, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_bool().unwrap_or(true))
}

/// Raccourcis de capture par défaut : ⌃⌥⌘N (idée), ⌃⌥⌘S (onglet du navigateur)
pub const DEFAULT_IDEA_SHORTCUT: &str = "control+alt+super+KeyN";
pub const DEFAULT_TAB_SHORTCUT: &str = "control+alt+super+KeyS";

/// Raccourci : une chaîne (vide : pas de raccourci), sinon celui par défaut
fn lenient_idea_shortcut<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_str().unwrap_or(DEFAULT_IDEA_SHORTCUT).to_string())
}

fn lenient_tab_shortcut<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_str().unwrap_or(DEFAULT_TAB_SHORTCUT).to_string())
}

fn lenient_system<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<String, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_str().filter(|s| !s.is_empty()).unwrap_or("system").to_string())
}

fn lenient_autosave<'de, D: Deserializer<'de>>(deserializer: D) -> std::result::Result<i32, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .filter(|v| AUTOSAVE_CHOICES.contains(v))
        .unwrap_or(AUTOSAVE_CONTINUOUS))
}

/// Réglages lus au lancement
#[derive(Clone, Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoadedSettings {
    pub settings: Settings,
    /// `settings.json` n'existait pas : les réglages viennent de la version Swift (ou sont ceux par défaut)
    pub created: bool,
    /// Des réglages de la version Swift ont été repris
    pub imported_from_swift: bool,
}

impl Settings {
    pub fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("settings.json")
    }

    /// Lit `settings.json`. Absent : reprend les préférences de la version Swift (`swift_prefs`, jamais
    /// modifiées) et écrit le fichier. Illisible : il est mis de côté (`settings-<horodatage>.json`), jamais
    /// écrasé tel quel.
    pub fn load(data_dir: &Path, swift_prefs: Option<&Path>) -> Result<LoadedSettings> {
        let path = Settings::path(data_dir);
        match fs::read(&path) {
            Ok(data) => match serde_json::from_slice::<Settings>(&data) {
                Ok(settings) => Ok(LoadedSettings { settings, created: false, imported_from_swift: false }),
                Err(_) => {
                    let aside = data_dir.join(format!("settings-{}.json", nuvora_core::Timestamp::now().datetime().timestamp()));
                    fs::rename(&path, &aside).map_err(|e| format!("{} : {e}", path.display()))?;
                    let settings = Settings::default();
                    settings.save(data_dir)?;
                    Ok(LoadedSettings { settings, created: true, imported_from_swift: false })
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let imported = swift_prefs.and_then(Settings::from_swift_prefs);
                let imported_from_swift = imported.is_some();
                let settings = imported.unwrap_or_default();
                settings.save(data_dir)?;
                Ok(LoadedSettings { settings, created: true, imported_from_swift })
            }
            Err(e) => Err(format!("{} : {e}", path.display())),
        }
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&Settings::path(data_dir), &data)
    }

    /// Préférences de la version Swift (`UserDefaults`, fichier plist), avec leurs clés d'origine (`Prefs`).
    /// `None` : pas de fichier, ou aucune préférence de Nuvora dedans.
    pub fn from_swift_prefs(plist_path: &Path) -> Option<Settings> {
        let plist::Value::Dictionary(prefs) = plist::Value::from_file(plist_path).ok()? else { return None };
        enum Kind {
            Text,
            Flag,
            Number,
        }
        use Kind::*;
        // Champ de `Settings`, clé de la version Swift (`Prefs`)
        let mapping = [
            ("appearance", "appearance", Text),
            ("theme", "appearance.theme", Text),
            ("uiFont", "appearance.uiFont", Text),
            ("canvasFont", "appearance.canvasFont", Text),
            ("fileManager", "files.managerMode", Text),
            ("fileManagerPath", "files.managerPath", Text),
            ("autosaveMinutes", "save.autosaveMinutes", Number),
            ("gridStyle", "canvas.gridStyle", Text),
            ("snapToGrid", "canvas.snapToGrid", Flag),
            ("showMinimap", "canvas.showMinimap", Flag),
            ("linkDirection", "canvas.defaultDirection", Text),
            ("linkStyle", "canvas.linkStyle", Text),
            ("linkColor", "canvas.linkColor", Text),
            ("showInspector", "canvas.showInspector", Flag),
            ("showContainers", "sidebar.showContainers", Flag),
            ("sidebarCollapsed", "sidebar.collapsed", Flag),
            ("autoTranscribe", "voice.autoTranscribe", Flag),
            ("transcriptionLocale", "voice.transcriptionLocale", Text),
            ("fetchLinkPreviews", "links.fetchPreviews", Flag),
            ("checkForUpdates", "SUEnableAutomaticChecks", Flag),
        ];
        let mut object = Map::new();
        for (field, key, kind) in mapping {
            let Some(v) = prefs.get(key) else { continue };
            let value = match kind {
                Text => v.as_string().map(|s| Value::String(s.into())),
                Flag => v.as_boolean().map(Value::Bool),
                Number => v.as_signed_integer().or_else(|| v.as_real().map(|r| r as i64)).map(Value::from),
            };
            if let Some(value) = value {
                object.insert(field.into(), value);
            }
        }
        // Le dernier canvas : identifiant en majuscules, comme dans les fichiers
        if let Some(id) = prefs.get("library.lastCanvas").and_then(|v| v.as_string()) {
            object.insert("lastCanvas".into(), Value::String(id.to_uppercase()));
        }
        // Langue forcée dans l'app : `AppleLanguages` = ["fr"] ou ["en"]
        if let Some(first) = prefs.get("AppleLanguages").and_then(|v| v.as_array()).and_then(|a| a.first()).and_then(|v| v.as_string()) {
            let code = if first.starts_with("fr") { "fr" } else if first.starts_with("en") { "en" } else { "system" };
            object.insert("language".into(), Value::String(code.into()));
        }
        if object.is_empty() {
            return None;
        }
        serde_json::from_value(Value::Object(object)).ok()
    }
}
