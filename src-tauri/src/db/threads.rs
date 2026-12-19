use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use super::tasks::TaskView;
use super::{AppError, Db, meta_get, new_uuid, next_seq, now_iso};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadCard {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub recent_dates: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMention {
    pub id: String,
    pub thread_id: String,
    pub entry_id: String,
    pub log_date: String,
    pub task_id: Option<String>,
    pub quote: String,
    pub source: String,
}

impl Db {
    pub fn create_thread(&self, name: &str, kind: &str) -> Result<ThreadCard, AppError> {
        let name = name.trim();
        let name_len = name.chars().count();
        if !(1..=40).contains(&name_len) {
            return Err(AppError::validation("线名称需为 1..=40 个字符"));
        }
        if kind != "event" && kind != "issue" {
            return Err(AppError::validation("线类型只能是 event 或 issue"));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let duplicate: i64 = tx.query_row(
            "SELECT COUNT(*) FROM threads
             WHERE name = ?1 AND status = 'active' AND deleted_at IS NULL",
            [name],
            |row| row.get(0),
        )?;
        if duplicate > 0 {
            return Err(AppError::validation("已有同名的线"));
        }

        let id = new_uuid(&tx)?;
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        tx.execute(
            "INSERT INTO threads (
               id, name, kind, status, first_seen_date, last_seen_date,
               created_at, version_id, base_version_id, updated_at, origin_device, seq
             ) VALUES (?1, ?2, ?3, 'active', '', '', ?4, ?5, NULL, ?4, ?6, ?7)",
            params![&id, name, kind, &now, &version, &device, seq],
        )?;
        tx.commit()?;

        Ok(ThreadCard {
            id,
            name: name.to_string(),
            kind: kind.to_string(),
            status: "active".to_string(),
            recent_dates: Vec::new(),
        })
    }

    pub fn list_threads(&self, filter: &str) -> Result<Vec<ThreadCard>, AppError> {
        let status_clause = match filter {
            "active" => "AND status = 'active'",
            "archived" => "AND status = 'archived'",
            "all" => "",
            _ => {
                return Err(AppError::validation(
                    "filter 只能是 active / all / archived",
                ));
            }
        };
        let conn = self.lock()?;
        let sql = format!(
            "SELECT id, name, kind, status FROM threads
             WHERE deleted_at IS NULL {status_clause}
             ORDER BY created_at ASC, rowid ASC"
        );
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;

        let mut threads = Vec::new();
        for row in rows {
            let (id, name, kind, status) = row?;
            let recent_dates = recent_mention_dates(&conn, &id)?;
            threads.push(ThreadCard {
                id,
                name,
                kind,
                status,
                recent_dates,
            });
        }
        Ok(threads)
    }

    pub fn assign_task_thread(
        &self,
        task_id: &str,
        thread_id: Option<&str>,
    ) -> Result<TaskView, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        let task = tx
            .query_row(
                "SELECT t.text, t.source, t.stale, t.entry_id, e.log_date
                 FROM tasks t
                 JOIN entries e ON e.id = t.entry_id AND e.deleted_at IS NULL
                 WHERE t.id = ?1 AND t.deleted_at IS NULL",
                [task_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)? != 0,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )
            .optional()?;
        let Some((text, source, stale, entry_id, log_date)) = task else {
            return Err(AppError::new("NOT_FOUND", "任务不存在"));
        };

        if let Some(thread_id) = thread_id {
            let status: Option<String> = tx
                .query_row(
                    "SELECT status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                    [thread_id],
                    |row| row.get(0),
                )
                .optional()?;
            match status.as_deref() {
                None => return Err(AppError::new("NOT_FOUND", "线不存在")),
                Some("active") => {}
                Some(_) => return Err(AppError::validation("只能归到活跃的线")),
            }
        }

        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        soft_delete_task_mentions(&tx, task_id, &device, &now)?;

        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "UPDATE tasks
             SET thread_id = ?1, version_id = ?2, base_version_id = version_id,
                 updated_at = ?3, origin_device = ?4, seq = ?5
             WHERE id = ?6",
            params![thread_id, &version, &now, &device, seq, task_id],
        )?;

        if let Some(thread_id) = thread_id {
            let mention_id = new_uuid(&tx)?;
            let mention_version = new_uuid(&tx)?;
            let mention_seq = next_seq(&tx)?;
            tx.execute(
                "INSERT INTO thread_mentions (
                   id, thread_id, entry_id, log_date, task_id, quote, source, created_at,
                   version_id, base_version_id, updated_at, origin_device, seq
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'manual', ?7, ?8, NULL, ?7, ?9, ?10)",
                params![
                    &mention_id,
                    thread_id,
                    &entry_id,
                    &log_date,
                    task_id,
                    &text,
                    &now,
                    &mention_version,
                    &device,
                    mention_seq
                ],
            )?;
        }
        tx.commit()?;

        Ok(TaskView {
            id: task_id.to_string(),
            text,
            source,
            stale,
            thread_id: thread_id.map(str::to_string),
        })
    }

    pub fn add_mention(
        &self,
        thread_id: &str,
        entry_id: &str,
        quote: &str,
    ) -> Result<ThreadMention, AppError> {
        let quote = quote.trim();
        if quote.is_empty() {
            return Err(AppError::validation("请先选中一段原文"));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        let status: Option<String> = tx
            .query_row(
                "SELECT status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                [thread_id],
                |row| row.get(0),
            )
            .optional()?;
        match status.as_deref() {
            None => return Err(AppError::new("NOT_FOUND", "线不存在")),
            Some("active") => {}
            Some(_) => return Err(AppError::validation("只能挂到活跃的线")),
        }

        let entry: Option<(String, String)> = tx
            .query_row(
                "SELECT log_date, body FROM entries WHERE id = ?1 AND deleted_at IS NULL",
                [entry_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((log_date, body)) = entry else {
            return Err(AppError::new("NOT_FOUND", "日记录不存在"));
        };
        let Some(index) = body.find(quote) else {
            return Err(AppError::validation("选区不在当天正文中"));
        };
        let matched = &body[index..index + quote.len()];

        let existing: Option<ThreadMention> = tx
            .query_row(
                "SELECT id, thread_id, entry_id, log_date, task_id, quote, source
                 FROM thread_mentions
                 WHERE thread_id = ?1 AND entry_id = ?2 AND quote = ?3
                   AND task_id IS NULL AND deleted_at IS NULL
                 LIMIT 1",
                params![thread_id, entry_id, matched],
                |row| {
                    Ok(ThreadMention {
                        id: row.get(0)?,
                        thread_id: row.get(1)?,
                        entry_id: row.get(2)?,
                        log_date: row.get(3)?,
                        task_id: row.get(4)?,
                        quote: row.get(5)?,
                        source: row.get(6)?,
                    })
                },
            )
            .optional()?;
        if let Some(existing) = existing {
            tx.commit()?;
            return Ok(existing);
        }

        let id = new_uuid(&tx)?;
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        tx.execute(
            "INSERT INTO thread_mentions (
               id, thread_id, entry_id, log_date, task_id, quote, source, created_at,
               version_id, base_version_id, updated_at, origin_device, seq
             ) VALUES (?1, ?2, ?3, ?4, NULL, ?5, 'manual', ?6, ?7, NULL, ?6, ?8, ?9)",
            params![
                &id, thread_id, entry_id, &log_date, matched, &now, &version, &device, seq
            ],
        )?;
        tx.commit()?;

        Ok(ThreadMention {
            id,
            thread_id: thread_id.to_string(),
            entry_id: entry_id.to_string(),
            log_date,
            task_id: None,
            quote: matched.to_string(),
            source: "manual".to_string(),
        })
    }
}

pub(crate) fn soft_delete_task_mentions(
    conn: &Connection,
    task_id: &str,
    device: &str,
    now: &str,
) -> Result<(), AppError> {
    let ids: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT id FROM thread_mentions WHERE task_id = ?1 AND deleted_at IS NULL")?;
        let mapped = stmt.query_map([task_id], |row| row.get::<_, String>(0))?;
        let mut ids = Vec::new();
        for id in mapped {
            ids.push(id?);
        }
        ids
    };
    for id in ids {
        let version = new_uuid(conn)?;
        let seq = next_seq(conn)?;
        conn.execute(
            "UPDATE thread_mentions
             SET deleted_at = ?1, version_id = ?2, base_version_id = version_id,
                 updated_at = ?1, origin_device = ?3, seq = ?4
             WHERE id = ?5 AND deleted_at IS NULL",
            params![now, &version, device, seq, &id],
        )?;
    }
    Ok(())
}

