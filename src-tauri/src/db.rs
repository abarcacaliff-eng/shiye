use rusqlite::{params, Connection, OptionalExtension, Result};
use std::collections::HashMap;

pub const MAX_CLIP_CHARS: usize = 100_000;
pub const CLIP_KEEP_MS: i64 = 30 * 24 * 60 * 60 * 1000;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn open(path: &std::path::Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
        CREATE TABLE IF NOT EXISTS categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            pinned INTEGER NOT NULL DEFAULT 0,
            color TEXT NOT NULL DEFAULT 'yellow',
            category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
            sort_order INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS tasks (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
            position INTEGER NOT NULL DEFAULT 0,
            text TEXT NOT NULL,
            done INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            due TEXT
        );
        CREATE TABLE IF NOT EXISTS clips (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            text TEXT NOT NULL,
            copied_at INTEGER NOT NULL,
            pinned INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_tasks_note ON tasks(note_id);
        CREATE INDEX IF NOT EXISTS idx_clips_time ON clips(copied_at);",
    )
}

/// 标题 = 第一条非空行；正文 = 这一行之后的内容原样保留（空行不丢）。
pub fn split_note_text(text: &str) -> (String, String) {
    let text = text.replace("\r\n", "\n");
    let mut offset = 0usize;
    for line in text.split('\n') {
        if !line.trim().is_empty() {
            let rest = offset + line.len() + 1;
            let title = line.trim().to_string();
            let body = if rest >= text.len() { String::new() } else { text[rest..].to_string() };
            return (title, body);
        }
        offset += line.len() + 1;
    }
    (String::new(), String::new())
}

#[derive(Debug, Clone)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub pinned: bool,
    pub color: String,
    pub category_id: Option<i64>,
    pub sort_order: i64,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub id: i64,
    pub note_id: i64,
    pub position: i64,
    pub text: String,
    pub done: bool,
    pub created_at: i64,
    pub due: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct Clip {
    pub id: i64,
    pub text: String,
    pub copied_at: i64,
    pub pinned: bool,
}

fn row_note(r: &rusqlite::Row) -> Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        title: r.get(1)?,
        body: r.get(2)?,
        created_at: r.get(3)?,
        updated_at: r.get(4)?,
        pinned: r.get::<_, i64>(5)? != 0,
        color: r.get(6)?,
        category_id: r.get(7)?,
        sort_order: r.get(8)?,
        tasks: Vec::new(),
    })
}

fn row_task(r: &rusqlite::Row) -> Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        note_id: r.get(1)?,
        position: r.get(2)?,
        text: r.get(3)?,
        done: r.get::<_, i64>(4)? != 0,
        created_at: r.get(5)?,
        due: r.get(6)?,
    })
}

const NOTE_COLS: &str =
    "id, title, body, created_at, updated_at, pinned, color, category_id, sort_order";
const TASK_COLS: &str = "id, note_id, position, text, done, created_at, due";

pub fn list_notes(conn: &Connection) -> Result<Vec<Note>> {
    let mut stmt = conn.prepare(&format!("SELECT {NOTE_COLS} FROM notes ORDER BY sort_order ASC, id ASC"))?;
    let mut notes: Vec<Note> = stmt.query_map([], row_note)?.collect::<Result<Vec<_>>>()?;

    let mut tstmt = conn.prepare(&format!("SELECT {TASK_COLS} FROM tasks ORDER BY note_id ASC, position ASC, id ASC"))?;
    let tasks = tstmt.query_map([], row_task)?.collect::<Result<Vec<_>>>()?;

    let slot: HashMap<i64, usize> = notes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    for t in tasks {
        if let Some(i) = slot.get(&t.note_id).copied() {
            notes[i].tasks.push(t);
        }
    }
    Ok(notes)
}

pub fn get_note(conn: &Connection, id: i64) -> Result<Option<Note>> {
    Ok(list_notes(conn)?.into_iter().find(|n| n.id == id))
}

