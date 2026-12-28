//! Serveur MCP (décembre 2026) : Claude Desktop, Claude Code ou une autre app MCP pilote Nuvora pendant qu'il est
//! ouvert. Transport « Streamable HTTP » réduit à l'essentiel : `POST http://127.0.0.1:47110/mcp`, une requête
//! JSON-RPC (ou un lot) par appel, réponse en JSON. Seulement sur la boucle locale ; chaque requête porte le
//! jeton des réglages (`Authorization: Bearer …`), et une page web (en-tête `Origin` qui n'est pas local) est
//! refusée. Le protocole et les outils sont dans `nuvora_storage::mcp`.

use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nuvora_core::{CanvasDocument, CanvasEdit, EditOutcome, Id};
use nuvora_storage::mcp::{handle, McpHost};
use nuvora_storage::{Library, Settings};
use serde_json::Value;
use tauri::AppHandle;
use tiny_http::{Header, Method, Response, Server};

use crate::external::{self, Locked};

pub const PORT: u16 = 47110;

/// Serveur en marche et jeton qu'il attend (un nouveau jeton s'applique sans redémarrer le serveur)
struct Running {
    server: Arc<Server>,
    token: Arc<Mutex<String>>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// Dernière erreur de démarrage (port déjà pris…), montrée dans les réglages
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

/// Un serveur vient d'être arrêté : son port met un instant à se libérer
static STOPPED: Mutex<Option<Instant>> = Mutex::new(None);

/// Ouvre le port ; juste après un arrêt, réessaie pendant une seconde au plus
fn listen() -> Result<Server, String> {
    let recent = STOPPED.lock().ok().and_then(|s| *s).is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let mut attempts = if recent { 20 } else { 1 };
    loop {
        attempts -= 1;
        match Server::http(("127.0.0.1", PORT)) {
            Ok(server) => return Ok(server),
            Err(e) if attempts == 0 => return Err(e.to_string()),
            Err(_) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Démarre ou arrête le serveur selon les réglages, ou lui donne son nouveau jeton
pub fn sync(app: &AppHandle, settings: &Settings) {
    let Ok(mut running) = RUNNING.lock() else { return };
    let wanted = settings.mcp_enabled && !settings.mcp_token.is_empty();
    if let Some(current) = running.as_ref() {
        if wanted {
            if let Ok(mut token) = current.token.lock() {
                token.clone_from(&settings.mcp_token);
            }
            return;
        }
        current.server.unblock();
        *running = None;
        if let Ok(mut stopped) = STOPPED.lock() {
            *stopped = Some(Instant::now());
        }
    }
    if !wanted {
        set_error(None);
        return;
    }
    match listen() {
        Ok(server) => {
            let server = Arc::new(server);
            let token = Arc::new(Mutex::new(settings.mcp_token.clone()));
            let (app, listening, expected) = (app.clone(), server.clone(), token.clone());
            std::thread::spawn(move || serve(&app, &listening, &expected));
            *running = Some(Running { server, token });
            set_error(None);
        }
        Err(e) => set_error(Some(format!("le port {PORT} n'est pas libre : {e}"))),
    }
}

fn set_error(error: Option<String>) {
    if let Ok(mut last) = LAST_ERROR.lock() {
        *last = error;
    }
}

/// État du serveur, pour les réglages
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpStatus {
    running: bool,
    url: String,
    error: Option<String>,
}

#[tauri::command]
pub fn mcp_status() -> McpStatus {
    McpStatus {
        running: RUNNING.lock().map(|r| r.is_some()).unwrap_or(false),
        url: format!("http://127.0.0.1:{PORT}/mcp"),
        error: LAST_ERROR.lock().ok().and_then(|e| e.clone()),
    }
}

fn header(name: &str, value: &str) -> Header {
    Header::from_bytes(name.as_bytes(), value.as_bytes()).expect("en-tête valide")
}

/// Comparaison en temps constant (le jeton ne se devine pas caractère par caractère)
fn same_token(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Origine acceptée : aucune (app), ou une page servie par la machine elle-même
fn local_origin(origin: &str) -> bool {
    let host = origin.split("://").nth(1).unwrap_or(origin).split([':', '/']).next().unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "null")
}

fn serve(app: &AppHandle, server: &Server, token: &Mutex<String>) {
    for mut request in server.incoming_requests() {
        let get = |name: &'static str| {
            request.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string())
        };
        let authorized = get("Authorization")
            .and_then(|v| v.strip_prefix("Bearer ").map(str::trim).map(str::to_string))
            .is_some_and(|t| token.lock().is_ok_and(|expected| same_token(&t, &expected)));
        let origin_ok = get("Origin").is_none_or(|o| local_origin(&o));
        let path_ok = request.url().split('?').next() == Some("/mcp");

        let response = if !path_ok {
            Response::from_string("not found").with_status_code(404)
        } else if !origin_ok {
            Response::from_string("forbidden origin").with_status_code(403)
        } else if !authorized {
            Response::from_string("missing or wrong token").with_status_code(401).with_header(header("WWW-Authenticate", "Bearer"))
        } else if *request.method() != Method::Post {
            // Pas de flux SSE ouvert par le serveur
            Response::from_string("").with_status_code(405).with_header(header("Allow", "POST"))
        } else {
            let mut body = String::new();
            let _ = request.as_reader().take(8 * 1024 * 1024).read_to_string(&mut body);
            match serde_json::from_str::<Value>(&body) {
                Err(e) => json_response(
                    400,
                    &serde_json::json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": e.to_string() } }),
                ),
                Ok(message) => match dispatch(app, &message) {
                    Some(reply) => json_response(200, &reply),
                    None => Response::from_string("").with_status_code(202),
                },
            }
        };
        let _ = request.respond(response);
    }
}

fn json_response(status: u16, value: &Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(value.to_string())
        .with_status_code(status)
        .with_header(header("Content-Type", "application/json"))
}

/// Une requête ou un lot ; `None` : rien que des notifications
fn dispatch(app: &AppHandle, message: &Value) -> Option<Value> {
    let mut host = match external::lock(app) {
        Ok(locked) => AppHost(locked),
        Err(e) => {
            return message.get("id").map(|id| {
                serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": e } })
            })
        }
    };
    match message {
        Value::Array(batch) => {
            let replies: Vec<Value> = batch.iter().filter_map(|m| handle(&mut host, m)).collect();
            (!replies.is_empty()).then_some(Value::Array(replies))
        }
        single => handle(&mut host, single),
    }
}

/// Les outils travaillent sur la bibliothèque verrouillée, en passant par le canvas ouvert s'il est visé
struct AppHost<'a>(Locked<'a>);

impl McpHost for AppHost<'_> {
    fn library(&mut self) -> &mut Library {
        self.0.library_mut()
    }
    fn document(&mut self, canvas: Id) -> Result<CanvasDocument, String> {
        self.0.document(canvas)
    }
    fn edit(&mut self, canvas: Id, edits: &[CanvasEdit]) -> Result<Vec<EditOutcome>, String> {
        self.0.edit(canvas, edits)
    }
    fn reveal(&mut self, canvas: Id, card: Option<Id>) {
        self.0.reveal(canvas, card)
    }
}
