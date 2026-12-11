use crate::db;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: i64 = 1;
pub const DIR_NAME: &str = "拾页备份";
pub const AUTO_KEEP: usize = 10;
const PREFIX: &str = "拾页备份-";
const COLORS: [&str; 5] = ["yellow", "green", "blue", "pink", "white"];

type BResult<T> = std::result::Result<T, String>;

fn io(e: std::io::Error) -> String {
    format!("读写备份文件失败：{e}")
}

fn sql(e: rusqlite::Error) -> String {
    format!("数据库操作失败：{e}")
}

fn js(e: serde_json::Error) -> String {
    format!("备份文件格式不对：{e}")
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub app: String,
    pub version: i64,
    pub exported_at: i64,
    pub kind: String,
    #[serde(default)]
    pub categories: Vec<CategoryRec>,
    #[serde(default)]
    pub notes: Vec<NoteRec>,
    #[serde(default)]
    pub clips: Vec<ClipRec>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRec {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRec {
    pub id: i64,
    pub position: i64,
    pub text: String,
    pub done: bool,
    pub created_at: i64,
    #[serde(default)]
    pub due: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteRec {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub pinned: bool,
    pub color: String,
    #[serde(default)]
    pub category_id: Option<i64>,
    pub sort_order: i64,
    #[serde(default)]
    pub tasks: Vec<TaskRec>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipRec {
    pub id: i64,
    pub text: String,
    pub copied_at: i64,
    pub pinned: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub kind: String,
    pub exported_at: i64,
    pub size: u64,
    pub categories: usize,
    pub notes: usize,
    pub tasks: usize,
    pub clips: usize,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub mode: String,
    pub categories: usize,
    pub notes: usize,
    pub tasks: usize,
    pub clips: usize,
    pub skipped: usize,
    pub safety_backup: Option<String>,
}

// 本机时间用系统接口直接取，省掉引入日期库（也就不会因为缺依赖而编不过）。
#[repr(C)]
struct LocalTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    millis: u16,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(out: *mut LocalTime);
}

fn local_time() -> LocalTime {
    let mut t = LocalTime {
        year: 1970,
        month: 1,
        day_of_week: 0,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
        millis: 0,
    };
    unsafe { GetLocalTime(&mut t) };
    t
}

fn stamp() -> String {
    let t = local_time();
    format!(
        "{:04}-{:02}-{:02}-{:02}{:02}{:02}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

fn today() -> String {
    let t = local_time();
    format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
}

/// 只认本程序自己生成的文件名，返回（类型，日期）。别的名字一律不碰。
fn parse_name(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix(PREFIX)?.strip_suffix(".json")?;
    let (kind, rest) = match rest.strip_prefix("自动-") {
        Some(r) => ("auto", r),
        None => match rest.strip_prefix("还原前-") {
            Some(r) => ("preRestore", r),
            None => ("manual", rest),
        },
    };
    let head = rest.get(..17)?;
    let b = head.as_bytes();
    let digits = |mut range: std::ops::Range<usize>| range.all(|i| b.get(i).is_some_and(u8::is_ascii_digit));
    let ok = digits(0..4)
        && b[4] == b'-'
        && digits(5..7)
        && b[7] == b'-'
        && digits(8..10)
        && b[10] == b'-'
        && digits(11..17);
    if !ok {
        return None;
    }
    let tail = &rest[17..];
    let tail_ok = tail.is_empty()
        || (tail.starts_with('-') && tail.len() <= 4 && tail[1..].chars().all(|c| c.is_ascii_digit()));
    if !tail_ok {
        return None;
    }
    Some((kind.to_string(), head[..10].to_string()))
}

fn safe_path(dir: &Path, name: &str) -> BResult<PathBuf> {
    if name.contains('/') || name.contains('\\') || name.contains(':') || name.contains("..") {
        return Err("备份文件名不合法".into());
    }
    if parse_name(name).is_none() {
        return Err("备份文件名不合法".into());
    }
    Ok(dir.join(name))
}

fn fix_color(c: &str) -> &str {
    if COLORS.contains(&c) {
        c
    } else {
        "yellow"
    }
}

pub fn snapshot(conn: &Connection, kind: &str) -> BResult<BackupFile> {
    let categories = db::list_categories(conn)
        .map_err(sql)?
        .into_iter()
        .map(|c| CategoryRec { id: c.id, name: c.name, created_at: c.created_at })
        .collect();
    let notes = db::list_notes(conn)
        .map_err(sql)?
        .into_iter()
        .map(|n| NoteRec {
            id: n.id,
            title: n.title,
            body: n.body,
            created_at: n.created_at,
            updated_at: n.updated_at,
            pinned: n.pinned,
            color: n.color,
            category_id: n.category_id,
            sort_order: n.sort_order,
            tasks: n
                .tasks
                .into_iter()
                .map(|t| TaskRec {
                    id: t.id,
                    position: t.position,
                    text: t.text,
                    done: t.done,
                    created_at: t.created_at,
                    due: t.due,
                })
                .collect(),
        })
        .collect();
    let clips = db::list_clips(conn)
        .map_err(sql)?
        .into_iter()
        .map(|c| ClipRec { id: c.id, text: c.text, copied_at: c.copied_at, pinned: c.pinned })
        .collect();
    Ok(BackupFile {
        app: "shiye".into(),
        version: FORMAT_VERSION,
        exported_at: db::now_ms(),
        kind: kind.to_string(),
        categories,
        notes,
        clips,
    })
}

fn info_of(name: &str, data: &BackupFile, size: u64) -> BackupInfo {
    BackupInfo {
        name: name.to_string(),
        kind: data.kind.clone(),
        exported_at: data.exported_at,
        size,
        categories: data.categories.len(),
        notes: data.notes.len(),
        tasks: data.notes.iter().map(|n| n.tasks.len()).sum(),
        clips: data.clips.len(),
    }
}

fn write_data(dir: &Path, data: &BackupFile) -> BResult<BackupInfo> {
    std::fs::create_dir_all(dir).map_err(io)?;
    let tag = match data.kind.as_str() {
        "auto" => "自动-",
        "preRestore" => "还原前-",
        _ => "",
    };
    let base = format!("{PREFIX}{tag}{}.json", stamp());
    let mut name = base.clone();
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{}-{n}.json", base.trim_end_matches(".json"));
        n += 1;
    }
    let path = dir.join(&name);
    let text = serde_json::to_string_pretty(data).map_err(js)?;
    std::fs::write(&path, text).map_err(io)?;
    let size = std::fs::metadata(&path).map_err(io)?.len();
    Ok(info_of(&name, data, size))
}

pub fn write(conn: &Connection, dir: &Path, kind: &str) -> BResult<BackupInfo> {
    write_data(dir, &snapshot(conn, kind)?)
}

pub fn read(dir: &Path, name: &str) -> BResult<BackupFile> {
    let path = safe_path(dir, name)?;
    let text = std::fs::read_to_string(&path).map_err(io)?;
    let data: BackupFile = serde_json::from_str(&text).map_err(js)?;
    if data.app != "shiye" {
        return Err("这不是拾页的备份文件".into());
    }
    if data.version > FORMAT_VERSION {
        return Err(format!(
            "这份备份是新版本程序导出的（格式版本 {}），请先升级程序再导入",
            data.version
        ));
    }
    Ok(data)
}

pub fn list(dir: &Path) -> BResult<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut files: Vec<(std::time::SystemTime, String, PathBuf, u64)> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if parse_name(&name).is_none() {
            continue;
        }
        let meta = entry.metadata().map_err(io)?;
        if !meta.is_file() {
            continue;
        }
        let when = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        files.push((when, name, entry.path(), meta.len()));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));

    let mut out = Vec::new();
    for (_, name, path, size) in files.into_iter().take(100) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let Ok(data) = serde_json::from_str::<BackupFile>(&text) else { continue };
        out.push(info_of(&name, &data, size));
    }
    out.sort_by(|a, b| b.exported_at.cmp(&a.exported_at));
    Ok(out)
}