fn need_note(conn: &Connection, id: i64) -> Result<Note> {
    get_note(conn, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

pub fn create_note(conn: &Connection, text: &str, color: &str, category_id: Option<i64>, now: i64) -> Result<Note> {
    let (title, body) = split_note_text(text);
    let next: i64 = conn.query_row("SELECT COALESCE(MAX(sort_order), -1) + 1 FROM notes", [], |r| r.get(0))?;
    conn.execute(
        "INSERT INTO notes (title, body, created_at, updated_at, pinned, color, category_id, sort_order)
         VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7)",
        params![title, body, now, now, color, category_id, next],
    )?;
    need_note(conn, conn.last_insert_rowid())
}

pub fn update_note_text(conn: &Connection, id: i64, text: &str, now: i64) -> Result<Note> {
    let (title, body) = split_note_text(text);
    conn.execute(
        "UPDATE notes SET title = ?1, body = ?2, updated_at = ?3 WHERE id = ?4",
        params![title, body, now, id],
    )?;
    need_note(conn, id)
}

pub fn set_note_color(conn: &Connection, id: i64, color: &str) -> Result<()> {
    conn.execute("UPDATE notes SET color = ?1 WHERE id = ?2", params![color, id])?;
    Ok(())
}

pub fn set_note_pinned(conn: &Connection, id: i64, pinned: bool) -> Result<()> {
    conn.execute("UPDATE notes SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
    Ok(())
}

pub fn set_note_category(conn: &Connection, id: i64, category_id: Option<i64>) -> Result<()> {
    conn.execute("UPDATE notes SET category_id = ?1 WHERE id = ?2", params![category_id, id])?;
    Ok(())
}

pub fn delete_note(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn reorder_notes(conn: &Connection, ids: &[i64]) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    for (i, id) in ids.iter().enumerate() {
        tx.execute("UPDATE notes SET sort_order = ?1 WHERE id = ?2", params![i as i64, id])?;
    }
    tx.commit()
}

pub fn get_task(conn: &Connection, id: i64) -> Result<Option<Task>> {
    conn.query_row(&format!("SELECT {TASK_COLS} FROM tasks WHERE id = ?1"), params![id], row_task)
        .optional()
}

fn need_task(conn: &Connection, id: i64) -> Result<Task> {
    get_task(conn, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

fn touch_note(conn: &Connection, note_id: i64, now: i64) -> Result<()> {
    conn.execute("UPDATE notes SET updated_at = ?1 WHERE id = ?2", params![now, note_id])?;
    Ok(())
}

fn touch_note_of_task(conn: &Connection, task_id: i64, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE notes SET updated_at = ?1 WHERE id = (SELECT note_id FROM tasks WHERE id = ?2)",
        params![now, task_id],
    )?;
    Ok(())
}

pub fn create_task(conn: &Connection, note_id: i64, text: &str, now: i64) -> Result<Task> {
    let pos: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM tasks WHERE note_id = ?1",
        params![note_id],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO tasks (note_id, position, text, done, created_at, due) VALUES (?1, ?2, ?3, 0, ?4, NULL)",
        params![note_id, pos, text, now],
    )?;
    let id = conn.last_insert_rowid();
    touch_note(conn, note_id, now)?;
    need_task(conn, id)
}

pub fn update_task_text(conn: &Connection, id: i64, text: &str, now: i64) -> Result<()> {
    conn.execute("UPDATE tasks SET text = ?1 WHERE id = ?2", params![text, id])?;
    touch_note_of_task(conn, id, now)
}

pub fn set_task_done(conn: &Connection, id: i64, done: bool) -> Result<()> {
    conn.execute("UPDATE tasks SET done = ?1 WHERE id = ?2", params![done as i64, id])?;
    Ok(())
}

pub fn set_task_due(conn: &Connection, id: i64, due: Option<&str>, now: i64) -> Result<()> {
    conn.execute("UPDATE tasks SET due = ?1 WHERE id = ?2", params![due, id])?;
    touch_note_of_task(conn, id, now)
}

pub fn delete_task(conn: &Connection, id: i64, now: i64) -> Result<()> {
    touch_note_of_task(conn, id, now)?;
    conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn list_categories(conn: &Connection) -> Result<Vec<Category>> {
    let mut stmt = conn.prepare("SELECT id, name, created_at FROM categories ORDER BY created_at ASC, id ASC")?;
    let rows = stmt.query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, created_at: r.get(2)? }))?;
    rows.collect()
}

