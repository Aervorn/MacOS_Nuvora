//! Capture rapide (décembre 2026, reprise de Zettly), depuis n'importe quelle app, avec deux raccourcis
//! réglables (par défaut ⌃⌥⌘N et ⌃⌥⌘S) :
//! - idée : une petite fenêtre au premier plan ; ce qui y est tapé arrive dans la boîte de réception ;
//! - onglet : l'adresse et le titre de l'onglet affiché dans le navigateur au premier plan y arrivent aussi.
//!
//! L'onglet est lu par AppleScript quand le navigateur le permet (Safari, Chrome, Vivaldi, Arc, Brave, Edge…).
//! Sinon (Opera, Firefox, Zen…), par la barre d'adresse : ⌘L puis ⌘C envoyés par System Events, ce qui demande
//! l'autorisation « Accessibilité » ; le texte du presse-papiers est remis ensuite.
//! Le résultat (ajouté, ou ce qui manque) s'affiche dans la fenêtre de capture.
//!
//! La boîte de réception (`nuvora_storage::capture`) est un canvas créé au besoin à la racine. Si Nuvora n'était
//! pas au premier plan, il se masque après la capture : on revient à l'app d'où on vient.

use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use nuvora_core::CanvasEdit;
use nuvora_storage::capture::{capture_edit, Capture};
use nuvora_storage::{web, Settings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::external;

const WINDOW: &str = "capture";

/// Raccourcis enregistrés auprès de macOS
#[derive(Default, PartialEq, Clone)]
struct Active {
    idea: Option<Shortcut>,
    tab: Option<Shortcut>,
}

static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);
/// Raccourcis refusés (déjà pris, illisibles), pour les réglages
static STATUS: Mutex<CaptureStatus> = Mutex::new(CaptureStatus { idea_error: None, tab_error: None });
/// Nuvora était au premier plan quand la fenêtre de capture s'est ouverte
static WAS_ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStatus {
    idea_error: Option<String>,
    tab_error: Option<String>,
}

/// Extension des raccourcis globaux, installée au démarrage
pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let active = ACTIVE.lock().ok().and_then(|a| a.clone()).unwrap_or_default();
            if active.idea.as_ref() == Some(shortcut) {
                show_window(app, ShowPayload::Idea);
            } else if active.tab.as_ref() == Some(shortcut) {
                // L'app au premier plan est lue tout de suite, depuis le fil principal (avant toute fenêtre)
                let front = front_app();
                log(&format!("raccourci « onglet » reçu ; app au premier plan : {} (pid {:?})", front.0.as_deref().unwrap_or("?"), front.1));
                let app = app.clone();
                std::thread::spawn(move || capture_browser_tab(&app, front));
            }
        })
        .build()
}

/// Lit un raccourci (`control+alt+super+KeyN`) ; vide : aucun
fn parse(text: &str) -> Result<Option<Shortcut>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    Shortcut::from_str(text).map(Some).map_err(|e| e.to_string())
}

/// Raccourcis actifs selon les réglages (« Capture rapide » et les deux raccourcis choisis)
pub fn sync(app: &AppHandle, settings: &Settings) {
    let Ok(mut active) = ACTIVE.lock() else { return };
    let mut status = CaptureStatus { idea_error: None, tab_error: None };
    let mut wanted = Active::default();
    if settings.global_capture {
        match parse(&settings.capture_idea_shortcut) {
            Ok(s) => wanted.idea = s,
            Err(e) => status.idea_error = Some(e),
        }
        match parse(&settings.capture_tab_shortcut) {
            Ok(s) => wanted.tab = s,
            Err(e) => status.tab_error = Some(e),
        }
        if wanted.idea.is_some() && wanted.idea == wanted.tab {
            wanted.tab = None;
            status.tab_error = Some("même raccourci que pour une idée".into());
        }
    }
    if active.as_ref() == Some(&wanted) && status.idea_error.is_none() && status.tab_error.is_none() {
        // Rien à enregistrer de nouveau, mais une erreur d'avant (raccourci en double…) n'a plus lieu d'être
        if let Ok(mut s) = STATUS.lock() {
            *s = status;
        }
        return;
    }
    let shortcuts = app.global_shortcut();
    if let Some(old) = active.take() {
        for s in [old.idea, old.tab].into_iter().flatten() {
            let _ = shortcuts.unregister(s);
        }
    }
    let mut registered = Active::default();
    if let Some(s) = wanted.idea {
        match shortcuts.register(s) {
            Ok(()) => registered.idea = Some(s),
            Err(e) => status.idea_error = Some(format!("déjà utilisé par macOS ou une autre app ({e})")),
        }
    }
    if let Some(s) = wanted.tab {
        match shortcuts.register(s) {
            Ok(()) => registered.tab = Some(s),
            Err(e) => status.tab_error = Some(format!("déjà utilisé par macOS ou une autre app ({e})")),
        }
    }
    *active = Some(registered);
    if let Ok(mut s) = STATUS.lock() {
        *s = status;
    }
}

