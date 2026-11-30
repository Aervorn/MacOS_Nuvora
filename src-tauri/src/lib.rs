//! Démarrage de l'app : plugins et liste des commandes Tauri.
//! Une nouvelle commande doit être ajoutée à `generate_handler!` ci-dessous.

mod commands;
mod paths;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![commands::app_info])
        .run(tauri::generate_context!())
        .expect("impossible de lancer Nuvora");
}
