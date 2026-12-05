//! Serveur MCP (décembre 2026) : protocole et outils, sur une bibliothèque temporaire.

use nuvora_core::{CanvasDocument, CanvasEdit, EditOutcome, Id, ItemKind};
use nuvora_storage::mcp::{handle, McpHost};
use nuvora_storage::{Language, Library, Result};
use serde_json::{json, Value};

struct Host {
    lib: Library,
    revealed: Option<(Id, Option<Id>)>,
}

impl McpHost for Host {
    fn library(&mut self) -> &mut Library {
        &mut self.lib
    }
    fn document(&mut self, canvas: Id) -> Result<CanvasDocument> {
        Ok(self.lib.read_canvas(canvas)?.document)
    }
    fn edit(&mut self, canvas: Id, edits: &[CanvasEdit]) -> Result<Vec<EditOutcome>> {
        self.lib.edit_closed_canvas(canvas, edits)
    }
    fn reveal(&mut self, canvas: Id, card: Option<Id>) {
        self.revealed = Some((canvas, card));
    }
}

fn call(host: &mut Host, name: &str, args: Value) -> Value {
    let response = handle(host, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } })).unwrap();
    let result = &response["result"];
    assert_ne!(result["isError"], json!(true), "{name} : {}", result["content"][0]["text"]);
    result["structuredContent"].clone()
}

fn host() -> (Host, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let (lib, _) = Library::open(dir.path(), Language::Fr).unwrap();
    (Host { lib, revealed: None }, dir)
}

#[test]
fn protocol_basics() {
    let (mut h, _dir) = host();
    let init = handle(&mut h, &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } })).unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(init["result"]["serverInfo"]["name"], "nuvora");
    assert!(handle(&mut h, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    let list = handle(&mut h, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"search") && names.contains(&"draw_diagram"));
    let unknown = handle(&mut h, &json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" })).unwrap();
    assert_eq!(unknown["error"]["code"], -32601);
    // Erreur d'outil : signalée dans le résultat, pas comme erreur de protocole
    let bad = handle(&mut h, &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "read_canvas", "arguments": { "canvas_id": "x" } } })).unwrap();
    assert_eq!(bad["result"]["isError"], true);
}

#[test]
fn create_read_update_search_delete() {
    let (mut h, _dir) = host();
    let canvas = call(&mut h, "create_canvas", json!({ "name": "Projet MCP" }))["id"].as_str().unwrap().to_string();
    let a = call(&mut h, "add_card", json!({ "canvas_id": canvas, "kind": "note", "text": "# Plombier\nAppeler lundi", "tags": ["maison"], "color": "yellow" }))["card_id"]
        .as_str().unwrap().to_string();
    let b = call(&mut h, "add_card", json!({ "canvas_id": canvas, "kind": "text", "text": "Titre", "size": "huge" }))["card_id"].as_str().unwrap().to_string();
    call(&mut h, "add_card", json!({ "canvas_id": canvas, "kind": "emoji", "text": "🔧", "x": 500, "y": 0 }));
    let link = call(&mut h, "connect_cards", json!({ "canvas_id": canvas, "from_id": a, "to_id": b, "label": "puis" }))["link_id"].as_str().unwrap().to_string();

    let read = call(&mut h, "read_canvas", json!({ "canvas_id": canvas }));
    let cards = read["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0]["title"], "Plombier");
    assert_eq!(cards[0]["tags"], json!(["maison"]));
    assert_eq!(cards[0]["color"], "yellow");
    assert_eq!(read["links"][0]["label"], "puis");
    assert_eq!(cards[1]["y"].as_f64().unwrap(), cards[0]["y"].as_f64().unwrap() + 160.0 + 24.0, "placée sous la précédente");
    assert!(h.lib.index().tags.iter().any(|t| t.name == "maison"));

    call(&mut h, "update_card", json!({ "canvas_id": canvas, "card_id": a, "text": "# Plombier\nAppelé ✔", "x": 1000, "remove_tags": ["maison"] }));
    let found = call(&mut h, "search", json!({ "query": "appele" }));
    assert_eq!(found["results"][0]["id"], a);
    assert_eq!(found["results"][0]["x"], 1000.0);
    assert!(found["results"][0].get("tags").is_none());

    call(&mut h, "delete_link", json!({ "canvas_id": canvas, "link_id": link }));
    call(&mut h, "delete_cards", json!({ "canvas_id": canvas, "card_ids": [b] }));
    let read = call(&mut h, "read_canvas", json!({ "canvas_id": canvas }));
    assert_eq!(read["cards"].as_array().unwrap().len(), 2);
    assert!(read["links"].as_array().unwrap().is_empty());

    call(&mut h, "show_card", json!({ "canvas_id": canvas, "card_id": a }));
    assert_eq!(h.revealed.map(|(c, _)| c.to_string()), Some(canvas.clone()));
    let list = call(&mut h, "list_canvases", json!({}));
    assert!(list["canvases"].as_array().unwrap().iter().any(|c| c["name"] == "Projet MCP" && c["cards"] == 2));
}

#[test]
fn diagrams_are_laid_out_in_layers_inside_a_container() {
    let (mut h, _dir) = host();
    let canvas = call(&mut h, "create_canvas", json!({ "name": "Schéma" }))["id"].as_str().unwrap().to_string();
    let result = call(&mut h, "draw_diagram", json!({
        "canvas_id": canvas,
        "title": "Flux",
        "nodes": [{ "key": "a", "text": "Idée" }, { "key": "b", "text": "Tri" }, { "key": "c", "text": "Action", "color": "green" }, { "key": "d", "text": "Archive" }],
        "edges": [{ "from": "a", "to": "b" }, { "from": "b", "to": "c", "label": "urgent" }, { "from": "b", "to": "d" }],
    }));
    assert_eq!(result["links"], 3);
    let doc = h.lib.read_canvas(canvas.parse().unwrap()).unwrap().document;
    let id = |k: &str| result["cards"][k].as_str().unwrap().parse::<Id>().unwrap();
    let (a, b, c, d) = (doc.item(id("a")).unwrap(), doc.item(id("b")).unwrap(), doc.item(id("c")).unwrap(), doc.item(id("d")).unwrap());
    assert!(a.frame.x < b.frame.x && b.frame.x < c.frame.x);
    assert_eq!(c.frame.x, d.frame.x, "même couche");
    assert!(d.frame.y > c.frame.y);
    let container = result["container_id"].as_str().unwrap().parse::<Id>().unwrap();
    assert_eq!(doc.item(container).unwrap().kind, ItemKind::Container);
    assert!([a, b, c, d].iter().all(|i| i.parent_id == Some(container)));
    assert_eq!(c.color, nuvora_core::ItemColor::Green);
}