/// Raccourcis refusés, pour les réglages
#[tauri::command]
pub fn capture_status() -> CaptureStatus {
    STATUS.lock().map(|s| s.clone()).unwrap_or(CaptureStatus { idea_error: None, tab_error: None })
}

/// Vérifie un raccourci tapé dans les réglages ; renvoie sa forme enregistrée
#[tauri::command]
pub fn capture_check_shortcut(shortcut: String) -> Result<String, String> {
    match parse(&shortcut)? {
        Some(s) if s.mods.is_empty() => Err("il faut au moins une touche de modification (⌘, ⌥, ⌃ ou ⇧)".into()),
        Some(s) => Ok(s.into_string()),
        None => Ok(String::new()),
    }
}

/// Ce que la fenêtre de capture montre
#[derive(Clone, Serialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum ShowPayload {
    /// Champ de saisie d'une idée
    Idea,
    /// Résultat de la capture d'un onglet
    #[serde(rename_all = "camelCase")]
    Tab { status: TabStatus, title: Option<String>, inbox: Option<String>, detail: Option<String> },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TabStatus {
    Added,
    NotABrowser,
    /// Autorisation « Automatisation » refusée (AppleScript vers le navigateur ou System Events)
    Automation,
    /// Autorisation « Accessibilité » manquante (⌘L ⌘C envoyés au navigateur)
    Accessibility,
    Failed,
}

/// Ouvre (ou ramène) la fenêtre de capture au centre de l'écran, au premier plan
pub fn show_window(app: &AppHandle, payload: ShowPayload) {
    let active = app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    WAS_ACTIVE.store(active, Ordering::Relaxed);
    let window = match app.get_webview_window(WINDOW) {
        Some(window) => window,
        None => {
            let builder = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html#capture".into()))
                .title("Capture")
                .inner_size(480.0, 260.0)
                .resizable(false)
                .minimizable(false)
                .maximizable(false)
                .always_on_top(true)
                .visible(false)
                .center();
            #[cfg(target_os = "macos")]
            let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
            match builder.build() {
                Ok(window) => window,
                Err(e) => {
                    eprintln!("Fenêtre de capture impossible : {e}");
                    return;
                }
            }
        }
    };
    let _ = window.center();
    let _ = window.show();
    let _ = window.set_focus();
    // La page d'une fenêtre neuve n'écoute pas encore : elle lira aussi ce qu'il faut montrer (`capture_pending`)
    if let Ok(mut pending) = PENDING.lock() {
        *pending = Some(payload.clone());
    }
    let _ = window.emit("capture-show", payload);
}

static PENDING: Mutex<Option<ShowPayload>> = Mutex::new(None);

/// Ce que la fenêtre de capture doit montrer en s'ouvrant
#[tauri::command]
pub fn capture_pending() -> Option<ShowPayload> {
    PENDING.lock().ok().and_then(|mut p| p.take())
}

/// Ferme la fenêtre de capture ; si Nuvora n'était pas au premier plan, il se masque
fn hide_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.hide();
    }
    #[cfg(target_os = "macos")]
    if !WAS_ACTIVE.load(Ordering::Relaxed) {
        let _ = app.hide();
    }
}

