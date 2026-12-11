use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::backup;
use crate::db;
use crate::AppState;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn parse_id(s: &str) -> CmdResult<i64> {
    s.parse::<i64>().map_err(|_| format!("无效的编号：{s}"))
}

fn parse_opt_id(s: &Option<String>) -> CmdResult<Option<i64>> {
    match s {
        None => Ok(None),
        Some(v) if v.is_empty() => Ok(None),
        Some(v) => Ok(Some(parse_id(v)?)),
    }
}

fn lock<'a>(state: &'a State<'_, Arc<AppState>>) -> CmdResult<std::sync::MutexGuard<'a, rusqlite::Connection>> {
    state.db.lock().map_err(err)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteDto {
    id: String,
    title: String,
    body: String,
    created_at: i64,
    updated_at: i64,
    pinned: bool,
    color: String,
    category_id: Option<String>,
    sort_order: i64,
    tasks: Vec<TaskDto>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDto {
    id: String,
    text: String,
    done: bool,
    created_at: i64,
    due: Option<String>,
}

#[derive(serde::Serialize)]
pub struct CategoryDto {
    id: String,
    name: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipDto {
    id: String,
    text: String,
    copied_at: i64,
    pinned: bool,
}

#[derive(serde::Serialize)]
pub struct StatusDto {
    paused: bool,
}

impl From<db::Task> for TaskDto {
    fn from(t: db::Task) -> Self {
        TaskDto {
            id: t.id.to_string(),
            text: t.text,
            done: t.done,
            created_at: t.created_at,
            due: t.due,
        }
    }
}

impl From<db::Note> for NoteDto {
    fn from(n: db::Note) -> Self {
        NoteDto {
            id: n.id.to_string(),
            title: n.title,
            body: n.body,
            created_at: n.created_at,
            updated_at: n.updated_at,
            pinned: n.pinned,
            color: n.color,
            category_id: n.category_id.map(|v| v.to_string()),
            sort_order: n.sort_order,
            tasks: n.tasks.into_iter().map(TaskDto::from).collect(),
        }
    }
}

impl From<db::Category> for CategoryDto {
    fn from(c: db::Category) -> Self {
        CategoryDto { id: c.id.to_string(), name: c.name }
    }
}

impl From<db::Clip> for ClipDto {
    fn from(c: db::Clip) -> Self {
        ClipDto { id: c.id.to_string(), text: c.text, copied_at: c.copied_at, pinned: c.pinned }
    }
}

#[tauri::command]
pub fn notes_list(state: State<'_, Arc<AppState>>) -> CmdResult<Vec<NoteDto>> {
    let conn = lock(&state)?;
    Ok(db::list_notes(&conn).map_err(err)?.into_iter().map(NoteDto::from).collect())
}

#[tauri::command]
pub fn note_create(
    state: State<'_, Arc<AppState>>,
    text: String,
    color: String,
    category_id: Option<String>,
) -> CmdResult<NoteDto> {
    let conn = lock(&state)?;
    let cat = parse_opt_id(&category_id)?;
    Ok(db::create_note(&conn, &text, &color, cat, db::now_ms()).map_err(err)?.into())
}

#[tauri::command]
pub fn note_update_text(state: State<'_, Arc<AppState>>, id: String, text: String) -> CmdResult<NoteDto> {
    let conn = lock(&state)?;
    Ok(db::update_note_text(&conn, parse_id(&id)?, &text, db::now_ms()).map_err(err)?.into())
}

#[tauri::command]
pub fn note_set_color(state: State<'_, Arc<AppState>>, id: String, color: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_note_color(&conn, parse_id(&id)?, &color).map_err(err)
}

#[tauri::command]
pub fn note_set_pinned(state: State<'_, Arc<AppState>>, id: String, pinned: bool) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_note_pinned(&conn, parse_id(&id)?, pinned).map_err(err)
}

#[tauri::command]
pub fn note_set_category(state: State<'_, Arc<AppState>>, id: String, category_id: Option<String>) -> CmdResult<()> {
    let conn = lock(&state)?;
    let cat = parse_opt_id(&category_id)?;
    db::set_note_category(&conn, parse_id(&id)?, cat).map_err(err)
}

#[tauri::command]
pub fn note_delete(state: State<'_, Arc<AppState>>, id: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::delete_note(&conn, parse_id(&id)?).map_err(err)
}

#[tauri::command]
pub fn notes_reorder(state: State<'_, Arc<AppState>>, ids: Vec<String>) -> CmdResult<()> {
    let parsed: CmdResult<Vec<i64>> = ids.iter().map(|s| parse_id(s)).collect();
    let conn = lock(&state)?;
    db::reorder_notes(&conn, &parsed?).map_err(err)
}

#[tauri::command]
pub fn task_create(state: State<'_, Arc<AppState>>, note_id: String, text: String) -> CmdResult<TaskDto> {
    let conn = lock(&state)?;
    Ok(db::create_task(&conn, parse_id(&note_id)?, &text, db::now_ms()).map_err(err)?.into())
}

#[tauri::command]
pub fn task_update_text(state: State<'_, Arc<AppState>>, id: String, text: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::update_task_text(&conn, parse_id(&id)?, &text, db::now_ms()).map_err(err)
}

#[tauri::command]
pub fn task_set_done(state: State<'_, Arc<AppState>>, id: String, done: bool) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_task_done(&conn, parse_id(&id)?, done).map_err(err)
}

#[tauri::command]
pub fn task_set_due(state: State<'_, Arc<AppState>>, id: String, due: Option<String>) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_task_due(&conn, parse_id(&id)?, due.as_deref(), db::now_ms()).map_err(err)
}

#[tauri::command]
pub fn task_delete(state: State<'_, Arc<AppState>>, id: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::delete_task(&conn, parse_id(&id)?, db::now_ms()).map_err(err)
}

#[tauri::command]
pub fn categories_list(state: State<'_, Arc<AppState>>) -> CmdResult<Vec<CategoryDto>> {
    let conn = lock(&state)?;
    Ok(db::list_categories(&conn).map_err(err)?.into_iter().map(CategoryDto::from).collect())
}

#[tauri::command]
pub fn category_create(state: State<'_, Arc<AppState>>, name: String) -> CmdResult<CategoryDto> {
    let conn = lock(&state)?;
    Ok(db::create_category(&conn, &name, db::now_ms()).map_err(err)?.into())
}

#[tauri::command]
pub fn category_rename(state: State<'_, Arc<AppState>>, id: String, name: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::rename_category(&conn, parse_id(&id)?, &name).map_err(err)
}

#[tauri::command]
pub fn category_delete(state: State<'_, Arc<AppState>>, id: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::delete_category(&conn, parse_id(&id)?).map_err(err)
}

#[tauri::command]
pub fn clips_list(state: State<'_, Arc<AppState>>) -> CmdResult<Vec<ClipDto>> {
    let conn = lock(&state)?;
    Ok(db::list_clips(&conn).map_err(err)?.into_iter().map(ClipDto::from).collect())
}

#[tauri::command]
pub fn clip_set_pinned(state: State<'_, Arc<AppState>>, id: String, pinned: bool) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::set_clip_pinned(&conn, parse_id(&id)?, pinned).map_err(err)
}

#[tauri::command]
pub fn clip_delete(state: State<'_, Arc<AppState>>, id: String) -> CmdResult<()> {
    let conn = lock(&state)?;
    db::delete_clip(&conn, parse_id(&id)?).map_err(err)
}

#[tauri::command]
pub fn clipboard_write(text: String) -> CmdResult<()> {
    crate::clipboard::write_text(&text)
}

#[tauri::command]
pub fn get_status(state: State<'_, Arc<AppState>>) -> CmdResult<StatusDto> {
    Ok(StatusDto { paused: state.paused.load(Ordering::Relaxed) })
}

#[tauri::command]
pub fn set_paused(app: AppHandle, state: State<'_, Arc<AppState>>, paused: bool) -> CmdResult<()> {
    state.paused.store(paused, Ordering::Relaxed);
    crate::tray::sync_toggle_label(&app, paused);
    app.emit("paused-changed", paused).map_err(err)
}

#[tauri::command]
pub fn autostart_is_enabled(app: AppHandle) -> CmdResult<bool> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(err)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> CmdResult<()> {
    use tauri_plugin_autostart::ManagerExt;
    let m = app.autolaunch();
    if enabled { m.enable() } else { m.disable() }.map_err(err)
}

#[tauri::command]
pub fn quickadd_save(app: AppHandle, state: State<'_, Arc<AppState>>, text: String) -> CmdResult<NoteDto> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("内容是空的".into());
    }
    let note = {
        let conn = lock(&state)?;
        db::create_note(&conn, &text, "yellow", None, db::now_ms()).map_err(err)?
    };
    if let Some(w) = app.get_webview_window("quickadd") {
        let _ = w.hide();
    }
    Ok(note.into())
}

fn backup_dir(app: &AppHandle) -> CmdResult<std::path::PathBuf> {
    Ok(app.path().document_dir().map_err(err)?.join(backup::DIR_NAME))
}

#[tauri::command]
pub fn backup_list(app: AppHandle) -> CmdResult<Vec<backup::BackupInfo>> {
    backup::list(&backup_dir(&app)?)
}

#[tauri::command]
pub fn backup_export(app: AppHandle, state: State<'_, Arc<AppState>>) -> CmdResult<backup::BackupInfo> {
    let dir = backup_dir(&app)?;
    let conn = lock(&state)?;
    backup::write(&conn, &dir, "manual")
}

#[tauri::command]
pub fn backup_import(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    name: String,
    mode: String,
) -> CmdResult<backup::ImportSummary> {
    let dir = backup_dir(&app)?;
    let conn = lock(&state)?;
    backup::import(&conn, &dir, &name, &mode)
}

#[tauri::command]
pub fn backup_delete(app: AppHandle, name: String) -> CmdResult<()> {
    backup::delete(&backup_dir(&app)?, &name)
}

#[tauri::command]
pub fn backup_open_dir(app: AppHandle) -> CmdResult<()> {
    let dir = backup_dir(&app)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    std::process::Command::new("explorer").arg(&dir).spawn().map_err(err)?;
    Ok(())
}