pub fn delete(dir: &Path, name: &str) -> BResult<()> {
    let path = safe_path(dir, name)?;
    std::fs::remove_file(&path).map_err(io)
}

fn prune_auto(dir: &Path) -> BResult<()> {
    if !dir.exists() {
        return Ok(());
    }
    let mut autos: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().to_string_lossy().to_string();
        if parse_name(&name).map(|(k, _)| k) != Some("auto".to_string()) {
            continue;
        }
        let meta = entry.metadata().map_err(io)?;
        if !meta.is_file() {
            continue;
        }
        autos.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), entry.path()));
    }
    autos.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in autos.into_iter().skip(AUTO_KEEP) {
        std::fs::remove_file(&path).map_err(io)?;
    }
    Ok(())
}

/// 每天第一次运行时导一份；库里空、或今天已经导过，就什么都不做。
pub fn auto_if_needed(conn: &Connection, dir: &Path) -> BResult<Option<String>> {
    let day = today();
    let existing = list(dir)?;
    let done_today = existing
        .iter()
        .any(|b| parse_name(&b.name).is_some_and(|(k, d)| k == "auto" && d == day));
    if done_today {
        return Ok(None);
    }
    let data = snapshot(conn, "auto")?;
    if data.categories.is_empty() && data.notes.is_empty() && data.clips.is_empty() {
        return Ok(None);
    }
    let info = write_data(dir, &data)?;
    prune_auto(dir)?;
    Ok(Some(info.name))
}