/// Ajoute une capture à la boîte de réception. Renvoie le nom de la boîte.
fn store(app: &AppHandle, capture: Capture) -> Result<String, String> {
    let (inbox, name, link) = {
        let mut locked = external::lock(app)?;
        let inbox = locked.library_mut().ensure_inbox()?;
        let doc = locked.document(inbox)?;
        let Some((edit, title)) = capture_edit(&doc, &capture) else { return Err("rien à capturer".into()) };
        let is_link = matches!(edit, CanvasEdit::AddLink { .. });
        let created = locked.edit(inbox, &[edit])?.remove(0).created_item;
        if let (Some(id), Some(name)) = (created, title) {
            locked.edit(inbox, &[CanvasEdit::Rename { id, name }])?;
        }
        let name = locked.library().index().canvas(inbox).map(|c| c.name.clone()).unwrap_or_default();
        let link = created.filter(|_| is_link).map(|id| (id, locked.library().assets_dir(inbox)));
        (inbox, name, link)
    };
    // Aperçu du lien (titre, image), récupéré ensuite sans bloquer
    if let Some((id, assets)) = link {
        let app = app.clone();
        std::thread::spawn(move || {
            let Ok(doc) = external::lock(&app).and_then(|mut l| l.document(inbox)) else { return };
            let Some(url) = doc.item(id).and_then(|i| i.url.clone()) else { return };
            let preview = web::fetch_preview(&url, &assets);
            if let Ok(mut locked) = external::lock(&app) {
                let _ = locked.edit(inbox, &[CanvasEdit::SetLinkPreview { id, url, preview }]);
            }
        });
    }
    Ok(name)
}

/// Texte validé dans la fenêtre de capture
#[tauri::command]
pub fn capture_submit(app: AppHandle, text: String) -> Result<(), String> {
    store(&app, Capture::Text(text))?;
    hide_window(&app);
    Ok(())
}

/// Échap dans la fenêtre de capture, ou fin du message « onglet ajouté »
#[tauri::command]
pub fn capture_cancel(app: AppHandle) {
    hide_window(&app);
}

/// La fenêtre de capture, depuis le menu ou la palette de Nuvora
#[tauri::command]
pub fn capture_open(app: AppHandle) {
    show_window(&app, ShowPayload::Idea);
}

/// Raccourci « onglet » : l'onglet du navigateur au premier plan va dans la boîte de réception
fn capture_browser_tab(app: &AppHandle, front: (Option<String>, Option<u32>)) {
    let result = front_tab(front);
    // Ni l'adresse ni le titre de la page dans le journal
    log(&format!("résultat : {}", match &result {
        Ok(_) => "onglet lu".to_string(),
        Err((_, detail)) => detail.clone().unwrap_or_default(),
    }));
    let payload = match result {
        Ok((url, title)) => match store(app, Capture::Link { url, title: Some(title.clone()) }) {
            Ok(inbox) => ShowPayload::Tab { status: TabStatus::Added, title: Some(title), inbox: Some(inbox), detail: None },
            Err(e) => ShowPayload::Tab { status: TabStatus::Failed, title: None, inbox: None, detail: Some(e) },
        },
        Err((status, detail)) => ShowPayload::Tab { status, title: None, inbox: None, detail },
    };
    show_window(app, payload);
}

type TabError = (TabStatus, Option<String>);

/// Navigateurs qui donnent leur onglet par AppleScript : identifiant, et nom de l'onglet affiché
const SCRIPTABLE: &[(&str, &str)] = &[
    ("com.apple.Safari", "current tab"),
    ("com.apple.SafariTechnologyPreview", "current tab"),
    ("com.google.Chrome", "active tab"),
    ("com.google.Chrome.beta", "active tab"),
    ("com.google.Chrome.canary", "active tab"),
    ("com.vivaldi.Vivaldi", "active tab"),
    ("company.thebrowser.Browser", "active tab"),
    ("com.brave.Browser", "active tab"),
    ("com.microsoft.edgemac", "active tab"),
    ("org.chromium.Chromium", "active tab"),
    // Opera ne répond plus vraiment à AppleScript : essayé d'abord, puis la barre d'adresse
    ("com.operasoftware.Opera", "active tab"),
    ("com.operasoftware.OperaGX", "active tab"),
];

/// Navigateurs lus par leur barre d'adresse (⌘L ⌘C)
const ADDRESS_BAR: &[&str] = &[
    "com.operasoftware.Opera",
    "com.operasoftware.OperaGX",
    "org.mozilla.firefox",
    "org.mozilla.firefoxdeveloperedition",
    "org.mozilla.nightly",
    "app.zen-browser.zen",
    "net.waterfox.waterfox",
    "org.torproject.torbrowser",
    "com.kagi.kagimacOS",
    "net.imput.helium",
];

