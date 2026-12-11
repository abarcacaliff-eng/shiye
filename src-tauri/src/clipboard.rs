use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

use crate::{db, AppState};

pub fn write_text(text: &str) -> Result<(), String> {
    clipboard_win::set_clipboard_string(text).map_err(|e| e.to_string())
}

fn record(app: &AppHandle, state: &Arc<AppState>, text: &str) {
    let written = match state.db.lock() {
        Ok(conn) => db::record_clip(&conn, text, db::now_ms()).unwrap_or(false),
        Err(_) => false,
    };
    if written {
        let _ = app.emit("clips-changed", ());
    }
}

pub fn spawn(app: AppHandle) {
    let state = app.state::<Arc<AppState>>().inner().clone();
    std::thread::spawn(move || {
        let mut monitor = match clipboard_win::monitor::Monitor::new() {
            Ok(m) => m,
            Err(e) => {
                eprintln!("[clipboard] 监听器起不来：{e}");
                return;
            }
        };
        loop {
            match monitor.recv() {
                Ok(true) => {}
                Ok(false) => break,
                Err(e) => {
                    eprintln!("[clipboard] 监听出错：{e}");
                    break;
                }
            }
            if state.paused.load(Ordering::Relaxed) {
                continue;
            }
            let Ok(text) = clipboard_win::get_clipboard_string() else { continue };
            record(&app, &state, &text);
        }
    });
}
