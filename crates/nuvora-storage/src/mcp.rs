//! Serveur MCP de Nuvora (décembre 2026, repris de Zettly) : Claude Desktop, Claude Code ou toute autre app MCP
//! cherche, lit, crée, modifie et supprime des cartes pendant que Nuvora est ouvert.
//!
//! Ici : le protocole (JSON-RPC 2.0, méthodes `initialize`, `ping`, `tools/list`, `tools/call`) et les outils,
//! sans réseau ni interface. L'app (`src-tauri/src/mcp.rs`) reçoit les requêtes HTTP sur 127.0.0.1, vérifie le
//! jeton, et fournit l'hôte (`McpHost`) : il passe par le canvas ouvert quand c'est lui qu'on modifie, pour que
//! la page se mette à jour et que ⌘Z annule ce que Claude a fait.

use std::collections::{HashMap, HashSet, VecDeque};

use nuvora_core::library::standard_contains;
use nuvora_core::{CanvasDocument, CanvasEdit, CanvasItem, EditOutcome, Id, ItemColor, ItemKind, LinkDirection, Rect, TextSize};
use serde_json::{json, Value};

use crate::capture::next_frame;
use crate::{Library, Result};

/// Version du protocole MCP proposée quand le client n'en demande pas
pub const PROTOCOL_VERSION: &str = "2025-06-18";
/// Résultats d'une recherche au plus
const SEARCH_LIMIT: usize = 50;

/// Ce que l'app fournit aux outils
pub trait McpHost {
    fn library(&mut self) -> &mut Library;
    /// Document actuel d'un canvas (celui de la page s'il est ouvert, sinon celui du disque)
    fn document(&mut self, canvas: Id) -> Result<CanvasDocument>;
    /// Applique des modifications (dans l'ordre) et renvoie leurs résultats
    fn edit(&mut self, canvas: Id, edits: &[CanvasEdit]) -> Result<Vec<EditOutcome>>;
    /// Montre une carte dans Nuvora (ouvre son canvas et cadre la vue dessus)
    fn reveal(&mut self, canvas: Id, card: Option<Id>);
}

/// Traite une requête JSON-RPC. `None` : c'était une notification, rien à répondre.
pub fn handle(host: &mut dyn McpHost, request: &Value) -> Option<Value> {
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notification (`notifications/initialized`…)
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL_VERSION),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "nuvora", "title": "Nuvora", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            Ok(match call(host, name, &args) {
                Ok(value) => json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&value).unwrap_or_default() }],
                    "structuredContent": value,
                }),
                Err(message) => json!({ "content": [{ "type": "text", "text": message }], "isError": true }),
            })
        }
        _ => Err(json!({ "code": -32601, "message": format!("méthode inconnue : {method}") })),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}

const INSTRUCTIONS: &str = "Nuvora is the user's infinite-canvas notes app (macOS). A library holds canvases \
(optionally in folders); a canvas holds cards: notes (Markdown), free text (Markdown, no card background), emojis, \
web links, images, documents, voice notes, and containers that group cards. Cards can be linked by arrows. \
Use search or list_canvases first, then read_canvas to get card ids. Coordinates are canvas points (x to the right, \
y down); omit positions to let Nuvora place new cards below the existing ones. The inbox canvas receives quick \
captures. Every change made to the canvas the user has open can be undone there with ⌘Z. Write in the user's \
language (usually French).";