/// Adresse et titre de l'onglet affiché par le navigateur au premier plan
fn front_tab((bundle, pid): (Option<String>, Option<u32>)) -> Result<(String, String), TabError> {
    // Les touches du raccourci sont encore enfoncées : AppleScript et ⌘L les verraient
    wait_for_modifiers_release();
    // Nuvora lui-même (sa fenêtre de capture était encore devant) : rien à lire
    if pid == Some(std::process::id()) {
        return Err((TabStatus::NotABrowser, Some("Nuvora".into())));
    }
    let bundle = bundle.ok_or((TabStatus::Failed, Some("app au premier plan introuvable".into())))?;
    let scripted = SCRIPTABLE.iter().find(|(b, _)| *b == bundle);
    let by_address_bar = ADDRESS_BAR.contains(&bundle.as_str());
    if scripted.is_none() && !by_address_bar {
        return Err((TabStatus::NotABrowser, Some(bundle)));
    }
    let mut first_error = None;
    if let Some((bundle, tab)) = scripted {
        match tab_by_applescript(bundle, tab) {
            Ok(found) => return Ok(found),
            Err(e) => {
                log(&format!("AppleScript refusé : {}", e.1.as_deref().unwrap_or("")));
                first_error = Some(e);
            }
        }
    }
    if by_address_bar {
        // Sans l'autorisation Accessibilité, ⌘L ⌘C ne partent pas : macOS la demande (une fois), et on s'arrête là
        if !accessibility_trusted(true) {
            log("Accessibilité non autorisée : demande affichée par macOS");
            return Err((TabStatus::Accessibility, None));
        }
        return tab_by_address_bar();
    }
    Err(first_error.unwrap_or((TabStatus::Failed, None)))
}

/// Identifiant et numéro de processus de l'app au premier plan, demandés à macOS (NSWorkspace, sans
/// autorisation). `lsappinfo`, utilisé d'abord, répondait « !!none » depuis l'app.
fn front_app() -> (Option<String>, Option<u32>) {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::NSWorkspace;
        let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else { return (None, None) };
        let bundle = app.bundleIdentifier().map(|b| b.to_string()).filter(|b| !b.is_empty());
        let pid = u32::try_from(app.processIdentifier()).ok();
        (bundle, pid)
    }
    #[cfg(not(target_os = "macos"))]
    {
        (None, None)
    }
}

/// L'app (en développement : le Terminal qui l'a lancée) a l'autorisation « Accessibilité ». `prompt` : sinon,
/// macOS affiche sa demande et ajoute l'app à la liste des réglages.
fn accessibility_trusted(prompt: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::ffi::c_void;
        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> bool;
            fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
            static kAXTrustedCheckOptionPrompt: *const c_void;
        }
        #[link(name = "CoreFoundation", kind = "framework")]
        extern "C" {
            fn CFDictionaryCreate(
                allocator: *const c_void,
                keys: *const *const c_void,
                values: *const *const c_void,
                count: isize,
                key_callbacks: *const c_void,
                value_callbacks: *const c_void,
            ) -> *const c_void;
            fn CFRelease(object: *const c_void);
            static kCFTypeDictionaryKeyCallBacks: u8;
            static kCFTypeDictionaryValueCallBacks: u8;
            static kCFBooleanTrue: *const c_void;
        }
        // SAFETY : fonctions de macOS appelées avec un dictionnaire CoreFoundation valide, libéré ensuite
        unsafe {
            if !prompt {
                return AXIsProcessTrusted();
            }
            let keys = [kAXTrustedCheckOptionPrompt];
            let values = [kCFBooleanTrue];
            let options = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &kCFTypeDictionaryKeyCallBacks as *const u8 as *const c_void,
                &kCFTypeDictionaryValueCallBacks as *const u8 as *const c_void,
            );
            let trusted = AXIsProcessTrustedWithOptions(options);
            if !options.is_null() {
                CFRelease(options);
            }
            trusted
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = prompt;
        true
    }
}

fn log_file() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Logs/Nuvora/capture.log"))
}

/// Dernières lignes du journal de capture (bouton « Copier le journal »)
#[tauri::command]
pub fn capture_log() -> String {
    let text = log_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(40)..].join("\n")
}

/// Journal de la capture d'onglet (`~/Library/Logs/Nuvora/capture.log`), pour comprendre un échec
fn log(line: &str) {
    use std::io::Write;
    let Some(home) = std::env::var_os("HOME") else { return };
    let dir = std::path::PathBuf::from(home).join("Library/Logs/Nuvora");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("capture.log");
    // Le journal ne grossit pas sans fin : au-delà de 64 Ko, on repart de zéro
    let full = std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(&path) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "[{now}] {line}");
    }
}

