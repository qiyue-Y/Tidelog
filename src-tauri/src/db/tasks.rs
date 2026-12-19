use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::{AppError, Db, meta_get, new_uuid, next_seq, now_iso};
use crate::domain::text::{locate_substring, matches_utf16_slice, slice_utf16};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub id: String,
    pub text: String,
    pub source: String,
    pub stale: bool,
    pub thread_id: Option<String>,
}

impl Db {
    pub fn create_manual_task(&self, entry_id: &str, text: &str) -> Result<TaskView, AppError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::validation("任务内容不能为空"));
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        active_entry_body(&tx, entry_id)?;
        let task = insert_task(&tx, entry_id, text, None, "manual")?;
        tx.commit()?;
        Ok(task)
    }

    pub fn accept_task(
        &self,
        entry_id: &str,
        start: usize,
        end: usize,
    ) -> Result<TaskView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let body = active_entry_body(&tx, entry_id)?;
        let text = slice_utf16(&body, start, end)
            .ok_or_else(|| AppError::validation("任务选区无效或超出正文范围"))?;
        let located = locate_substring(&body, text)
            .ok_or_else(|| AppError::validation("任务选区无效或超出正文范围"))?;
        let text = text.to_string();
        let task = insert_task(&tx, entry_id, &text, Some(located), "ai")?;
        tx.commit()?;
        Ok(task)
    }

    pub fn delete_task(&self, task_id: &str) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM tasks WHERE id = ?1 AND deleted_at IS NULL",
                [task_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Ok(());
        }

        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let deleted_at = now_iso();
        tx.execute(
            "UPDATE tasks
             SET deleted_at = ?1, version_id = ?2, base_version_id = version_id,
                 updated_at = ?1, origin_device = ?3, seq = ?4
             WHERE id = ?5 AND deleted_at IS NULL",
            params![&deleted_at, &version, &device, seq, task_id],
        )?;
        super::threads::soft_delete_task_mentions(&tx, task_id, &device, &deleted_at)?;
        tx.commit()?;
        Ok(())
    }
}

fn active_entry_body(conn: &Connection, entry_id: &str) -> Result<String, AppError> {
    conn.query_row(
        "SELECT body FROM entries WHERE id = ?1 AND deleted_at IS NULL",
        [entry_id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::new("NOT_FOUND", "日记录不存在"))
}

fn insert_task(
    conn: &Connection,
    entry_id: &str,
    text: &str,
    bounds: Option<(usize, usize)>,
    source: &str,
) -> Result<TaskView, AppError> {
    let id = new_uuid(conn)?;
    let version = new_uuid(conn)?;
    let seq = next_seq(conn)?;
    let device = meta_get(conn, "deviceId")?;
    let now = now_iso();
    let (char_start, char_end) = match bounds {
        Some((start, end)) => (Some(start as i64), Some(end as i64)),
        None => (None, None),
    };
    conn.execute(
        "INSERT INTO tasks (
           id, entry_id, text, char_start, char_end, source, thread_id, stale,
           created_at, version_id, base_version_id, updated_at, origin_device, seq
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, ?7, ?8, NULL, ?7, ?9, ?10)",
        params![
            &id, entry_id, text, char_start, char_end, source, &now, &version, &device, seq
        ],
    )?;
    Ok(TaskView {
        id,
        text: text.to_string(),
        source: source.to_string(),
        stale: false,
        thread_id: None,
    })
}

pub(crate) fn tasks_for(conn: &Connection, entry_id: &str) -> Result<Vec<TaskView>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, text, source, stale, thread_id
         FROM tasks
         WHERE entry_id = ?1 AND deleted_at IS NULL
         ORDER BY created_at",
    )?;
    let rows = stmt.query_map([entry_id], |row| {
        Ok(TaskView {
            id: row.get(0)?,
            text: row.get(1)?,
            source: row.get(2)?,
            stale: row.get::<_, i64>(3)? != 0,
            thread_id: row.get(4)?,
        })
    })?;

    let mut tasks = Vec::new();
    for row in rows {
        tasks.push(row?);
    }
    Ok(tasks)
}