fn recent_mention_dates(conn: &Connection, thread_id: &str) -> Result<Vec<String>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT log_date FROM thread_mentions
         WHERE thread_id = ?1 AND deleted_at IS NULL
         ORDER BY log_date DESC
         LIMIT 3",
    )?;
    let rows = stmt.query_map([thread_id], |row| row.get::<_, String>(0))?;
    let mut dates = Vec::new();
    for row in rows {
        dates.push(row?);
    }
    Ok(dates)
}

#[cfg(test)]
mod tests {
    use super::Db;

    fn today_fixture(db: &Db, date: &str) -> (String, String) {
        let entry = db.save_entry(date, "正文", None, "").unwrap();
        let task = db.create_manual_task(&entry.id, "写完了周报").unwrap();
        (entry.id, task.id)
    }

    #[test]
    fn create_thread_validates_and_rejects_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let created = db.create_thread("  毕设  ", "event").unwrap();
        assert_eq!(created.name, "毕设");
        assert_eq!(created.kind, "event");
        assert_eq!(created.status, "active");
        assert!(created.recent_dates.is_empty());

        assert_eq!(
            db.create_thread("  ", "event").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.create_thread("毕设", "event").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.create_thread("毕设二号", "other").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.create_thread(&"线".repeat(41), "issue")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn assign_reassign_and_unassign_sync_task_mentions() {
        let db = Db::open_in_memory().unwrap();
        let (_entry_id, task_id) = today_fixture(&db, "2026-12-08");
        let thesis = db.create_thread("毕设", "event").unwrap();
        let delay = db.create_thread("拖延", "issue").unwrap();

        let assigned = db.assign_task_thread(&task_id, Some(&thesis.id)).unwrap();
        assert_eq!(assigned.thread_id.as_deref(), Some(thesis.id.as_str()));
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(week.threads.len(), 1);
        assert_eq!(week.threads[0].id, thesis.id);
        assert_eq!(week.threads[0].mention_count, 1);
        assert_eq!(week.threads[0].last_date, "2026-12-08");

        // Re-assigning the same thread must not double count.
        db.assign_task_thread(&task_id, Some(&thesis.id)).unwrap();
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(week.threads[0].mention_count, 1);

        // Move to another thread: old mention disappears, new one appears.
        db.assign_task_thread(&task_id, Some(&delay.id)).unwrap();
        assert_eq!(db.list_threads("active").unwrap().len(), 2);
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(week.threads.len(), 1);
        assert_eq!(week.threads[0].id, delay.id);
        assert_eq!(week.threads[0].mention_count, 1);

        // Clear assignment.
        let cleared = db.assign_task_thread(&task_id, None).unwrap();
        assert!(cleared.thread_id.is_none());
        assert!(
            db.get_week("2026-12-07", "2026-12-10")
                .unwrap()
                .threads
                .is_empty()
        );

        // Recent dates derive from mentions.
        db.assign_task_thread(&task_id, Some(&thesis.id)).unwrap();
        let threads = db.list_threads("active").unwrap();
        let thesis_card = threads.iter().find(|t| t.id == thesis.id).unwrap();
        assert_eq!(thesis_card.recent_dates, vec!["2026-12-08"]);
        assert!(db.list_threads("archived").unwrap().is_empty());
        assert_eq!(db.list_threads("all").unwrap().len(), 2);
        assert_eq!(
            db.list_threads("bad").unwrap_err().code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn assign_rejects_missing_and_archived_threads() {
        let db = Db::open_in_memory().unwrap();
        let (_entry_id, task_id) = today_fixture(&db, "2026-12-08");
        assert_eq!(
            db.assign_task_thread(&task_id, Some("missing-thread"))
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
        let archived = db.create_thread("已归档", "event").unwrap();
        {
            let conn = db.lock().unwrap();
            conn.execute(
                "UPDATE threads SET status = 'archived' WHERE id = ?1",
                [&archived.id],
            )
            .unwrap();
        }
        assert_eq!(
            db.assign_task_thread(&task_id, Some(&archived.id))
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.assign_task_thread("missing-task", None)
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn deleting_task_soft_deletes_its_mentions() {
        let db = Db::open_in_memory().unwrap();
        let (_entry_id, task_id) = today_fixture(&db, "2026-12-08");
        let thread = db.create_thread("毕设", "event").unwrap();
        db.assign_task_thread(&task_id, Some(&thread.id)).unwrap();
        db.delete_task(&task_id).unwrap();

        assert!(
            db.get_week("2026-12-07", "2026-12-10")
                .unwrap()
                .threads
                .is_empty()
        );
        let active_mentions: i64 = {
            let conn = db.lock().unwrap();
            conn.query_row(
                "SELECT COUNT(*) FROM thread_mentions WHERE task_id = ?1 AND deleted_at IS NULL",
                [&task_id],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(active_mentions, 0);
    }

    #[test]
    fn add_mention_validates_quote_and_is_idempotent() {
        let db = Db::open_in_memory().unwrap();
        let entry = db
            .save_entry("2026-12-08", "上午开会，下午又拖延了进度。", None, "")
            .unwrap();
        let thread = db.create_thread("拖延", "issue").unwrap();

        let mention = db
            .add_mention(&thread.id, &entry.id, "  拖延了进度  ")
            .unwrap();
        assert_eq!(mention.quote, "拖延了进度");
        assert_eq!(mention.log_date, "2026-12-08");
        assert!(mention.task_id.is_none());

        let again = db.add_mention(&thread.id, &entry.id, "拖延了进度").unwrap();
        assert_eq!(again.id, mention.id);
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(week.threads[0].mention_count, 1);

        assert_eq!(
            db.add_mention(&thread.id, &entry.id, "正文里没有这句")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.add_mention(&thread.id, &entry.id, "   ")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.add_mention(&thread.id, "missing-entry", "开会")
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
        assert_eq!(
            db.add_mention("missing-thread", &entry.id, "开会")
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
    }
}
