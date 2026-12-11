pub mod backup;
pub mod clipboard;
pub mod commands;
pub mod db;
pub mod tray;

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tauri::Manager;

pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub paused: AtomicBool,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--autostart"]),
        ))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = db::open(&dir.join("memo.db"))?;
            if let Ok(doc) = app.path().document_dir() {
                let _ = backup::auto_if_needed(&conn, &doc.join(backup::DIR_NAME));
            }
            {
                let now = db::now_ms();
                let _ = db::purge_old_clips(&conn, now);
            }
            app.manage(Arc::new(AppState { db: Mutex::new(conn), paused: AtomicBool::new(false) }));
            tray::setup(app.handle())?;
            clipboard::spawn(app.handle().clone());
            let janitor = app.state::<Arc<AppState>>().inner().clone();
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(24 * 60 * 60));
                if let Ok(conn) = janitor.db.lock() {
                    if let Ok(doc) = handle.path().document_dir() {
                        let _ = backup::auto_if_needed(&conn, &doc.join(backup::DIR_NAME));
                    }
                    let _ = db::purge_old_clips(&conn, db::now_ms());
                }
            });
            if !std::env::args().any(|a| a == "--autostart") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::notes_list,
            commands::note_create,
            commands::note_update_text,
            commands::note_set_color,
            commands::note_set_pinned,
            commands::note_set_category,
            commands::note_delete,
            commands::notes_reorder,
            commands::task_create,
            commands::task_update_text,
            commands::task_set_done,
            commands::task_set_due,
            commands::task_delete,
            commands::categories_list,
            commands::category_create,
            commands::category_rename,
            commands::category_delete,
            commands::clips_list,
            commands::clip_set_pinned,
            commands::clip_delete,
            commands::clipboard_write,
            commands::get_status,
            commands::set_paused,
            commands::autostart_is_enabled,
            commands::autostart_set,
            commands::quickadd_save,
            commands::backup_list,
            commands::backup_export,
            commands::backup_import,
            commands::backup_delete,
            commands::backup_open_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