fn tools() -> Value {
    let id = json!({ "type": "string", "description": "Identifier (UUID)" });
    let color = json!({ "type": "string", "enum": ["plain", "yellow", "orange", "red", "pink", "purple", "blue", "teal", "green", "gray"] });
    let tags = json!({ "type": "array", "items": { "type": "string" } });
    json!([
        {
            "name": "list_canvases",
            "title": "List canvases",
            "description": "List every canvas of the library with its folder path, card count and whether it is the inbox.",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "search",
            "title": "Search cards",
            "description": "Search all canvases for cards whose text, title, URL, transcript or tags contain the query (case and accents ignored). Returns up to 50 cards with their canvas.",
            "inputSchema": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "read_canvas",
            "title": "Read a canvas",
            "description": "Read a canvas: every card (id, kind, title, full text, URL, tags, color, position and size, container) and every link between cards.",
            "inputSchema": { "type": "object", "properties": { "canvas_id": id }, "required": ["canvas_id"] },
            "annotations": { "readOnlyHint": true },
        },
        {
            "name": "create_canvas",
            "title": "Create a canvas",
            "description": "Create an empty canvas, at the root of the library or in a folder.",
            "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "folder_id": id }, "required": ["name"] },
        },
        {
            "name": "add_card",
            "title": "Add a card",
            "description": "Add a card to a canvas. kind: note (Markdown card), text (free Markdown text without card; size small/medium/large/huge), emoji (text = one emoji), link (url), container (text = title; groups the cards drawn inside it). Without x/y the card goes below the existing content; with container_id it goes inside that container.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "canvas_id": id,
                    "kind": { "type": "string", "enum": ["note", "text", "emoji", "link", "container"] },
                    "text": { "type": "string" },
                    "url": { "type": "string" },
                    "size": { "type": "string", "enum": ["small", "medium", "large", "huge"] },
                    "x": { "type": "number" }, "y": { "type": "number" },
                    "width": { "type": "number" }, "height": { "type": "number" },
                    "container_id": id,
                    "color": color,
                    "tags": tags,
                },
                "required": ["canvas_id", "kind"],
            },
        },
        {
            "name": "update_card",
            "title": "Update a card",
            "description": "Change a card: text (note, free text, emoji; title of a container or link), color, tags to add or remove, position (x, y) or size (width, height), text size of a free text.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "canvas_id": id, "card_id": id,
                    "text": { "type": "string" },
                    "color": color,
                    "add_tags": tags, "remove_tags": tags,
                    "x": { "type": "number" }, "y": { "type": "number" },
                    "width": { "type": "number" }, "height": { "type": "number" },
                    "size": { "type": "string", "enum": ["small", "medium", "large", "huge"] },
                },
                "required": ["canvas_id", "card_id"],
            },
        },
        {
            "name": "delete_cards",
            "title": "Delete cards",
            "description": "Delete cards (a container is deleted with its content) and their links.",
            "inputSchema": { "type": "object", "properties": { "canvas_id": id, "card_ids": { "type": "array", "items": id } }, "required": ["canvas_id", "card_ids"] },
            "annotations": { "destructiveHint": true },
        },
        {
            "name": "connect_cards",
            "title": "Link two cards",
            "description": "Draw a link between two cards. direction: forward (arrow to the target, default), backward, both, none. Optional label.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "canvas_id": id, "from_id": id, "to_id": id,
                    "direction": { "type": "string", "enum": ["forward", "backward", "both", "none"] },
                    "label": { "type": "string" },
                },
                "required": ["canvas_id", "from_id", "to_id"],
            },
        },
        {
            "name": "delete_link",
            "title": "Delete a link",
            "description": "Delete a link between two cards (its id comes from read_canvas).",
            "inputSchema": { "type": "object", "properties": { "canvas_id": id, "link_id": id }, "required": ["canvas_id", "link_id"] },
            "annotations": { "destructiveHint": true },
        },
        {
            "name": "draw_diagram",
            "title": "Draw a diagram",
            "description": "Draw a diagram on a canvas in one call: nodes become notes laid out in layers following the edges (left to right, or top to bottom), edges become arrows. Node keys are yours, used only to reference edges. Optionally inside a new container titled `title`.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "canvas_id": id,
                    "title": { "type": "string" },
                    "direction": { "type": "string", "enum": ["horizontal", "vertical"] },
                    "nodes": { "type": "array", "items": { "type": "object", "properties": { "key": { "type": "string" }, "text": { "type": "string" }, "color": color }, "required": ["key", "text"] } },
                    "edges": { "type": "array", "items": { "type": "object", "properties": { "from": { "type": "string" }, "to": { "type": "string" }, "label": { "type": "string" } }, "required": ["from", "to"] } },
                },
                "required": ["canvas_id", "nodes"],
            },
        },
        {
            "name": "show_card",
            "title": "Show in Nuvora",
            "description": "Open a canvas in Nuvora and frame the view on a card (or the whole canvas without card_id).",
            "inputSchema": { "type": "object", "properties": { "canvas_id": id, "card_id": id }, "required": ["canvas_id"] },
            "annotations": { "readOnlyHint": true },
        },
    ])
}