fn insert_note(conn: &Connection, n: &NoteRec, id: Option<i64>, category_id: Option<i64>) -> BResult<i64> {
    let color = fix_color(&n.color);
    match id {
        Some(id) => {
            conn.execute(
                "INSERT INTO notes (id, title, body, created_at, updated_at, pinned, color, category_id, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![id, n.title, n.body, n.created_at, n.updated_at, n.pinned as i64, color, category_id, n.sort_order],
            )
            .map_err(sql)?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO notes (title, body, created_at, updated_at, pinned, color, category_id, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![n.title, n.body, n.created_at, n.updated_at, n.pinned as i64, color, category_id, n.sort_order],
            )
            .map_err(sql)?;
            Ok(conn.last_insert_rowid())
        }
    }
}

fn insert_task(conn: &Connection, note_id: i64, t: &TaskRec, id: Option<i64>) -> BResult<()> {
    match id {
        Some(id) => conn
            .execute(
                "INSERT INTO tasks (id, note_id, position, text, done, created_at, due)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, note_id, t.position, t.text, t.done as i64, t.created_at, t.due],
            )
            .map_err(sql)?,
        None => conn
            .execute(
                "INSERT INTO tasks (note_id, position, text, done, created_at, due)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![note_id, t.position, t.text, t.done as i64, t.created_at, t.due],
            )
            .map_err(sql)?,
    };
    Ok(())
}

fn restore(conn: &Connection, data: &BackupFile, s: &mut ImportSummary) -> BResult<()> {
    let tx = conn.unchecked_transaction().map_err(sql)?;
    tx.execute_batch("DELETE FROM tasks; DELETE FROM notes; DELETE FROM clips; DELETE FROM categories;")
        .map_err(sql)?;

    for c in &data.categories {
        tx.execute(
            "INSERT INTO categories (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![c.id, c.name, c.created_at],
        )
        .map_err(sql)?;
        s.categories += 1;
    }
    let known: Vec<i64> = data.categories.iter().map(|c| c.id).collect();
    for n in &data.notes {
        let cat = n.category_id.filter(|id| known.contains(id));
        insert_note(&tx, n, Some(n.id), cat)?;
        s.notes += 1;
        for t in &n.tasks {
            insert_task(&tx, n.id, t, Some(t.id))?;
            s.tasks += 1;
        }
    }
    for c in &data.clips {
        tx.execute(
            "INSERT INTO clips (id, text, copied_at, pinned) VALUES (?1, ?2, ?3, ?4)",
            params![c.id, c.text, c.copied_at, c.pinned as i64],
        )
        .map_err(sql)?;
        s.clips += 1;
    }
    tx.commit().map_err(sql)
}

