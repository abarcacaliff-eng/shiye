use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, Wry};

use crate::AppState;

pub struct TrayHandles {
    toggle: MenuItem<Wry>,
}

pub fn sync_toggle_label(app: &AppHandle, paused: bool) {
    if let Some(h) = app.try_state::<TrayHandles>() {
        let _ = h.toggle.set_text(if paused { "恢复记录" } else { "暂停记录" });
    }
}

fn show(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "暂停记录", true, None::<&str>)?;
    let open_clips = MenuItem::with_id(app, "open_clips", "打开剪贴板", true, None::<&str>)?;
    let add_note = MenuItem::with_id(app, "add_note", "添加便签文本", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出程序", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&toggle, &open_clips, &add_note, &PredefinedMenuItem::separator(app)?, &quit],
    )?;

    // 启动时图标必须存在（Task 1 的 npx tauri icon 已生成）
    let icon = app
        .default_window_icon()
        .cloned()
        .expect("应用图标缺失，先跑 npx tauri icon");

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => {
                let state = app.state::<Arc<AppState>>();
                let next = !state.paused.load(Ordering::Relaxed);
                state.paused.store(next, Ordering::Relaxed);
                sync_toggle_label(app, next);
                let _ = app.emit("paused-changed", next);
            }
            "open_clips" => {
                show(app, "main");
                let _ = app.emit("open-clips", ());
            }
            "add_note" => show(app, "quickadd"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle(), "main");
            }
        })
        .build(app)?;

    app.manage(TrayHandles { toggle });

    if app.get_webview_window("quickadd").is_none() {
        tauri::WebviewWindowBuilder::new(app, "quickadd", WebviewUrl::App("quickadd.html".into()))
            .title("添加便签文本")
            .inner_size(420.0, 220.0)
            .resizable(false)
            .always_on_top(true)
            .visible(false)
            .build()?;
    }
    Ok(())
}