// ── Lecture des arguments ────────────────────────────────────────────────────

fn text_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn id_arg(args: &Value, key: &str) -> Result<Id> {
    text_arg(args, key).ok_or(format!("« {key} » manquant"))?.trim().parse().map_err(|_| format!("« {key} » n'est pas un identifiant"))
}

fn number_arg(args: &Value, key: &str) -> Option<f64> {
    args.get(key).and_then(Value::as_f64).filter(|v| v.is_finite())
}

fn strings_arg(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn enum_arg<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Result<Option<T>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|_| format!("valeur inconnue pour « {key} » : {v}")),
    }
}

// ── Présentation des cartes ──────────────────────────────────────────────────

fn kind_name(kind: ItemKind) -> Value {
    serde_json::to_value(kind).unwrap_or(Value::Null)
}

fn card_json(item: &CanvasItem, full: bool) -> Value {
    let mut card = json!({
        "id": item.id.to_string(),
        "kind": kind_name(item.kind),
        "title": item.display_title(),
        "x": item.frame.x, "y": item.frame.y, "width": item.frame.width, "height": item.frame.height,
        "created": item.created_at.iso8601(),
    });
    let map = card.as_object_mut().expect("objet");
    if full && !item.text.is_empty() {
        map.insert("text".into(), json!(item.text));
    }
    if let Some(url) = &item.url {
        map.insert("url".into(), json!(url));
    }
    if full {
        if let Some(t) = &item.transcript {
            map.insert("transcript".into(), json!(t));
        }
    }
    if !item.tags.is_empty() {
        map.insert("tags".into(), json!(item.tags));
    }
    if item.color != ItemColor::Plain {
        map.insert("color".into(), serde_json::to_value(item.color).unwrap_or(Value::Null));
    }
    if let Some(parent) = item.parent_id {
        map.insert("container_id".into(), json!(parent.to_string()));
    }
    if let Some(name) = &item.original_name {
        map.insert("file".into(), json!(name));
    }
    card
}

fn searchable(item: &CanvasItem) -> String {
    let mut parts = vec![item.text.clone()];
    parts.extend(item.url.clone());
    parts.extend(item.transcript.clone());
    parts.extend(item.original_name.clone());
    parts.extend(item.preview.as_ref().and_then(|p| p.title.clone()));
    parts.extend(item.tags.iter().map(|t| format!("#{t}")));
    parts.join("\n")
}

// ── Outils ───────────────────────────────────────────────────────────────────

