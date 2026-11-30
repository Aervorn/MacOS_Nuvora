//! Écriture JSON au format de la version Swift (`JSONEncoder.nuvora` : `.sortedKeys`, dates ISO 8601).
//!
//! Objectif : un fichier réécrit par Nuvora Tauri reste lisible par Nuvora Swift, et ressemble au plus
//! près à ce qu'elle aurait écrit (moins de différences dans Time Machine ou git). Ce qu'on reproduit :
//! - clés triées par ordre alphabétique, sans espaces ni retours à la ligne ;
//! - `/` échappé en `\/` dans les textes, comme `JSONEncoder` sans `.withoutEscapingSlashes` ;
//! - nombres entiers sans décimale (`240` et pas `240.0`).

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// Encode une valeur comme `JSONEncoder.nuvora`.
pub fn to_string<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let value = serde_json::to_value(value)?;
    let mut out = String::new();
    write_value(&value, &mut out);
    Ok(out)
}

/// Encode en octets (UTF-8), prêts à écrire sur le disque.
pub fn to_vec<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
    to_string(value).map(String::into_bytes)
}

/// Lit un fichier JSON (accepte aussi bien ce qu'écrit Swift que ce qu'écrit cette crate).
pub fn from_slice<T: DeserializeOwned>(data: &[u8]) -> Result<T, serde_json::Error> {
    serde_json::from_slice(data)
}

pub fn from_str<T: DeserializeOwned>(text: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(text)
}

fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(n, out),
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_value(item, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            // Tri explicite : ne pas dépendre de la fonction `preserve_order` de serde_json,
            // qu'une autre dépendance pourrait activer.
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(key, out);
                out.push(':');
                write_value(&map[*key], out);
            }
            out.push('}');
        }
    }
}

fn write_number(n: &serde_json::Number, out: &mut String) {
    if let Some(f) = n.as_f64().filter(|_| n.is_f64()) {
        if f.is_finite() && f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 {
            out.push_str(&(f as i64).to_string());
            return;
        }
    }
    out.push_str(&n.to_string());
}

fn write_string(s: &str, out: &mut String) {
    // serde_json échappe guillemets, barres obliques inverses et caractères de contrôle ;
    // `/` n'apparaît que dans les textes, on peut donc le remplacer partout.
    let encoded = serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
    out.push_str(&encoded.replace('/', "\\/"));
}

/// Compare deux JSON par leur sens (ordre des clés, `240` = `240.0`, `\/` = `/`), pour les tests de
/// compatibilité avec les fichiers écrits par Swift.
pub fn same_meaning(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y || ((x - y).abs() <= f64::EPSILON * x.abs().max(y.abs()) * 4.0),
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same_meaning(a, b)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same_meaning(v, w)))
        }
        _ => a == b,
    }
}
