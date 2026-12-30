//! Démarrage de l'app : plugins et liste des commandes Tauri.
//! Une nouvelle commande doit être ajoutée à `generate_handler!` ci-dessous, et à `src/lib/ipc.ts`.

mod capture;
mod commands;
mod export;
mod external;
mod mcp;
mod menu;
mod paths;
mod relaunch;
mod transcribe;

use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // Fenêtre rouverte à sa dernière taille et position (`.window-state.json` dans le dossier de
        // configuration de l'app ; ramenée sur un écran présent si le sien a été débranché)
        // (pas la fenêtre de capture, toujours au centre)
        .plugin(tauri_plugin_window_state::Builder::default().with_denylist(&["capture"]).build())
        .plugin(capture::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .on_menu_event(|app, event| menu::on_event(app, event.id().as_ref()))
        .manage(commands::LibraryState::default())
        .manage(commands::SettingsState::default())
        .setup(|app| {
            // Premier lancement de l'app publiée : copie du dossier de la version Swift, avant toute lecture
            let startup = paths::prepare_data_dir(app.handle());
            match &startup {
                Ok(Some(copy)) => eprintln!("Copie de la bibliothèque Swift : {}", copy.display()),
                Err(e) => eprintln!("Copie de la bibliothèque Swift impossible : {e}"),
                Ok(None) => {}
            }
            app.manage(commands::Startup(startup));
            // Menus de macOS, en français en attendant la langue des réglages (`set_menu_language`)
            menu::install(app.handle(), "fr");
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
            commands::library_timeline,
            commands::library_card,
            commands::library_ensure_inbox,
            commands::canvas_send_items,
            commands::library_containers,
            commands::library_canvases_sharing,
            commands::canvas_create,
            commands::canvas_rename,
            commands::canvas_move,
            commands::canvas_duplicate,
            commands::canvas_delete,
            commands::canvas_export_markdown,
            commands::canvas_import_markdown,
            commands::canvas_set_icon,
            commands::canvas_set_color,
            commands::canvas_open,
            commands::canvas_scene,
            commands::canvas_edit,
            commands::canvas_refresh,
            commands::canvas_undo,
            commands::canvas_redo,
            commands::canvas_end_group,
            commands::canvas_inspect,
            commands::markdown_blocks,
            commands::markdown_apply,
            commands::canvas_close,
            commands::canvas_save,
            export::canvas_export_image,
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
            menu::set_menu_language,
            capture::capture_submit,
            capture::capture_cancel,
            capture::capture_open,
            capture::capture_status,
            capture::capture_check_shortcut,
            capture::capture_pending,
            capture::capture_log,
            mcp::mcp_status,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Nuvora")
        .run(|app, event| match event {
            tauri::RunEvent::ExitRequested { code, .. } => relaunch::exit_requested(code),
            tauri::RunEvent::Exit => {
                commands::save_on_exit(&app.state::<commands::LibraryState>());
                relaunch::on_exit(app);
            }
            // Fenêtre principale fermée : l'app se termine, même si la fenêtre de capture existe encore (masquée).
            // Sans ça, Nuvora restait ouvert sans aucune fenêtre après une première capture.
            tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } if label == "main" => app.exit(0),
            _ => {}
        });
}