fn call(host: &mut dyn McpHost, name: &str, args: &Value) -> Result<Value> {
    match name {
        "list_canvases" => {
            let index = host.library().index().clone();
            let path = |folder: Option<Id>| {
                let mut names = Vec::new();
                let mut current = folder;
                while let Some(f) = current.and_then(|id| index.folder(id)) {
                    names.push(f.name.clone());
                    current = f.parent_id;
                }
                names.reverse();
                names.join(" / ")
            };
            let canvases: Vec<Value> = index
                .canvases
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id.to_string(), "name": c.name, "folder": path(c.folder_id),
                        "folder_id": c.folder_id.map(|f| f.to_string()),
                        "cards": c.card_count, "modified": c.modified_at.iso8601(),
                        "inbox": index.inbox_id == Some(c.id),
                    })
                })
                .collect();
            let folders: Vec<Value> =
                index.folders.iter().map(|f| json!({ "id": f.id.to_string(), "path": path(Some(f.id)) })).collect();
            Ok(json!({ "canvases": canvases, "folders": folders }))
        }
        "search" => {
            let query = text_arg(args, "query").map(str::trim).filter(|q| !q.is_empty()).ok_or("« query » manquant")?;
            let entries = host.library().index().canvases.clone();
            let mut results = Vec::new();
            for entry in entries {
                let Ok(doc) = host.document(entry.id) else { continue };
                for item in doc.items.iter().filter(|i| standard_contains(&searchable(i), query)) {
                    let mut card = card_json(item, false);
                    card["canvas_id"] = json!(entry.id.to_string());
                    card["canvas"] = json!(entry.name);
                    results.push(card);
                    if results.len() >= SEARCH_LIMIT {
                        return Ok(json!({ "results": results, "truncated": true }));
                    }
                }
            }
            Ok(json!({ "results": results }))
        }
        "read_canvas" => {
            let canvas = id_arg(args, "canvas_id")?;
            let name = host.library().index().canvas(canvas).map(|c| c.name.clone()).ok_or("canvas introuvable")?;
            let doc = host.document(canvas)?;
            let links: Vec<Value> = doc
                .connections
                .iter()
                .map(|c| {
                    json!({
                        "id": c.id.to_string(), "from": c.from.to_string(), "to": c.to.to_string(),
                        "direction": serde_json::to_value(c.direction).unwrap_or(Value::Null),
                        "label": (!c.label.is_empty()).then(|| c.label.clone()),
                    })
                })
                .collect();
            Ok(json!({
                "id": canvas.to_string(), "name": name,
                "cards": doc.items.iter().map(|i| card_json(i, true)).collect::<Vec<_>>(),
                "links": links,
            }))
        }
        "create_canvas" => {
            let name = text_arg(args, "name").map(str::trim).filter(|n| !n.is_empty()).ok_or("« name » manquant")?;
            let folder = text_arg(args, "folder_id").map(|_| id_arg(args, "folder_id")).transpose()?;
            if let Some(f) = folder {
                host.library().index().folder(f).ok_or("dossier introuvable")?;
            }
            let entry = host.library().create_canvas(Some(name.to_string()), folder, CanvasDocument::default())?;
            Ok(json!({ "id": entry.id.to_string(), "name": entry.name }))
        }
        "add_card" => add_card(host, args),
        "update_card" => update_card(host, args),
        "delete_cards" => {
            let canvas = id_arg(args, "canvas_id")?;
            let ids: Vec<Id> = strings_arg(args, "card_ids").iter().filter_map(|s| s.parse().ok()).collect();
            if ids.is_empty() {
                return Err("« card_ids » vide".into());
            }
            let outcome = host.edit(canvas, &[CanvasEdit::Delete { ids: ids.clone() }])?;
            Ok(json!({ "deleted": outcome.first().is_some_and(|o| o.changed) }))
        }
        "connect_cards" => {
            let canvas = id_arg(args, "canvas_id")?;
            let (from, to) = (id_arg(args, "from_id")?, id_arg(args, "to_id")?);
            let direction: LinkDirection = enum_arg(args, "direction")?.unwrap_or(LinkDirection::Forward);
            let link = connect(host, canvas, from, to, direction, text_arg(args, "label"))?;
            Ok(json!({ "link_id": link.to_string() }))
        }
        "delete_link" => {
            let canvas = id_arg(args, "canvas_id")?;
            let id = id_arg(args, "link_id")?;
            let outcome = host.edit(canvas, &[CanvasEdit::DeleteConnection { id }])?;
            Ok(json!({ "deleted": outcome.first().is_some_and(|o| o.changed) }))
        }
        "draw_diagram" => draw_diagram(host, args),
        "show_card" => {
            let canvas = id_arg(args, "canvas_id")?;
            host.library().index().canvas(canvas).ok_or("canvas introuvable")?;
            let card = text_arg(args, "card_id").map(|_| id_arg(args, "card_id")).transpose()?;
            host.reveal(canvas, card);
            Ok(json!({ "shown": true }))
        }
        _ => Err(format!("outil inconnu : {name}")),
    }
}

