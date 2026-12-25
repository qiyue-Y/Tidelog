use chrono::NaiveDate;
use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::tasks::{TaskView, revalidate_tasks, tasks_for};
use super::{AppError, Db, entry_row_id, meta_get, new_uuid, next_seq, now_iso};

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
pub struct EntryBrief {
    pub date: String,
    pub is_rest: bool,
    pub has_body: bool,
    pub task_count: i64,
}

struct EntryRow {
    id: String,
    date: String,
    body: String,
    mood: Option<i64>,
    plan: String,
}

impl EntryRow {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            date: row.get(1)?,
            body: row.get(2)?,
            mood: row.get(3)?,
            plan: row.get(4)?,
        })
    }

    fn with_tasks(self, tasks: Vec<TaskView>) -> EntryWithTasks {
        EntryWithTasks {
            id: self.id,
            date: self.date,
            // 休息日由内容派生：正文与未删除任务条目都为空即为休息日。
            is_rest: self.body.trim().is_empty() && tasks.is_empty(),
            body: self.body,
            mood: self.mood,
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
                "SELECT id, log_date, body, mood, plan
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
    ) -> Result<EntryWithTasks, AppError> {
        let date = parse_date(date)?;
        if let Some(value) = mood
            && !(1..=5).contains(&value)
        {
            return Err(AppError::validation("心情只能是 1..5 或空"));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        // 已软删除的行仍占着 log_date 的唯一约束；再次写入时复用该行并清空 deleted_at。
        let existing: Option<(String, String)> = tx
            .query_row(
                "SELECT id, version_id
                 FROM entries
                 WHERE log_date = ?1",
                [&date],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        let (id, base_version) = match &existing {
            Some((id, version)) => (id.clone(), Some(version.clone())),
            None => (entry_row_id(&date), None),
        };
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let updated_at = now_iso();

        if let Some(base_version) = &base_version {
            tx.execute(
                "UPDATE entries
                 SET body = ?1, mood = ?2, plan = ?3,
                     version_id = ?4, base_version_id = ?5, updated_at = ?6,
                     origin_device = ?7, seq = ?8, deleted_at = NULL
                 WHERE log_date = ?9",
                params![
                    body,
                    mood,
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
                   id, log_date, body, mood, plan,
                   version_id, base_version_id, updated_at, origin_device, seq
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7, ?8, ?9)",
                params![
                    &id,
                    &date,
                    body,
                    mood,
                    plan,
                    &version,
                    &updated_at,
                    &device,
                    seq
                ],
            )?;
        }

        revalidate_tasks(&tx, &id, body)?;
        let tasks = tasks_for(&tx, &id)?;
        tx.commit()?;

        Ok(EntryWithTasks {
            id,
            date,
            body: body.to_string(),
            mood,
            is_rest: body.trim().is_empty() && tasks.is_empty(),
            plan: plan.to_string(),
            tasks,
        })
    }

    pub fn list_entries(&self, from: &str, to: &str) -> Result<Vec<EntryBrief>, AppError> {
        let from = parse_date(from)?;
        let to = parse_date(to)?;
        if from > to {
            return Err(AppError::validation("起始日期不能晚于结束日期"));
        }

        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT e.log_date,
                    CASE WHEN trim(e.body) <> '' THEN 1 ELSE 0 END AS has_body,
                    (SELECT COUNT(*) FROM tasks t
                     WHERE t.entry_id = e.id AND t.deleted_at IS NULL) AS task_count
             FROM entries e
             WHERE e.deleted_at IS NULL
               AND e.log_date BETWEEN ?1 AND ?2
             ORDER BY e.log_date ASC",
        )?;
        let rows = stmt.query_map([&from, &to], |row| {
            let has_body = row.get::<_, i64>(1)? != 0;
            let task_count: i64 = row.get(2)?;
            Ok(EntryBrief {
                date: row.get(0)?,
                is_rest: !has_body && task_count == 0,
                has_body,
                task_count,
            })
        })?;

        let mut entries = Vec::new();
        for row in rows {
            entries.push(row?);
        }
        Ok(entries)
    }

    pub fn delete_entry(&self, date: &str) -> Result<(), AppError> {
        let date = parse_date(date)?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        let exists: Option<String> = tx
            .query_row(
                "SELECT id FROM entries
                 WHERE log_date = ?1 AND deleted_at IS NULL",
                [&date],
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
            "UPDATE entries
             SET deleted_at = ?1, version_id = ?2, base_version_id = version_id,
                 updated_at = ?1, origin_device = ?3, seq = ?4
             WHERE log_date = ?5 AND deleted_at IS NULL",
            params![&deleted_at, &version, &device, seq, &date],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn parse_date(raw: &str) -> Result<String, AppError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map(|date| date.format("%Y-%m-%d").to_string())
        .map_err(|_| AppError::validation("日期格式必须是 YYYY-MM-DD"))
}

#[cfg(test)]
mod tests {
    use super::Db;

    #[test]
    fn entry_round_trip() {
        let db = Db::open_in_memory().unwrap();
        let saved = db
            .save_entry("2026-11-22", "今天写了点东西", Some(4), "明天整理数据")
            .unwrap();

        assert_eq!(saved.date, "2026-11-22");
        assert_eq!(saved.body, "今天写了点东西");
        assert_eq!(saved.mood, Some(4));
        assert!(!saved.is_rest);
        assert_eq!(saved.plan, "明天整理数据");
        assert!(saved.tasks.is_empty());

        let loaded = db.get_entry("2026-11-22").unwrap().unwrap();
        assert_eq!(loaded.body, "今天写了点东西");
        assert_eq!(loaded.mood, Some(4));
        assert!(!loaded.is_rest);
        assert_eq!(loaded.plan, "明天整理数据");

        assert!(db.get_entry("2026-11-21").unwrap().is_none());
    }

    #[test]
    fn rest_is_derived_from_empty_body_and_tasks() {
        let db = Db::open_in_memory().unwrap();

        let empty = db.save_entry("2026-12-15", "   ", None, "").unwrap();
        assert!(empty.is_rest);
        assert!(db.get_entry("2026-12-15").unwrap().unwrap().is_rest);

        let with_body = db.save_entry("2026-12-15", "写了一句话", None, "").unwrap();
        assert!(!with_body.is_rest);

        let cleared = db.save_entry("2026-12-15", "", None, "").unwrap();
        assert!(cleared.is_rest);
        let task = db.create_manual_task(&cleared.id, "只加了任务").unwrap();

        let with_task = db.get_entry("2026-12-15").unwrap().unwrap();
        assert!(!with_task.is_rest);
        assert_eq!(with_task.tasks.len(), 1);
        let briefs = db.list_entries("2026-12-15", "2026-12-15").unwrap();
        assert!(!briefs[0].is_rest);

        db.delete_task(&task.id).unwrap();
        assert!(db.get_entry("2026-12-15").unwrap().unwrap().is_rest);
    }

    #[test]
    fn second_save_links_versions_and_increments_seq() {
        let db = Db::open_in_memory().unwrap();
        db.save_entry("2026-11-22", "第一版", None, "").unwrap();

        let first_version = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT version_id FROM entries WHERE log_date = '2026-11-22'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };

        db.save_entry("2026-11-22", "第二版", Some(2), "计划")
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
            db.save_entry("2026-02-30", "", None, "").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.save_entry("2026-11-22", "", Some(9), "")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.get_entry("not-a-date").unwrap_err().code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn list_entries_returns_range_and_excludes_deleted() {
        let db = Db::open_in_memory().unwrap();
        db.save_entry("2026-11-20", "", None, "").unwrap();
        db.save_entry("2026-11-21", "有正文", Some(3), "").unwrap();
        db.save_entry("2026-11-23", "", None, "").unwrap();

        let entries = db.list_entries("2026-11-20", "2026-11-22").unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].date, "2026-11-20");
        assert!(entries[0].is_rest);
        assert!(!entries[0].has_body);
        assert_eq!(entries[0].task_count, 0);
        assert_eq!(entries[1].date, "2026-11-21");
        assert!(!entries[1].is_rest);
        assert!(entries[1].has_body);

        db.delete_entry("2026-11-20").unwrap();
        let entries = db.list_entries("2026-11-20", "2026-11-22").unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].date, "2026-11-21");

        assert_eq!(
            db.list_entries("2026-11-22", "2026-11-20")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn delete_is_soft_and_same_day_can_be_written_again() {
        let db = Db::open_in_memory().unwrap();
        let saved = db.save_entry("2026-11-22", "旧内容", None, "").unwrap();
        let id = saved.id;

        db.delete_entry("2026-11-22").unwrap();
        assert!(db.get_entry("2026-11-22").unwrap().is_none());

        let deleted_at: Option<String> = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT deleted_at FROM entries WHERE log_date = '2026-11-22'",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert!(deleted_at.is_some());

        db.delete_entry("2026-11-22").unwrap();

        let restored = db.save_entry("2026-11-22", "新内容", Some(5), "").unwrap();
        assert_eq!(restored.id, id);
        assert_eq!(db.get_entry("2026-11-22").unwrap().unwrap().body, "新内容");

        let deleted_at: Option<String> = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT deleted_at FROM entries WHERE log_date = '2026-11-22'",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert!(deleted_at.is_none());
    }
}