pub fn create_category(conn: &Connection, name: &str, now: i64) -> Result<Category> {
    conn.execute("INSERT INTO categories (name, created_at) VALUES (?1, ?2)", params![name, now])?;
    let id = conn.last_insert_rowid();
    Ok(Category { id, name: name.to_string(), created_at: now })
}

pub fn rename_category(conn: &Connection, id: i64, name: &str) -> Result<()> {
    conn.execute("UPDATE categories SET name = ?1 WHERE id = ?2", params![name, id])?;
    Ok(())
}

pub fn delete_category(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM categories WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn list_clips(conn: &Connection) -> Result<Vec<Clip>> {
    let mut stmt = conn.prepare("SELECT id, text, copied_at, pinned FROM clips ORDER BY copied_at DESC, id DESC")?;
    let rows = stmt.query_map([], |r| {
        Ok(Clip { id: r.get(0)?, text: r.get(1)?, copied_at: r.get(2)?, pinned: r.get::<_, i64>(3)? != 0 })
    })?;
    rows.collect()
}

/// 返回 true 表示这条内容被写进了库（新建或刷新时间）。
pub fn record_clip(conn: &Connection, text: &str, now: i64) -> Result<bool> {
    if text.is_empty() || text.chars().count() > MAX_CLIP_CHARS {
        return Ok(false);
    }
    let last: Option<(i64, String)> = conn
        .query_row("SELECT id, text FROM clips ORDER BY copied_at DESC, id DESC LIMIT 1", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    if let Some((id, last_text)) = last {
        if last_text == text {
            conn.execute("UPDATE clips SET copied_at = ?1 WHERE id = ?2", params![now, id])?;
            return Ok(true);
        }
    }
    conn.execute("INSERT INTO clips (text, copied_at, pinned) VALUES (?1, ?2, 0)", params![text, now])?;
    Ok(true)
}

pub fn set_clip_pinned(conn: &Connection, id: i64, pinned: bool) -> Result<()> {
    conn.execute("UPDATE clips SET pinned = ?1 WHERE id = ?2", params![pinned as i64, id])?;
    Ok(())
}

pub fn delete_clip(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM clips WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn purge_old_clips(conn: &Connection, now: i64) -> Result<usize> {
    conn.execute("DELETE FROM clips WHERE pinned = 0 AND copied_at < ?1", params![now - CLIP_KEEP_MS])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        conn
    }

    #[test]
    fn split_keeps_blank_lines_between_title_and_body() {
        assert_eq!(split_note_text("标题\n\n正文"), ("标题".into(), "\n正文".into()));
        assert_eq!(split_note_text("标题"), ("标题".into(), "".into()));
        assert_eq!(split_note_text("  \n标题\n正文"), ("标题".into(), "正文".into()));
        assert_eq!(split_note_text("   \n\n "), ("".into(), "".into()));
    }

    #[test]
    fn create_note_splits_text_and_appends_sort_order() {
        let conn = mem();
        let a = create_note(&conn, "甲\n正文甲", "yellow", None, 1000).unwrap();
        let b = create_note(&conn, "乙", "green", None, 2000).unwrap();
        assert_eq!((a.title.as_str(), a.body.as_str()), ("甲", "正文甲"));
        assert_eq!((a.created_at, a.updated_at, a.pinned), (1000, 1000, false));
        assert!(b.sort_order > a.sort_order);
    }

    #[test]
    fn only_content_changes_touch_updated_at() {
        let conn = mem();
        let n = create_note(&conn, "甲", "yellow", None, 1000).unwrap();
        set_note_color(&conn, n.id, "blue").unwrap();
        set_note_pinned(&conn, n.id, true).unwrap();
        set_note_category(&conn, n.id, None).unwrap();
        let after = get_note(&conn, n.id).unwrap().unwrap();
        assert_eq!(after.updated_at, 1000);
        assert_eq!((after.color.as_str(), after.pinned), ("blue", true));

        let after = update_note_text(&conn, n.id, "甲改", 3000).unwrap();
        assert_eq!((after.title.as_str(), after.updated_at), ("甲改", 3000));
    }

    #[test]
    fn deleting_note_deletes_its_tasks() {
        let conn = mem();
        let n = create_note(&conn, "甲", "yellow", None, 1000).unwrap();
        create_task(&conn, n.id, "任务一", 1000).unwrap();
        delete_note(&conn, n.id).unwrap();
        assert!(list_notes(&conn).unwrap().is_empty());
        assert_eq!(conn.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn deleting_category_keeps_notes_as_uncategorized() {
        let conn = mem();
        let c = create_category(&conn, "日程", 1000).unwrap();
        let n = create_note(&conn, "甲", "yellow", Some(c.id), 1000).unwrap();
        delete_category(&conn, c.id).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().category_id, None);
        assert!(list_categories(&conn).unwrap().is_empty());
    }

    #[test]
    fn reorder_notes_persists_order() {
        let conn = mem();
        let a = create_note(&conn, "甲", "yellow", None, 1000).unwrap();
        let b = create_note(&conn, "乙", "yellow", None, 1000).unwrap();
        let c = create_note(&conn, "丙", "yellow", None, 1000).unwrap();
        reorder_notes(&conn, &[c.id, a.id, b.id]).unwrap();
        let ids: Vec<i64> = list_notes(&conn).unwrap().into_iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![c.id, a.id, b.id]);
    }

    #[test]
    fn task_done_does_not_touch_note_but_edits_do() {
        let conn = mem();
        let n = create_note(&conn, "甲", "yellow", None, 1000).unwrap();
        let t = create_task(&conn, n.id, "任务一", 1100).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().updated_at, 1100);

        set_task_done(&conn, t.id, true).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().updated_at, 1100);
        assert!(get_task(&conn, t.id).unwrap().unwrap().done);

        set_task_due(&conn, t.id, Some("2026-12-20"), 1200).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().updated_at, 1200);

        update_task_text(&conn, t.id, "任务改", 1300).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().updated_at, 1300);

        delete_task(&conn, t.id, 1400).unwrap();
        assert_eq!(get_note(&conn, n.id).unwrap().unwrap().updated_at, 1400);
        assert!(get_note(&conn, n.id).unwrap().unwrap().tasks.is_empty());
    }

    #[test]
    fn record_clip_skips_empty_and_over_limit() {
        let conn = mem();
        assert!(!record_clip(&conn, "", 1000).unwrap());
        let big = "字".repeat(MAX_CLIP_CHARS + 1);
        assert!(!record_clip(&conn, &big, 1000).unwrap());
        assert!(list_clips(&conn).unwrap().is_empty());
        assert!(record_clip(&conn, &"字".repeat(MAX_CLIP_CHARS), 1000).unwrap());
        assert_eq!(list_clips(&conn).unwrap().len(), 1);
    }

    #[test]
    fn record_clip_dedupes_consecutive_same_text() {
        let conn = mem();
        assert!(record_clip(&conn, "同一段", 1000).unwrap());
        assert!(record_clip(&conn, "同一段", 2000).unwrap());
        let clips = list_clips(&conn).unwrap();
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].copied_at, 2000);

        record_clip(&conn, "别的", 3000).unwrap();
        record_clip(&conn, "同一段", 4000).unwrap();
        assert_eq!(list_clips(&conn).unwrap().len(), 3);
    }

    #[test]
    fn purge_removes_old_unpinned_clips_only() {
        let conn = mem();
        record_clip(&conn, "旧的", 1000).unwrap();
        record_clip(&conn, "新的", 1000 + CLIP_KEEP_MS).unwrap();
        let old_id = list_clips(&conn).unwrap().iter().find(|c| c.text == "旧的").unwrap().id;
        set_clip_pinned(&conn, old_id, true).unwrap();

        let removed = purge_old_clips(&conn, 1000 + CLIP_KEEP_MS).unwrap();
        assert_eq!(removed, 0);

        let removed = purge_old_clips(&conn, 1000 + CLIP_KEEP_MS + 1).unwrap();
        assert_eq!(removed, 0, "被固定的不删");

        record_clip(&conn, "更旧的", 1).unwrap();
        let removed = purge_old_clips(&conn, 1000 + CLIP_KEEP_MS + 1).unwrap();
        assert_eq!(removed, 1);
        let texts: Vec<String> = list_clips(&conn).unwrap().into_iter().map(|c| c.text).collect();
        assert_eq!(texts, vec!["新的".to_string(), "旧的".to_string()]);
    }
}
