use std::collections::HashSet;

use chrono::{Local, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::tasks::TaskView;
use super::{AppError, Db, alias_row_id, meta_get, new_uuid, next_seq, now_iso};
use crate::domain::logical_date::logical_date;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadCard {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub dormant: bool,
    pub mention_count: i64,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMergeInfo {
    pub merge_log_id: String,
    pub source_names: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadDetail {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub dormant: bool,
    pub mention_count: i64,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    pub mentions: Vec<ThreadMention>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge: Option<ThreadMergeInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct MergeSource {
    id: String,
    name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct MergeRef {
    id: String,
    from: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergePayload {
    sources: Vec<MergeSource>,
    mentions: Vec<MergeRef>,
    tasks: Vec<MergeRef>,
    added_aliases: Vec<String>,
}

const DORMANT_DAYS: i64 = 30;

/// 新增/恢复别名；返回 true 表示本次由无到有（合并撤销时据此记录 added_aliases）。
fn add_alias(tx: &Connection, thread_id: &str, alias: &str, now: &str) -> Result<bool, AppError> {
    let id = alias_row_id(thread_id, alias);
    let existing: Option<(Option<String>, String)> = tx
        .query_row(
            "SELECT deleted_at, version_id FROM thread_aliases WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let device = meta_get(tx, "deviceId")?;
    match existing {
        Some((None, _)) => Ok(false),
        Some((Some(_), old_version)) => {
            let version = new_uuid(tx)?;
            let seq = next_seq(tx)?;
            tx.execute(
                "UPDATE thread_aliases
                 SET deleted_at = NULL, version_id = ?1, base_version_id = ?2,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![&version, &old_version, now, &device, seq, &id],
            )?;
            Ok(true)
        }
        None => {
            let version = new_uuid(tx)?;
            let seq = next_seq(tx)?;
            tx.execute(
                "INSERT INTO thread_aliases (
                   id, thread_id, alias, created_at,
                   version_id, base_version_id, updated_at, origin_device, seq, deleted_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?4, ?6, ?7, NULL)",
                params![&id, thread_id, alias, now, &version, &device, seq],
            )?;
            Ok(true)
        }
    }
}

fn remove_alias(tx: &Connection, thread_id: &str, alias: &str, now: &str) -> Result<(), AppError> {
    let id = alias_row_id(thread_id, alias);
    let existing: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT version_id, deleted_at FROM thread_aliases WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((old_version, deleted_at)) = existing else {
        return Ok(());
    };
    if deleted_at.is_some() {
        return Ok(());
    }
    let version = new_uuid(tx)?;
    let seq = next_seq(tx)?;
    let device = meta_get(tx, "deviceId")?;
    tx.execute(
        "UPDATE thread_aliases
         SET deleted_at = ?1, version_id = ?2, base_version_id = ?3,
             updated_at = ?1, origin_device = ?4, seq = ?5
         WHERE id = ?6",
        params![now, &version, &old_version, &device, seq, &id],
    )?;
    Ok(())
}

impl Db {
    fn logical_today_date(&self) -> Result<NaiveDate, AppError> {
        let hour = self.boundary_hour()?;
        Ok(logical_date(Local::now().naive_local(), hour))
    }

    pub fn create_thread(&self, name: &str, kind: &str) -> Result<ThreadCard, AppError> {
        let name = name.trim();
        let name_len = name.chars().count();
        if !(1..=40).contains(&name_len) {
            return Err(AppError::validation("主题名称需为 1..=40 个字符"));
        }
        if kind != "event" && kind != "issue" {
            return Err(AppError::validation("主题类型只能是 event 或 issue"));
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
            return Err(AppError::validation("已有同名的主题"));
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
            dormant: false,
            mention_count: 0,
            first_date: None,
            last_date: None,
            recent_dates: Vec::new(),
        })
    }

    pub fn list_threads(&self, filter: &str) -> Result<Vec<ThreadCard>, AppError> {
        let today = self.logical_today_date()?;
        self.list_threads_on(filter, today)
    }

    pub(crate) fn list_threads_on(
        &self,
        filter: &str,
        today: NaiveDate,
    ) -> Result<Vec<ThreadCard>, AppError> {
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
            let (mention_count, first_date, last_date) = mention_stats(&conn, &id)?;
            let recent_dates = recent_mention_dates(&conn, &id)?;
            let dormant = is_dormant(&status, &last_date, today);
            threads.push(ThreadCard {
                id,
                name,
                kind,
                status,
                dormant,
                mention_count,
                first_date,
                last_date,
                recent_dates,
            });
        }
        threads.sort_by(|a, b| {
            group_rank(a).cmp(&group_rank(b)).then_with(|| {
                b.last_date
                    .as_deref()
                    .unwrap_or("")
                    .cmp(a.last_date.as_deref().unwrap_or(""))
            })
        });
        Ok(threads)
    }

    pub fn get_thread(&self, id: &str) -> Result<ThreadDetail, AppError> {
        let today = self.logical_today_date()?;
        let conn = self.lock()?;
        let row: Option<(String, String, String)> = conn
            .query_row(
                "SELECT name, kind, status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some((name, kind, status)) = row else {
            return Err(AppError::new("NOT_FOUND", "主题不存在"));
        };

        let mut stmt = conn.prepare(
            "SELECT id, thread_id, entry_id, log_date, task_id, quote, source
             FROM thread_mentions
             WHERE thread_id = ?1 AND deleted_at IS NULL
             ORDER BY log_date ASC, rowid ASC",
        )?;
        let rows = stmt.query_map([id], |row| {
            Ok(ThreadMention {
                id: row.get(0)?,
                thread_id: row.get(1)?,
                entry_id: row.get(2)?,
                log_date: row.get(3)?,
                task_id: row.get(4)?,
                quote: row.get(5)?,
                source: row.get(6)?,
            })
        })?;
        let mut mentions = Vec::new();
        for row in rows {
            mentions.push(row?);
        }
        let mention_count = mentions.len() as i64;
        let first_date = mentions.first().map(|mention| mention.log_date.clone());
        let last_date = mentions.last().map(|mention| mention.log_date.clone());
        let dormant = is_dormant(&status, &last_date, today);
        let merge = latest_merge_info(&conn, id)?;

        Ok(ThreadDetail {
            id: id.to_string(),
            name,
            kind,
            status,
            dormant,
            mention_count,
            first_date,
            last_date,
            mentions,
            merge,
        })
    }

    pub fn rename_thread(&self, id: &str, name: &str) -> Result<ThreadCard, AppError> {
        let name = name.trim();
        let name_len = name.chars().count();
        if !(1..=40).contains(&name_len) {
            return Err(AppError::validation("主题名称需为 1..=40 个字符"));
        }
        let today = self.logical_today_date()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let old_name: Option<String> = tx
            .query_row(
                "SELECT name FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(old_name) = old_name else {
            return Err(AppError::new("NOT_FOUND", "主题不存在"));
        };
        if old_name != name {
            let duplicate: i64 = tx.query_row(
                "SELECT COUNT(*) FROM threads
                 WHERE name = ?1 AND id <> ?2 AND status = 'active' AND deleted_at IS NULL",
                params![name, id],
                |row| row.get(0),
            )?;
            if duplicate > 0 {
                return Err(AppError::validation("已有同名的主题"));
            }
            let device = meta_get(&tx, "deviceId")?;
            let now = now_iso();
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            add_alias(&tx, id, &old_name, &now)?;
            tx.execute(
                "UPDATE threads
                 SET name = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![name, &version, &now, &device, seq, id],
            )?;
        }
        tx.commit()?;
        fetch_thread_card(&conn, id, today)?.ok_or_else(|| AppError::new("NOT_FOUND", "主题不存在"))
    }

    pub fn archive_thread(&self, id: &str) -> Result<ThreadCard, AppError> {
        self.set_thread_archived(id, true, "仅事件类型主题可归档")
    }

    pub fn unarchive_thread(&self, id: &str) -> Result<ThreadCard, AppError> {
        self.set_thread_archived(id, false, "仅事件类型主题可取消归档")
    }

    fn set_thread_archived(
        &self,
        id: &str,
        archive: bool,
        kind_error: &str,
    ) -> Result<ThreadCard, AppError> {
        let today = self.logical_today_date()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let row: Option<(String, String)> = tx
            .query_row(
                "SELECT kind, status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let Some((kind, status)) = row else {
            return Err(AppError::new("NOT_FOUND", "主题不存在"));
        };
        if kind != "event" {
            return Err(AppError::validation(kind_error));
        }
        let target_status = if archive { "archived" } else { "active" };
        if status != target_status {
            let device = meta_get(&tx, "deviceId")?;
            let now = now_iso();
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE threads
                 SET status = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![target_status, &version, &now, &device, seq, id],
            )?;
        }
        tx.commit()?;
        fetch_thread_card(&conn, id, today)?.ok_or_else(|| AppError::new("NOT_FOUND", "主题不存在"))
    }

    pub fn merge_threads(
        &self,
        target_id: &str,
        source_ids: &[String],
    ) -> Result<ThreadCard, AppError> {
        if source_ids.is_empty() {
            return Err(AppError::validation("至少选择一个要合并的主题"));
        }
        let mut seen = HashSet::new();
        for source_id in source_ids {
            if source_id == target_id {
                return Err(AppError::validation("不能把主题合并到自己"));
            }
            if !seen.insert(source_id) {
                return Err(AppError::validation("来源主题重复"));
            }
        }
        let today = self.logical_today_date()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;

        let target: Option<String> = tx
            .query_row(
                "SELECT status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                [target_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(target_status) = target else {
            return Err(AppError::new("NOT_FOUND", "主题不存在"));
        };
        if target_status != "active" {
            return Err(AppError::validation("只能合并活跃的主题"));
        }

        let mut sources = Vec::new();
        for source_id in source_ids {
            let row: Option<(String, String)> = tx
                .query_row(
                    "SELECT name, status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
                    [source_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((name, status)) = row else {
                return Err(AppError::new("NOT_FOUND", "主题不存在"));
            };
            if status != "active" {
                return Err(AppError::validation("只能合并活跃的主题"));
            }
            sources.push(MergeSource {
                id: source_id.clone(),
                name,
            });
        }

        let mut mention_refs = Vec::new();
        let mut task_refs = Vec::new();
        for source in &sources {
            {
                let mut stmt = tx.prepare("SELECT id FROM thread_mentions WHERE thread_id = ?1")?;
                let rows = stmt.query_map([&source.id], |row| row.get::<_, String>(0))?;
                for row in rows {
                    mention_refs.push(MergeRef {
                        id: row?,
                        from: source.id.clone(),
                    });
                }
            }
            {
                let mut stmt = tx.prepare("SELECT id FROM tasks WHERE thread_id = ?1")?;
                let rows = stmt.query_map([&source.id], |row| row.get::<_, String>(0))?;
                for row in rows {
                    task_refs.push(MergeRef {
                        id: row?,
                        from: source.id.clone(),
                    });
                }
            }
        }

        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        let mut added_aliases = Vec::new();
        for source in &sources {
            if add_alias(&tx, target_id, &source.name, &now)? {
                added_aliases.push(source.name.clone());
            }
        }

        let merge_log_id = new_uuid(&tx)?;
        let merge_version = new_uuid(&tx)?;
        let merge_seq = next_seq(&tx)?;
        let payload = serde_json::to_string(&MergePayload {
            sources,
            mentions: mention_refs.clone(),
            tasks: task_refs.clone(),
            added_aliases,
        })
        .map_err(|error| AppError::new("IO_ERROR", format!("合并记录序列化失败：{error}")))?;
        tx.execute(
            "INSERT INTO merge_logs (
               id, target_thread_id, payload, created_at, undone_at,
               version_id, base_version_id, updated_at, origin_device, seq, deleted_at
             ) VALUES (?1, ?2, ?3, ?4, NULL, ?5, NULL, ?4, ?6, ?7, NULL)",
            params![
                &merge_log_id,
                target_id,
                payload,
                &now,
                &merge_version,
                &device,
                merge_seq
            ],
        )?;

        for mention in &mention_refs {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE thread_mentions
                 SET thread_id = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![target_id, &version, &now, &device, seq, &mention.id],
            )?;
        }
        for task in &task_refs {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE tasks
                 SET thread_id = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![target_id, &version, &now, &device, seq, &task.id],
            )?;
        }
        for source_id in source_ids {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE threads
                 SET deleted_at = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?1, origin_device = ?3, seq = ?4
                 WHERE id = ?5 AND deleted_at IS NULL",
                params![&now, &version, &device, seq, source_id],
            )?;
        }
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "UPDATE threads
             SET version_id = ?1, base_version_id = version_id,
                 updated_at = ?2, origin_device = ?3, seq = ?4
             WHERE id = ?5",
            params![&version, &now, &device, seq, target_id],
        )?;
        tx.commit()?;
        fetch_thread_card(&conn, target_id, today)?
            .ok_or_else(|| AppError::new("NOT_FOUND", "主题不存在"))
    }

    pub fn undo_merge(&self, merge_log_id: &str) -> Result<ThreadCard, AppError> {
        let today = self.logical_today_date()?;
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let row: Option<(String, String, Option<String>, String)> = tx
            .query_row(
                "SELECT target_thread_id, payload, undone_at, version_id
                 FROM merge_logs WHERE id = ?1",
                [merge_log_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let Some((target_id, payload, undone_at, merge_version_id)) = row else {
            return Err(AppError::new("NOT_FOUND", "合并记录不存在"));
        };
        if undone_at.is_some() {
            return Err(AppError::validation("合并记录已撤销"));
        }
        let payload: MergePayload = serde_json::from_str(&payload)
            .map_err(|error| AppError::new("IO_ERROR", format!("合并记录损坏：{error}")))?;

        let device = meta_get(&tx, "deviceId")?;
        let now = now_iso();
        for mention in &payload.mentions {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE thread_mentions
                 SET thread_id = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![&mention.from, &version, &now, &device, seq, &mention.id],
            )?;
        }
        for task in &payload.tasks {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE tasks
                 SET thread_id = ?1, version_id = ?2, base_version_id = version_id,
                     updated_at = ?3, origin_device = ?4, seq = ?5
                 WHERE id = ?6",
                params![&task.from, &version, &now, &device, seq, &task.id],
            )?;
        }
        for source in &payload.sources {
            let version = new_uuid(&tx)?;
            let seq = next_seq(&tx)?;
            tx.execute(
                "UPDATE threads
                 SET deleted_at = NULL, version_id = ?1, base_version_id = version_id,
                     updated_at = ?2, origin_device = ?3, seq = ?4
                 WHERE id = ?5",
                params![&version, &now, &device, seq, &source.id],
            )?;
        }
        for alias in &payload.added_aliases {
            remove_alias(&tx, &target_id, alias, &now)?;
        }
        let merge_version = new_uuid(&tx)?;
        let merge_seq = next_seq(&tx)?;
        tx.execute(
            "UPDATE merge_logs
             SET undone_at = ?1, version_id = ?2, base_version_id = ?3,
                 updated_at = ?1, origin_device = ?4, seq = ?5
             WHERE id = ?6",
            params![
                &now,
                &merge_version,
                &merge_version_id,
                &device,
                merge_seq,
                merge_log_id
            ],
        )?;
        let version = new_uuid(&tx)?;
        let seq = next_seq(&tx)?;
        tx.execute(
            "UPDATE threads
             SET version_id = ?1, base_version_id = version_id,
                 updated_at = ?2, origin_device = ?3, seq = ?4
             WHERE id = ?5",
            params![&version, &now, &device, seq, &target_id],
        )?;
        tx.commit()?;
        fetch_thread_card(&conn, &target_id, today)?
            .ok_or_else(|| AppError::new("NOT_FOUND", "主题不存在"))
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
                None => return Err(AppError::new("NOT_FOUND", "主题不存在")),
                Some("active") => {}
                Some(_) => return Err(AppError::validation("只能归到活跃的主题")),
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
            None => return Err(AppError::new("NOT_FOUND", "主题不存在")),
            Some("active") => {}
            Some(_) => return Err(AppError::validation("只能挂到活跃的主题")),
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

fn mention_stats(
    conn: &Connection,
    thread_id: &str,
) -> Result<(i64, Option<String>, Option<String>), AppError> {
    let stats = conn.query_row(
        "SELECT COUNT(*), MIN(log_date), MAX(log_date) FROM thread_mentions
         WHERE thread_id = ?1 AND deleted_at IS NULL",
        [thread_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    Ok(stats)
}

fn is_dormant(status: &str, last_date: &Option<String>, today: NaiveDate) -> bool {
    if status != "active" {
        return false;
    }
    last_date
        .as_deref()
        .and_then(|raw| NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok())
        .is_some_and(|date| (today - date).num_days() > DORMANT_DAYS)
}

fn group_rank(thread: &ThreadCard) -> u8 {
    if thread.status == "archived" {
        2
    } else if thread.dormant {
        1
    } else {
        0
    }
}

fn fetch_thread_card(
    conn: &Connection,
    id: &str,
    today: NaiveDate,
) -> Result<Option<ThreadCard>, AppError> {
    let row: Option<(String, String, String)> = conn
        .query_row(
            "SELECT name, kind, status FROM threads WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let Some((name, kind, status)) = row else {
        return Ok(None);
    };
    let (mention_count, first_date, last_date) = mention_stats(conn, id)?;
    let recent_dates = recent_mention_dates(conn, id)?;
    let dormant = is_dormant(&status, &last_date, today);
    Ok(Some(ThreadCard {
        id: id.to_string(),
        name,
        kind,
        status,
        dormant,
        mention_count,
        first_date,
        last_date,
        recent_dates,
    }))
}

fn latest_merge_info(
    conn: &Connection,
    thread_id: &str,
) -> Result<Option<ThreadMergeInfo>, AppError> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT id, payload FROM merge_logs
             WHERE target_thread_id = ?1 AND undone_at IS NULL
             ORDER BY created_at DESC, rowid DESC
             LIMIT 1",
            [thread_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((merge_log_id, payload)) = row else {
        return Ok(None);
    };
    let payload: MergePayload = serde_json::from_str(&payload)
        .map_err(|error| AppError::new("IO_ERROR", format!("合并记录损坏：{error}")))?;
    Ok(Some(ThreadMergeInfo {
        merge_log_id,
        source_names: payload
            .sources
            .into_iter()
            .map(|source| source.name)
            .collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::Db;
    use crate::domain::logical_date::logical_date;
    use chrono::{Duration, Local, NaiveDate};

    fn today_fixture(db: &Db, date: &str) -> (String, String) {
        let entry = db.save_entry(date, "正文", None, "").unwrap();
        let task = db.create_manual_task(&entry.id, "写完了周报").unwrap();
        (entry.id, task.id)
    }

    fn logical_today() -> NaiveDate {
        logical_date(Local::now().naive_local(), 4)
    }

    #[test]
    fn create_thread_validates_and_rejects_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let created = db.create_thread("  毕设  ", "event").unwrap();
        assert_eq!(created.name, "毕设");
        assert_eq!(created.kind, "event");
        assert_eq!(created.status, "active");
        assert_eq!(created.mention_count, 0);
        assert!(created.recent_dates.is_empty());
        assert!(!created.dormant);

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
        assert_eq!(thesis_card.mention_count, 1);
        assert_eq!(thesis_card.first_date.as_deref(), Some("2026-12-08"));
        assert_eq!(thesis_card.last_date.as_deref(), Some("2026-12-08"));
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
        db.archive_thread(&archived.id).unwrap();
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

    #[test]
    fn list_derives_counts_dates_and_dormant_order() {
        let db = Db::open_in_memory().unwrap();
        let today = logical_today();
        let old = (today - Duration::days(31)).format("%Y-%m-%d").to_string();
        let recent = (today - Duration::days(1)).format("%Y-%m-%d").to_string();

        let quiet = db.create_thread("休眠", "issue").unwrap();
        let active = db.create_thread("活跃", "event").unwrap();
        let empty = db.create_thread("无提及", "event").unwrap();

        let old_entry = db.save_entry(&old, "旧的拖延", None, "").unwrap();
        db.add_mention(&quiet.id, &old_entry.id, "旧的拖延")
            .unwrap();

        let r1 = db.save_entry(&recent, "最近一次", None, "").unwrap();
        db.add_mention(&active.id, &r1.id, "最近一次").unwrap();

        let cards = db.list_threads_on("active", today).unwrap();
        assert_eq!(
            cards.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            vec!["活跃", "无提及", "休眠"]
        );
        let quiet_card = cards.iter().find(|t| t.id == quiet.id).unwrap();
        assert!(quiet_card.dormant);
        assert_eq!(quiet_card.last_date.as_deref(), Some(old.as_str()));
        let active_card = cards.iter().find(|t| t.id == active.id).unwrap();
        assert!(!active_card.dormant);
        assert_eq!(active_card.mention_count, 1);
        assert_eq!(
            empty.id,
            cards.iter().find(|t| t.name == "无提及").unwrap().id
        );

        // 恰好 30 天仍不算休眠；超过 30 天才休眠。
        let boundary = (today - Duration::days(30)).format("%Y-%m-%d").to_string();
        let boundary_theme = db.create_thread("边界", "event").unwrap();
        let boundary_entry = db.save_entry(&boundary, "边界提及", None, "").unwrap();
        db.add_mention(&boundary_theme.id, &boundary_entry.id, "边界提及")
            .unwrap();
        let cards = db.list_threads_on("active", today).unwrap();
        let boundary_card = cards.iter().find(|t| t.id == boundary_theme.id).unwrap();
        assert!(!boundary_card.dormant);
    }

    #[test]
    fn detail_lists_mentions_in_chronological_order() {
        let db = Db::open_in_memory().unwrap();
        let thread = db.create_thread("毕设", "event").unwrap();
        let late = db.save_entry("2026-12-10", "后写的一天", None, "").unwrap();
        let early = db.save_entry("2026-12-08", "先写的一天", None, "").unwrap();
        db.add_mention(&thread.id, &late.id, "后写的一天").unwrap();
        db.add_mention(&thread.id, &early.id, "先写的一天").unwrap();
        let task_entry = db.save_entry("2026-12-08", "做完了任务", None, "").unwrap();
        let task = db.create_manual_task(&task_entry.id, "做完了任务").unwrap();
        db.assign_task_thread(&task.id, Some(&thread.id)).unwrap();

        let detail = db.get_thread(&thread.id).unwrap();
        assert_eq!(detail.mention_count, 3);
        assert_eq!(detail.first_date.as_deref(), Some("2026-12-08"));
        assert_eq!(detail.last_date.as_deref(), Some("2026-12-10"));
        assert_eq!(
            detail
                .mentions
                .iter()
                .map(|m| m.log_date.as_str())
                .collect::<Vec<_>>(),
            vec!["2026-12-08", "2026-12-08", "2026-12-10"]
        );
        assert!(detail.mentions[0].task_id.is_none());
        assert_eq!(
            detail.mentions[1].task_id.as_deref(),
            Some(task.id.as_str())
        );
        assert!(detail.merge.is_none());
        assert_eq!(
            db.get_thread("missing-thread").unwrap_err().code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn rename_keeps_old_name_as_alias_and_rejects_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let first = db.create_thread("毕设", "event").unwrap();
        let second = db.create_thread("实验", "event").unwrap();
        assert_eq!(
            db.rename_thread(&first.id, "  毕设论文  ").unwrap().name,
            "毕设论文"
        );
        {
            let conn = db.lock().unwrap();
            let aliases: Vec<String> = conn
                .prepare("SELECT alias FROM thread_aliases WHERE thread_id = ?1 AND deleted_at IS NULL ORDER BY alias")
                .unwrap()
                .query_map([&first.id], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(aliases, vec!["毕设"]);
        }
        // Same name no-op does not add another alias.
        db.rename_thread(&first.id, "毕设论文").unwrap();
        {
            let conn = db.lock().unwrap();
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM thread_aliases WHERE thread_id = ?1 AND deleted_at IS NULL",
                    [&first.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);
        }
        // Duplicate active name and invalid names rejected.
        assert_eq!(
            db.rename_thread(&first.id, &second.name).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.rename_thread(&first.id, "   ").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.rename_thread(&first.id, &"长".repeat(41))
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.rename_thread("missing-thread", "新名字")
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn merge_and_undo_restore_mentions_tasks_aliases_and_sources() {
        let db = Db::open_in_memory().unwrap();
        let target = db.create_thread("毕设", "event").unwrap();
        let source = db.create_thread("论文", "event").unwrap();

        let entry = db
            .save_entry("2026-12-08", "写论文和毕设", None, "")
            .unwrap();
        db.add_mention(&target.id, &entry.id, "毕设").unwrap();
        db.add_mention(&source.id, &entry.id, "论文").unwrap();
        let task = db.create_manual_task(&entry.id, "改论文").unwrap();
        db.assign_task_thread(&task.id, Some(&source.id)).unwrap();

        let merged = db
            .merge_threads(&target.id, std::slice::from_ref(&source.id))
            .unwrap();
        assert_eq!(merged.mention_count, 3);
        assert_eq!(merged.last_date.as_deref(), Some("2026-12-08"));
        assert!(
            db.list_threads("active")
                .unwrap()
                .iter()
                .all(|t| t.id != source.id)
        );
        let detail = db.get_thread(&target.id).unwrap();
        assert_eq!(detail.mentions.len(), 3);
        assert_eq!(
            detail.merge.as_ref().unwrap().source_names,
            vec!["论文".to_string()]
        );
        {
            let conn = db.lock().unwrap();
            let aliases: Vec<String> = conn
                .prepare(
                    "SELECT alias FROM thread_aliases WHERE thread_id = ?1 AND deleted_at IS NULL",
                )
                .unwrap()
                .query_map([&target.id], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(aliases, vec!["论文"]);
            let task_thread: Option<String> = conn
                .query_row(
                    "SELECT thread_id FROM tasks WHERE id = ?1",
                    [&task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(task_thread.as_deref(), Some(target.id.as_str()));
        }

        let restored = db
            .undo_merge(&detail.merge.as_ref().unwrap().merge_log_id)
            .unwrap();
        assert_eq!(restored.mention_count, 1);
        assert_eq!(db.list_threads("active").unwrap().len(), 2);
        let source_detail = db.get_thread(&source.id).unwrap();
        assert_eq!(source_detail.mention_count, 2);
        let target_detail = db.get_thread(&target.id).unwrap();
        assert!(target_detail.merge.is_none());
        assert_eq!(target_detail.mentions.len(), 1);
        {
            let conn = db.lock().unwrap();
            let aliases: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM thread_aliases WHERE thread_id = ?1 AND deleted_at IS NULL",
                    [&target.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(aliases, 0);
            let task_thread: Option<String> = conn
                .query_row(
                    "SELECT thread_id FROM tasks WHERE id = ?1",
                    [&task.id],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(task_thread.as_deref(), Some(source.id.as_str()));
        }
        assert_eq!(
            db.undo_merge(&detail.merge.as_ref().unwrap().merge_log_id)
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
    }

    #[test]
    fn merge_validates_inputs_and_supports_sequential_undo() {
        let db = Db::open_in_memory().unwrap();
        let target = db.create_thread("甲", "event").unwrap();
        let b = db.create_thread("乙", "issue").unwrap();
        let c = db.create_thread("丙", "event").unwrap();
        assert_eq!(
            db.merge_threads(&target.id, &[]).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.merge_threads(&target.id, std::slice::from_ref(&target.id))
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.merge_threads(&target.id, &[b.id.clone(), b.id.clone()])
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.merge_threads("missing-thread", std::slice::from_ref(&b.id))
                .unwrap_err()
                .code,
            "NOT_FOUND"
        );

        let entry = db
            .save_entry("2026-12-09", "甲乙丙三件事", None, "")
            .unwrap();
        db.add_mention(&b.id, &entry.id, "甲乙").unwrap();
        db.add_mention(&c.id, &entry.id, "丙").unwrap();

        // Two sequential merges into the same target; undo the latest then the earlier.
        let first = db
            .merge_threads(&target.id, std::slice::from_ref(&b.id))
            .unwrap();
        let second = db
            .merge_threads(&target.id, std::slice::from_ref(&c.id))
            .unwrap();
        assert_eq!(second.mention_count, 2);
        let detail = db.get_thread(&target.id).unwrap();
        assert_eq!(detail.merge.as_ref().unwrap().source_names, vec!["丙"]);
        db.undo_merge(&detail.merge.as_ref().unwrap().merge_log_id)
            .unwrap();
        assert_eq!(db.get_thread(&target.id).unwrap().mention_count, 1);
        let detail = db.get_thread(&target.id).unwrap();
        assert_eq!(detail.merge.as_ref().unwrap().source_names, vec!["乙"]);
        db.undo_merge(&detail.merge.as_ref().unwrap().merge_log_id)
            .unwrap();
        assert_eq!(db.list_threads("active").unwrap().len(), 3);
        assert_eq!(first.id, target.id);
    }

    #[test]
    fn archive_only_event_threads_and_reflects_in_week_review() {
        let db = Db::open_in_memory().unwrap();
        let event = db.create_thread("毕设", "event").unwrap();
        let issue = db.create_thread("拖延", "issue").unwrap();
        let entry = db.save_entry("2026-12-08", "毕设和拖延", None, "").unwrap();
        db.add_mention(&event.id, &entry.id, "毕设").unwrap();

        let archived = db.archive_thread(&event.id).unwrap();
        assert_eq!(archived.status, "archived");
        assert!(!archived.dormant);
        assert_eq!(
            db.archive_thread(&issue.id).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.unarchive_thread(&issue.id).unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.add_mention(&event.id, &entry.id, "毕设")
                .unwrap_err()
                .code,
            "VALIDATION_FAILED"
        );
        // Archived event still appears in historical week review.
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(week.threads.len(), 1);
        assert_eq!(week.threads[0].id, event.id);
        assert_eq!(week.threads[0].mention_count, 1);

        let restored = db.unarchive_thread(&event.id).unwrap();
        assert_eq!(restored.status, "active");
        assert_eq!(db.archive_thread(&event.id).unwrap().status, "archived");
        let detail = db.get_thread(&event.id).unwrap();
        assert_eq!(detail.status, "archived");
        assert_eq!(detail.mention_count, 1);
    }
}
