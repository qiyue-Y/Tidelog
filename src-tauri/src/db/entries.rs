use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use super::{AppError, Db, meta_get, new_uuid, next_seq, now_iso};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryWithTasks {
    pub id: String,
    pub date: String,
    pub body: String,
    pub mood: Option<i64>,
    pub is_rest: bool,
    pub plan: String,
    pub tasks: Vec<TaskView>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub id: String,
    pub text: String,
    pub source: String,
    pub stale: bool,
    pub thread_id: Option<String>,
}

struct EntryRow {
    id: String,
    date: String,
    body: String,
    mood: Option<i64>,
    is_rest: bool,
    plan: String,
}

impl EntryRow {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            date: row.get(1)?,
            body: row.get(2)?,
            mood: row.get(3)?,
            is_rest: row.get::<_, i64>(4)? != 0,
            plan: row.get(5)?,
        })
    }

    fn with_tasks(self, tasks: Vec<TaskView>) -> EntryWithTasks {
        EntryWithTasks {
            id: self.id,
            date: self.date,
            body: self.body,
            mood: self.mood,
            is_rest: self.is_rest,
            plan: self.plan,
            tasks,
        }
    }
}

impl Db {
    pub fn get_entry(&self, date: &str) -> Result<Option<EntryWithTasks>, AppError> {
        let date = parse_date(date)?;
        let conn = self.lock()?;
        let row = conn
            .query_row(
                "SELECT id, log_date, body, mood, is_rest, plan
                 FROM entries
                 WHERE log_date = ?1 AND deleted_at IS NULL",
                [&date],
                EntryRow::from_row,
            )
            .optional()?;

        let Some(row) = row else {
            return Ok(None);
        };
        let tasks = tasks_for(&conn, &row.id)?;
        Ok(Some(row.with_tasks(tasks)))
    }

    pub fn save_entry(
        &self,
        date: &str,
        body: &str,
        mood: Option<i64>,
        plan: &str,
        is_rest: bool,
    ) -> Result<EntryWithTasks, AppError> {
        let date = parse_date(date)?;
        if let Some(value) = mood
            && !(1..=5).contains(&value)
        {
            return Err(AppError::validation("心情只能是 1..5 或空"));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        let existing: Option<(String, String)> = tx
            .query_row(
                "SELECT id, version_id
                 FROM entries
                 WHERE log_date = ?1 AND deleted_at IS NULL",
                [&date],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        let (id, base_version) = match &existing {
            Some((id, version)) => (id.clone(), Some(version.clone())),
            None => (new_uuid(&tx)?, None),
        };
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let updated_at = now_iso();
        let is_rest_int: i64 = if is_rest { 1 } else { 0 };

        if let Some(base_version) = &base_version {
            tx.execute(
                "UPDATE entries
                 SET body = ?1, mood = ?2, is_rest = ?3, plan = ?4,
                     version_id = ?5, base_version_id = ?6, updated_at = ?7,
                     origin_device = ?8, seq = ?9
                 WHERE log_date = ?10 AND deleted_at IS NULL",
                params![
                    body,
                    mood,
                    is_rest_int,
                    plan,
                    &version,
                    base_version,
                    &updated_at,
                    &device,
                    seq,
                    &date
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO entries (
                   id, log_date, body, mood, is_rest, plan,
                   version_id, base_version_id, updated_at, origin_device, seq
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9, ?10)",
                params![
                    &id,
                    &date,
                    body,
                    mood,
                    is_rest_int,
                    plan,
                    &version,
                    &updated_at,
                    &device,
                    seq
                ],
            )?;
        }

        let tasks = tasks_for(&tx, &id)?;
        tx.commit()?;

        Ok(EntryWithTasks {
            id,
            date,
            body: body.to_string(),
            mood,
            is_rest,
            plan: plan.to_string(),
            tasks,
        })
    }
}

fn parse_date(raw: &str) -> Result<String, AppError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map(|date| date.format("%Y-%m-%d").to_string())
        .map_err(|_| AppError::validation("日期格式必须是 YYYY-MM-DD"))
}

fn tasks_for(conn: &Connection, entry_id: &str) -> Result<Vec<TaskView>, AppError> {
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

#[cfg(test)]
mod tests {
    use super::Db;

    #[test]
    fn entry_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let saved = db
            .save_entry(
                "2026-11-22",
                "今天写了点东西",
                Some(4),
                "明天整理数据",
                true,
            )
            .unwrap();

        assert_eq!(saved.date, "2026-11-22");
        assert_eq!(saved.body, "今天写了点东西");
        assert_eq!(saved.mood, Some(4));
        assert!(saved.is_rest);
        assert_eq!(saved.plan, "明天整理数据");
        assert!(saved.tasks.is_empty());

        let loaded = db.get_entry("2026-11-22").unwrap().unwrap();
        assert_eq!(loaded.body, "今天写了点东西");
        assert_eq!(loaded.mood, Some(4));
        assert!(loaded.is_rest);
        assert_eq!(loaded.plan, "明天整理数据");

        assert!(db.get_entry("2026-11-21").unwrap().is_none());
    }

    #[test]
    fn second_save_links_versions_and_increments_seq() {
        let db = Db::open_in_memory().unwrap();
        db.save_entry("2026-11-22", "第一版", None, "", false)
            .unwrap();

        let first_version = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT version_id FROM entries WHERE log_date = '2026-11-22'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };

        db.save_entry("2026-11-22", "第二版", Some(2), "计划", false)
            .unwrap();

        let conn = db.lock().unwrap();
        let (second_version, base_version, seq): (String, Option<String>, i64) = conn
            .query_row(
                "SELECT version_id, base_version_id, seq
                 FROM entries WHERE log_date = '2026-11-22'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();

        assert_ne!(second_version, first_version);
        assert_eq!(base_version.as_deref(), Some(first_version.as_str()));
        assert_eq!(seq, 2);

        let meta_seq: String = conn
            .query_row("SELECT value FROM meta WHERE key = 'seq'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(meta_seq, "2");
    }

    #[test]
    fn invalid_date_and_mood_are_rejected() {
        let db = Db::open_in_memory().unwrap();

        assert_eq!(
            db.save_entry("2026-02-30", "", None, "", false)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.save_entry("2026-11-22", "", Some(9), "", false)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.get_entry("not-a-date").unwrap_err().code,
            "VALIDATION_FAILED"
        );
    }
}