/// Relie deux cartes ; renvoie l'identifiant du lien (créé, ou celui qui existait déjà)
fn connect(host: &mut dyn McpHost, canvas: Id, from: Id, to: Id, direction: LinkDirection, label: Option<&str>) -> Result<Id> {
    let edit = CanvasEdit::Connect {
        from,
        to,
        direction,
        style: Default::default(),
        color: ItemColor::Plain,
        from_side: None,
        to_side: None,
    };
    let outcome = host.edit(canvas, &[edit])?.remove(0);
    let link = outcome.selected_link.ok_or("ces deux cartes ne peuvent pas être reliées (introuvables, ou la même)")?;
    if let Some(label) = label.filter(|l| !l.trim().is_empty()) {
        host.edit(
            canvas,
            &[CanvasEdit::UpdateConnection { id: link, direction: None, style: None, color: None, label: Some(label.to_string()) }],
        )?;
    }
    Ok(link)
}

/// Taille par défaut d'une nouvelle carte
fn default_size(kind: ItemKind) -> (f64, f64) {
    match kind {
        ItemKind::Text => (280.0, 30.0),
        ItemKind::Emoji => (72.0, 72.0),
        ItemKind::Link => (nuvora_core::edit::LINK_CARD_WIDTH, nuvora_core::edit::LINK_CARD_HEIGHT),
        ItemKind::Container => (480.0, 320.0),
        _ => (240.0, 160.0),
    }
}

fn add_card(host: &mut dyn McpHost, args: &Value) -> Result<Value> {
    let canvas = id_arg(args, "canvas_id")?;
    let kind: ItemKind = enum_arg(args, "kind")?.ok_or("« kind » manquant")?;
    let text = text_arg(args, "text").unwrap_or("").to_string();
    let doc = host.document(canvas)?;
    let (w0, h0) = default_size(kind);
    let (w, h) = (number_arg(args, "width").unwrap_or(w0), number_arg(args, "height").unwrap_or(h0));
    let container = text_arg(args, "container_id").map(|_| id_arg(args, "container_id")).transpose()?;
    let frame = match (number_arg(args, "x"), number_arg(args, "y"), container) {
        (Some(x), Some(y), _) => Rect::new(x, y, w, h),
        // Dans un conteneur : sous son contenu, sinon sous son en-tête
        (_, _, Some(c)) => {
            let parent = doc.item(c).filter(|i| i.is_container()).ok_or("conteneur introuvable")?;
            let inside: HashSet<Id> = doc.descendants(c);
            let below = doc.bounds(Some(&inside)).map(|b| b.max_y() + 16.0).unwrap_or(parent.frame.y + 60.0);
            Rect::new(parent.frame.x + 24.0, below, w, h)
        }
        _ => next_frame(&doc, w, h),
    };
    let edit = match kind {
        ItemKind::Note => CanvasEdit::AddNote { frame, text: text.clone() },
        ItemKind::Text => {
            let size: Option<TextSize> = enum_arg(args, "size")?;
            CanvasEdit::AddText { frame, text: text.clone(), size }
        }
        ItemKind::Emoji => CanvasEdit::AddEmoji { frame, emoji: text.clone() },
        ItemKind::Link => CanvasEdit::AddLink { frame, url: text_arg(args, "url").ok_or("« url » manquant")?.to_string() },
        ItemKind::Container => CanvasEdit::AddContainer { frame, title: text.clone() },
        _ => return Err("ce type de carte ne se crée pas par MCP (fichiers : glisser-déposer dans Nuvora)".into()),
    };
    let created = host.edit(canvas, &[edit])?.remove(0).created_item.ok_or("carte non créée (texte vide, adresse invalide ?)")?;
    let mut follow = Vec::new();
    if kind == ItemKind::Link && !text.trim().is_empty() {
        follow.push(CanvasEdit::Rename { id: created, name: text.trim().to_string() });
    }
    if let Some(color) = enum_arg::<ItemColor>(args, "color")? {
        follow.push(CanvasEdit::SetColor { ids: vec![created], color });
    }
    let tags = strings_arg(args, "tags");
    if !tags.is_empty() {
        host.library().register_tags(&tags)?;
        follow.push(CanvasEdit::SetTags { ids: vec![created], add: tags, remove: Vec::new() });
    }
    if !follow.is_empty() {
        host.edit(canvas, &follow)?;
    }
    Ok(json!({ "card_id": created.to_string() }))
}