/// Erreur d'AppleScript traduite : autorisation refusée, ou autre
fn script_error(stderr: &str) -> TabError {
    let detail = Some(stderr.trim().to_string());
    if stderr.contains("-1743") || stderr.contains("Not authorized") || stderr.contains("pas autorisé") {
        (TabStatus::Automation, detail)
    } else if stderr.contains("1002") || stderr.contains("-25211") || stderr.contains("assistive") || stderr.contains("accessibilit") {
        (TabStatus::Accessibility, detail)
    } else {
        (TabStatus::Failed, detail)
    }
}

fn osascript(script: &str) -> Result<String, TabError> {
    let output = std::process::Command::new("osascript")
        .args(["-e", script])
        .output()
        .map_err(|e| (TabStatus::Failed, Some(e.to_string())))?;
    if !output.status.success() {
        return Err(script_error(&String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim_end().to_string())
}

fn tab_by_applescript(bundle: &str, tab: &str) -> Result<(String, String), TabError> {
    // Safari appelle le titre `name`, les navigateurs Chromium `title`
    let title = if tab == "current tab" { "name" } else { "title" };
    let text = osascript(&format!(
        "tell application id \"{bundle}\" to return (URL of {tab} of front window) & linefeed & ({title} of {tab} of front window)"
    ))?;
    let mut lines = text.splitn(2, '\n');
    let url = lines.next().unwrap_or("").trim().to_string();
    let title = lines.next().unwrap_or("").trim().to_string();
    if url.is_empty() || url == "missing value" {
        return Err((TabStatus::Failed, Some("aucun onglet".into())));
    }
    Ok((url, title))
}

fn clipboard() -> String {
    std::process::Command::new("pbpaste").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

fn set_clipboard(text: &str) {
    use std::io::Write;
    if let Ok(mut child) = std::process::Command::new("pbcopy").stdin(std::process::Stdio::piped()).spawn() {
        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

/// Lecture par la barre d'adresse : ⌘L, ⌘C, Échap envoyés au navigateur ; le titre est celui de sa fenêtre.
/// Le texte du presse-papiers est remis ensuite (une image copiée avant serait perdue).
fn tab_by_address_bar() -> Result<(String, String), TabError> {
    const MARK: &str = "\u{2063}nuvora-capture\u{2063}";
    let saved = clipboard();
    set_clipboard(MARK);
    let title = osascript(
        "tell application \"System Events\"
            set p to first application process whose frontmost is true
            set t to \"\"
            try
                set t to name of front window of p
            end try
            keystroke \"l\" using command down
            delay 0.15
            keystroke \"c\" using command down
            delay 0.3
            key code 53
        end tell
        return t",
    );
    let copied = clipboard();
    set_clipboard(&saved);
    let title = title?;
    let url = copied.trim().to_string();
    if url.is_empty() || url == MARK || url.contains(char::is_whitespace) {
        return Err((TabStatus::Failed, Some("adresse introuvable dans la barre d'adresse".into())));
    }
    // « Titre - Opera », « Titre — Mozilla Firefox »
    let title = ["- Opera", "— Mozilla Firefox", "– Mozilla Firefox", "- Mozilla Firefox", "— Zen Browser", "- Zen Browser"]
        .iter()
        .find_map(|suffix| title.strip_suffix(suffix))
        .unwrap_or(&title)
        .trim()
        .to_string();
    Ok((url, title))
}

/// Attend (au plus 1,5 s) que ⌘ ⌥ ⌃ ⇧ soient relâchées
fn wait_for_modifiers_release() {
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceFlagsState(state: i32) -> u64;
        }
        // kCGEventSourceStateCombinedSessionState ; masques ⇧ ⌃ ⌥ ⌘
        const COMBINED: i32 = 0;
        const MODIFIERS: u64 = 0x0002_0000 | 0x0004_0000 | 0x0008_0000 | 0x0010_0000;
        for _ in 0..30 {
            // SAFETY : fonction de CoreGraphics sans effet de bord, appelable depuis n'importe quel fil
            if unsafe { CGEventSourceFlagsState(COMBINED) } & MODIFIERS == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(80));
}
