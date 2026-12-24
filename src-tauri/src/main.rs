#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod transcripts;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        // a second launch focuses the window that is already open
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .invoke_handler(tauri::generate_handler![
            transcripts::transcripts_dir,
            transcripts::list_transcripts,
            transcripts::read_usage
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
