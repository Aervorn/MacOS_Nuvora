//! Démarrage de l'app : plugins et liste des commandes Tauri.
//! Une nouvelle commande doit être ajoutée à `generate_handler!` ci-dessous, et à `src/lib/ipc.ts`.

mod commands;
mod paths;
mod transcribe;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::LibraryState::default())
        .manage(commands::SettingsState::default())
        .setup(|app| {
            // Fichiers des canvas (images, vidéos, documents) et miniatures : lus par la page avec
            // `convertFileSrc` (protocole `asset:`), seulement dans ces deux dossiers
            let scope = app.asset_protocol_scope();
            for dir in [paths::data_dir(app.handle()), paths::thumbnails_dir(app.handle())].into_iter().flatten() {
                let _ = scope.allow_directory(&dir, true);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::library_load,
            commands::library_get,
            commands::library_set_language,
            commands::library_search,
            commands::library_containers,
            commands::library_canvases_sharing,
            commands::canvas_create,
            commands::canvas_rename,
            commands::canvas_move,
            commands::canvas_duplicate,
            commands::canvas_delete,
            commands::canvas_set_icon,
            commands::canvas_set_color,
            commands::canvas_open,
            commands::canvas_scene,
            commands::canvas_edit,
            commands::canvas_undo,
            commands::canvas_redo,
            commands::canvas_end_group,
            commands::canvas_inspect,
            commands::markdown_blocks,
            commands::markdown_apply,
            commands::canvas_close,
            commands::canvas_save,
            commands::folder_create,
            commands::folder_rename,
            commands::folder_move,
            commands::folder_set_expanded,
            commands::folder_canvas_count,
            commands::folder_delete,
            commands::container_insert,
            commands::canvas_import_icon,
            commands::library_icon,
            commands::settings_load,
            commands::settings_save,
            commands::font_families,
            commands::file_manager_info,
            commands::reveal_path,
            commands::canvas_import_files,
            commands::canvas_import_data,
            commands::canvas_link_preview,
            commands::clipboard_text,
            commands::canvas_add_recording,
            commands::canvas_transcribe,
            commands::open_privacy_settings,
            commands::canvas_asset_bytes,
            commands::library_register_tags,
            commands::library_set_tag_color,
            commands::open_path,
            commands::quick_look,
            commands::export_file,
            commands::media_thumbnail,
            commands::swift_import,
            commands::dev_create_stress_canvas,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Nuvora")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                commands::save_on_exit(&app.state::<commands::LibraryState>());
            }
        });
}