fn update_card(host: &mut dyn McpHost, args: &Value) -> Result<Value> {
    let canvas = id_arg(args, "canvas_id")?;
    let id = id_arg(args, "card_id")?;
    let doc = host.document(canvas)?;
    let item = doc.item(id).ok_or("carte introuvable")?.clone();
    let mut edits = Vec::new();
    if let Some(text) = text_arg(args, "text") {
        edits.push(match item.kind {
            ItemKind::Link => CanvasEdit::Rename { id, name: text.to_string() },
            _ => CanvasEdit::SetText { id, text: text.to_string() },
        });
    }
    if let Some(color) = enum_arg::<ItemColor>(args, "color")? {
        edits.push(CanvasEdit::SetColor { ids: vec![id], color });
    }
    let (add, remove) = (strings_arg(args, "add_tags"), strings_arg(args, "remove_tags"));
    if !add.is_empty() || !remove.is_empty() {
        host.library().register_tags(&add)?;
        edits.push(CanvasEdit::SetTags { ids: vec![id], add, remove });
    }
    if let Some(size) = enum_arg::<TextSize>(args, "size")? {
        edits.push(CanvasEdit::SetTextSize { ids: vec![id], size });
    }
    let (x, y) = (number_arg(args, "x"), number_arg(args, "y"));
    if x.is_some() || y.is_some() {
        let dx = x.map(|x| x - item.frame.x).unwrap_or(0.0);
        let dy = y.map(|y| y - item.frame.y).unwrap_or(0.0);
        edits.push(CanvasEdit::Move { ids: vec![id], dx, dy });
    }
    let (w, h) = (number_arg(args, "width"), number_arg(args, "height"));
    if w.is_some() || h.is_some() {
        let (nx, ny) = (x.unwrap_or(item.frame.x), y.unwrap_or(item.frame.y));
        let frame = Rect::new(nx, ny, w.unwrap_or(item.frame.width), h.unwrap_or(item.frame.height));
        edits.push(CanvasEdit::Resize { id, frame });
    }
    if edits.is_empty() {
        return Err("rien à modifier".into());
    }
    let changed = host.edit(canvas, &edits)?.iter().any(|o| o.changed);
    Ok(json!({ "changed": changed }))
}

/// Notes en couches : chaque nœud un cran après ceux qui pointent vers lui (cycles : rangés à la fin)
fn layers(keys: &[String], edges: &[(String, String)]) -> HashMap<String, usize> {
    let mut incoming: HashMap<&str, usize> = keys.iter().map(|k| (k.as_str(), 0)).collect();
    for (_, to) in edges {
        if let Some(n) = incoming.get_mut(to.as_str()) {
            *n += 1;
        }
    }
    let mut layer: HashMap<String, usize> = HashMap::new();
    let mut queue: VecDeque<&str> = keys.iter().map(String::as_str).filter(|k| incoming[k] == 0).collect();
    while let Some(k) = queue.pop_front() {
        let here = *layer.entry(k.to_string()).or_insert(0);
        for (from, to) in edges.iter().filter(|(f, _)| f == k) {
            let _ = from;
            let Some(n) = incoming.get_mut(to.as_str()) else { continue };
            let next = layer.entry(to.clone()).or_insert(0);
            *next = (*next).max(here + 1);
            *n -= 1;
            if *n == 0 {
                queue.push_back(to.as_str());
            }
        }
    }
    let last = layer.values().copied().max().map(|m| m + 1).unwrap_or(0);
    for k in keys {
        layer.entry(k.clone()).or_insert(last);
    }
    layer
}