pub(crate) fn revalidate_tasks(
    conn: &Connection,
    entry_id: &str,
    body: &str,
) -> Result<(), AppError> {
    let rows = {
        let mut stmt = conn.prepare(
            "SELECT id, text, char_start, char_end, stale
             FROM tasks
             WHERE entry_id = ?1 AND deleted_at IS NULL AND source = 'ai'",
        )?;
        let mapped = stmt.query_map([entry_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, i64>(4)? != 0,
            ))
        })?;
        let mut rows = Vec::new();
        for row in mapped {
            rows.push(row?);
        }
        rows
    };

    for (id, text, start, end, was_stale) in rows {
        let stale = match (start, end) {
            (Some(start), Some(end)) if start >= 0 && end >= 0 => {
                !matches_utf16_slice(body, &text, start as usize, end as usize)
            }
            _ => true,
        };
        if stale == was_stale {
            continue;
        }
        let version = new_uuid(conn)?;
        let seq = next_seq(conn)?;
        let device = meta_get(conn, "deviceId")?;
        let now = now_iso();
        let stale_int = if stale { 1 } else { 0 };
        conn.execute(
            "UPDATE tasks
             SET stale = ?1, version_id = ?2, base_version_id = version_id,
                 updated_at = ?3, origin_device = ?4, seq = ?5
             WHERE id = ?6",
            params![stale_int, &version, &now, &device, seq, &id],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Db;
    use crate::domain::text::locate_substring;

    #[test]
    fn manual_task_works_without_body_and_trims_text() {
        let db = Db::open_in_memory().unwrap();
        let entry = db.save_entry("2026-12-15", "", None, "").unwrap();

        let task = db
            .create_manual_task(&entry.id, "  写完了 M2 任务条目  ")
            .unwrap();
        assert_eq!(task.text, "写完了 M2 任务条目");
        assert_eq!(task.source, "manual");
        assert!(!task.stale);

        let loaded = db.get_entry("2026-12-15").unwrap().unwrap();
        assert_eq!(loaded.body, "");
        assert_eq!(loaded.tasks.len(), 1);
        assert_eq!(loaded.tasks[0].id, task.id);

        assert_eq!(
            db.create_manual_task(&entry.id, "   ").unwrap_err().code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn delete_task_is_soft_idempotent_and_keeps_body() {
        let db = Db::open_in_memory().unwrap();
        let entry = db.save_entry("2026-12-15", "正文原文", None, "").unwrap();
        let task = db.create_manual_task(&entry.id, "写完任务").unwrap();

        db.delete_task(&task.id).unwrap();
        let loaded = db.get_entry("2026-12-15").unwrap().unwrap();
        assert_eq!(loaded.body, "正文原文");
        assert!(loaded.tasks.is_empty());

        let deleted_at: Option<String> = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT deleted_at FROM tasks WHERE id = ?1",
                [&task.id],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert!(deleted_at.is_some());
        db.delete_task(&task.id).unwrap();
    }

    #[test]
    fn ai_task_is_sliced_and_becomes_stale_without_deletion() {
        let db = Db::open_in_memory().unwrap();
        let body = "上午写完了周报😀\n下午整理数据";
        let entry = db.save_entry("2026-12-15", body, None, "").unwrap();
        let (start, end) = locate_substring(body, "写完了周报😀").unwrap();
        let ai_task = db.accept_task(&entry.id, start, end).unwrap();
        assert_eq!(ai_task.text, "写完了周报😀");
        assert_eq!(ai_task.source, "ai");
        assert!(!ai_task.stale);
        let manual = db.create_manual_task(&entry.id, "手动条目").unwrap();

        let same_body = db.save_entry("2026-12-15", body, None, "").unwrap();
        assert!(same_body.tasks.iter().all(|task| !task.stale));

        let changed = db
            .save_entry("2026-12-15", "正文已经完全改写", None, "")
            .unwrap();
        let stale = changed
            .tasks
            .iter()
            .find(|task| task.id == ai_task.id)
            .unwrap();
        assert!(stale.stale);
        assert_eq!(stale.text, "写完了周报😀");
        let still_valid = changed
            .tasks
            .iter()
            .find(|task| task.id == manual.id)
            .unwrap();
        assert!(!still_valid.stale);
        assert_eq!(changed.tasks.len(), 2);
    }

    #[test]
    fn accept_task_rejects_bad_offsets_and_missing_entry() {
        let db = Db::open_in_memory().unwrap();
        let entry = db.save_entry("2026-12-15", "短正文", None, "").unwrap();
        assert_eq!(
            db.accept_task(&entry.id, 0, 99).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.accept_task(&entry.id, 2, 2).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.accept_task("missing-entry", 0, 1).unwrap_err().code,
            "NOT_FOUND"
        );
        assert_eq!(
            db.create_manual_task("missing-entry", "任务")
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
    }
}