fn merge(conn: &Connection, data: &BackupFile, s: &mut ImportSummary) -> BResult<()> {
    let tx = conn.unchecked_transaction().map_err(sql)?;

    let mut cat_map: HashMap<i64, i64> = HashMap::new();
    for c in &data.categories {
        let existing: Option<i64> = tx
            .query_row("SELECT id FROM categories WHERE name = ?1", params![c.name], |r| r.get(0))
            .optional()
            .map_err(sql)?;
        let id = match existing {
            Some(id) => {
                s.skipped += 1;
                id
            }
            None => {
                tx.execute(
                    "INSERT INTO categories (name, created_at) VALUES (?1, ?2)",
                    params![c.name, c.created_at],
                )
                .map_err(sql)?;
                s.categories += 1;
                tx.last_insert_rowid()
            }
        };
        cat_map.insert(c.id, id);
    }

    for n in &data.notes {
        let exists: Option<i64> = tx
            .query_row(
                "SELECT id FROM notes WHERE created_at = ?1 AND title = ?2 AND body = ?3",
                params![n.created_at, n.title, n.body],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        if exists.is_some() {
            s.skipped += 1 + n.tasks.len();
            continue;
        }
        let cat = n.category_id.and_then(|id| cat_map.get(&id).copied());
        let note_id = insert_note(&tx, n, None, cat)?;
        s.notes += 1;
        for t in &n.tasks {
            insert_task(&tx, note_id, t, None)?;
            s.tasks += 1;
        }
    }

    for c in &data.clips {
        let exists: Option<i64> = tx
            .query_row(
                "SELECT id FROM clips WHERE copied_at = ?1 AND text = ?2",
                params![c.copied_at, c.text],
                |r| r.get(0),
            )
            .optional()
            .map_err(sql)?;
        if exists.is_some() {
            s.skipped += 1;
            continue;
        }
        tx.execute(
            "INSERT INTO clips (text, copied_at, pinned) VALUES (?1, ?2, ?3)",
            params![c.text, c.copied_at, c.pinned as i64],
        )
        .map_err(sql)?;
        s.clips += 1;
    }

    tx.commit().map_err(sql)
}

/// mode：merge = 合并导入；restore = 还原（会先给当前数据导一份"还原前"备份）。
pub fn import(conn: &Connection, dir: &Path, name: &str, mode: &str) -> BResult<ImportSummary> {
    let data = read(dir, name)?;
    let mut s = ImportSummary { mode: mode.to_string(), ..Default::default() };
    match mode {
        "merge" => merge(conn, &data, &mut s)?,
        "restore" => {
            let safety = write_data(dir, &snapshot(conn, "preRestore")?)?;
            s.safety_backup = Some(safety.name);
            restore(conn, &data, &mut s)?;
        }
        other => return Err(format!("不认识的导入方式：{other}")),
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        db::init_schema(&conn).unwrap();
        conn
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("shiye-backup-test-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seed(conn: &Connection) {
        let c = db::create_category(conn, "日程", 1000).unwrap();
        let n = db::create_note(conn, "周报\n正文", "green", Some(c.id), 2000).unwrap();
        db::create_task(conn, n.id, "任务一", 2100).unwrap();
        db::record_clip(conn, "剪贴板内容", 3000).unwrap();
    }

    #[test]
    fn export_then_read_round_trips_everything() {
        let conn = mem();
        seed(&conn);
        let dir = temp_dir("roundtrip");
        let info = write(&conn, &dir, "manual").unwrap();
        let data = read(&dir, &info.name).unwrap();
        assert_eq!((data.categories.len(), data.notes.len(), data.clips.len()), (1, 1, 1));
        assert_eq!(data.notes[0].tasks.len(), 1);
        assert_eq!(data.notes[0].color, "green");
        assert_eq!(data.notes[0].category_id, Some(data.categories[0].id));
        assert_eq!(info.tasks, 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn merge_adds_missing_and_keeps_existing() {
        let conn = mem();
        seed(&conn);
        let dir = temp_dir("merge");
        let info = write(&conn, &dir, "manual").unwrap();

        let c2 = db::create_category(&conn, "随笔", 4000).unwrap();
        db::create_note(&conn, "新便签", "blue", Some(c2.id), 5000).unwrap();

        let s = import(&conn, &dir, &info.name, "merge").unwrap();
        assert_eq!((s.notes, s.tasks, s.clips, s.categories), (0, 0, 0, 0));
        assert_eq!(s.skipped, 4);
        assert_eq!(db::list_notes(&conn).unwrap().len(), 2);

        let s = import(&conn, &dir, &info.name, "merge").unwrap();
        assert_eq!(s.notes, 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn merge_into_empty_db_restores_content_with_new_ids() {
        let src = mem();
        seed(&src);
        let dir = temp_dir("merge-empty");
        let info = write(&src, &dir, "manual").unwrap();

        let dst = mem();
        let s = import(&dst, &dir, &info.name, "merge").unwrap();
        assert_eq!((s.categories, s.notes, s.tasks, s.clips), (1, 1, 1, 1));
        let notes = db::list_notes(&dst).unwrap();
        assert_eq!(notes[0].title, "周报");
        assert_eq!(notes[0].tasks[0].text, "任务一");
        assert!(notes[0].category_id.is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn restore_replaces_everything_and_backs_up_first() {
        let conn = mem();
        seed(&conn);
        let dir = temp_dir("restore");
        let info = write(&conn, &dir, "manual").unwrap();

        db::create_note(&conn, "后来加的", "pink", None, 6000).unwrap();
        db::record_clip(&conn, "后来的剪贴板", 7000).unwrap();

        let s = import(&conn, &dir, &info.name, "restore").unwrap();
        assert!(s.safety_backup.is_some());
        assert_eq!(db::list_notes(&conn).unwrap().len(), 1);
        assert_eq!(db::list_notes(&conn).unwrap()[0].title, "周报");
        assert_eq!(db::list_clips(&conn).unwrap().len(), 1);
        assert_eq!(db::list_categories(&conn).unwrap().len(), 1);

        let safety = read(&dir, s.safety_backup.as_deref().unwrap()).unwrap();
        assert_eq!(safety.notes.len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn restore_keeps_ids_times_and_pins() {
        let conn = mem();
        let n = db::create_note(&conn, "甲", "blue", None, 1000).unwrap();
        db::set_note_pinned(&conn, n.id, true).unwrap();
        db::record_clip(&conn, "固定的剪贴板", 2000).unwrap();
        let clip_id = db::list_clips(&conn).unwrap()[0].id;
        db::set_clip_pinned(&conn, clip_id, true).unwrap();
        let dir = temp_dir("restore-ids");
        let info = write(&conn, &dir, "manual").unwrap();

        db::delete_note(&conn, n.id).unwrap();
        import(&conn, &dir, &info.name, "restore").unwrap();

        let after = db::get_note(&conn, n.id).unwrap().unwrap();
        assert!(after.pinned);
        assert_eq!((after.created_at, after.color.as_str()), (1000, "blue"));
        assert!(db::list_clips(&conn).unwrap()[0].pinned);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_files_that_are_not_ours() {
        let dir = temp_dir("refuse");
        assert!(read(&dir, "../../Windows/System32/evil.json").is_err());
        assert!(read(&dir, "别的文件.json").is_err());
        assert!(delete(&dir, "..\\x.json").is_err());

        let path = dir.join(format!("{PREFIX}2026-12-11-183000.json"));
        std::fs::write(&path, r#"{"app":"别的","version":1,"exportedAt":0,"kind":"manual"}"#).unwrap();
        assert!(read(&dir, &format!("{PREFIX}2026-12-11-183000.json")).is_err());

        std::fs::write(&path, r#"{"app":"shiye","version":99,"exportedAt":0,"kind":"manual"}"#).unwrap();
        let err = match read(&dir, &format!("{PREFIX}2026-12-11-183000.json")) {
            Ok(_) => panic!("新格式版本的备份应当被拒绝"),
            Err(e) => e,
        };
        assert!(err.contains("新版本"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn broken_file_leaves_database_untouched() {
        let conn = mem();
        seed(&conn);
        let dir = temp_dir("broken");
        let info = write(&conn, &dir, "manual").unwrap();
        let path = dir.join(&info.name);
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str("}}}}");
        std::fs::write(&path, text).unwrap();

        assert!(import(&conn, &dir, &info.name, "restore").is_err());
        assert_eq!(db::list_notes(&conn).unwrap().len(), 1);
        assert_eq!(db::list_clips(&conn).unwrap().len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn auto_backup_skips_empty_and_runs_once_a_day() {
        let conn = mem();
        let dir = temp_dir("auto");
        assert!(auto_if_needed(&conn, &dir).unwrap().is_none());

        seed(&conn);
        let first = auto_if_needed(&conn, &dir).unwrap().expect("应当导出一份");
        assert!(first.contains("自动-"));
        assert!(auto_if_needed(&conn, &dir).unwrap().is_none());

        write(&conn, &dir, "manual").unwrap();
        assert_eq!(list(&dir).unwrap().len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn pruning_keeps_ten_auto_backups_and_never_touches_manual_ones() {
        let conn = mem();
        seed(&conn);
        let dir = temp_dir("prune");
        for i in 0..12 {
            let data = snapshot(&conn, "auto").unwrap();
            let name = format!("{PREFIX}自动-2026-12-{:02}-183000.json", i + 1);
            std::fs::write(dir.join(&name), serde_json::to_string(&data).unwrap()).unwrap();
        }
        write(&conn, &dir, "manual").unwrap();
        prune_auto(&dir).unwrap();

        let names: Vec<String> = list(&dir).unwrap().into_iter().map(|b| b.name).collect();
        assert_eq!(names.iter().filter(|n| n.contains("自动-")).count(), AUTO_KEEP);
        assert_eq!(names.iter().filter(|n| !n.contains("自动-")).count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