fn draw_diagram(host: &mut dyn McpHost, args: &Value) -> Result<Value> {
    const NODE: (f64, f64) = (220.0, 110.0);
    const GAP_MAIN: f64 = 110.0;
    const GAP_CROSS: f64 = 40.0;
    let canvas = id_arg(args, "canvas_id")?;
    let nodes = args.get("nodes").and_then(Value::as_array).filter(|n| !n.is_empty()).ok_or("« nodes » vide")?;
    let keys: Vec<String> = nodes.iter().filter_map(|n| n.get("key").and_then(Value::as_str).map(str::to_string)).collect();
    let edges: Vec<(String, String, Option<String>)> = args
        .get("edges")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    Some((
                        e.get("from")?.as_str()?.to_string(),
                        e.get("to")?.as_str()?.to_string(),
                        e.get("label").and_then(Value::as_str).map(str::to_string),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let vertical = text_arg(args, "direction") == Some("vertical");
    let pairs: Vec<(String, String)> = edges.iter().map(|(f, t, _)| (f.clone(), t.clone())).collect();
    let layer = layers(&keys, &pairs);

    // Origine : sous le contenu existant, avec la place d'un en-tête de conteneur si titre
    let doc = host.document(canvas)?;
    let title = text_arg(args, "title").map(str::trim).filter(|t| !t.is_empty());
    let origin = next_frame(&doc, 0.0, 0.0);
    let (ox, oy) = (origin.x + 24.0, origin.y + if title.is_some() { 64.0 } else { 0.0 });
    let mut rank: HashMap<usize, usize> = HashMap::new();
    let mut edits = Vec::new();
    for node in nodes {
        let Some(key) = node.get("key").and_then(Value::as_str) else { continue };
        let l = layer[key];
        let r = rank.entry(l).or_insert(0);
        let (main, cross) = (l as f64, *r as f64);
        *r += 1;
        let (x, y) = if vertical {
            (ox + cross * (NODE.0 + GAP_CROSS), oy + main * (NODE.1 + GAP_MAIN))
        } else {
            (ox + main * (NODE.0 + GAP_MAIN), oy + cross * (NODE.1 + GAP_CROSS))
        };
        let text = node.get("text").and_then(Value::as_str).unwrap_or(key).to_string();
        edits.push(CanvasEdit::AddNote { frame: Rect::new(x, y, NODE.0, NODE.1), text });
    }
    let outcomes = host.edit(canvas, &edits)?;
    let ids: HashMap<String, Id> = nodes
        .iter()
        .filter_map(|n| n.get("key").and_then(Value::as_str))
        .zip(outcomes.iter().map(|o| o.created_item))
        .filter_map(|(k, id)| Some((k.to_string(), id?)))
        .collect();
    let mut colors = Vec::new();
    for node in nodes {
        let (Some(key), Some(color)) = (node.get("key").and_then(Value::as_str), node.get("color")) else { continue };
        if let (Some(id), Ok(color)) = (ids.get(key), serde_json::from_value::<ItemColor>(color.clone())) {
            colors.push(CanvasEdit::SetColor { ids: vec![*id], color });
        }
    }
    if !colors.is_empty() {
        host.edit(canvas, &colors)?;
    }
    let mut links = 0;
    for (from, to, label) in &edges {
        if let (Some(&a), Some(&b)) = (ids.get(from), ids.get(to)) {
            if connect(host, canvas, a, b, LinkDirection::Forward, label.as_deref()).is_ok() {
                links += 1;
            }
        }
    }
    let container = match title {
        Some(t) if !ids.is_empty() => host
            .edit(canvas, &[CanvasEdit::Group { ids: ids.values().copied().collect(), title: t.to_string() }])?
            .remove(0)
            .created_item
            .map(|c| c.to_string()),
        _ => None,
    };
    let cards: HashMap<String, String> = ids.iter().map(|(k, v)| (k.clone(), v.to_string())).collect();
    Ok(json!({ "cards": cards, "links": links, "container_id": container }))
}
