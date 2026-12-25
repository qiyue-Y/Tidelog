use std::collections::HashMap;

use chrono::{Duration, NaiveDate};
use serde::Serialize;

use super::summaries::SummaryView;
use super::{AppError, Db};
use crate::domain::logical_date::week_start;
use crate::domain::word_freq::{RepeatedWord, repeated_words};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekTask {
    pub id: String,
    pub date: String,
    pub text: String,
    pub source: String,
    pub stale: bool,
    pub thread_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekDay {
    pub date: String,
    pub state: String,
    pub entry_id: Option<String>,
    pub mood: Option<i64>,
    pub body: String,
    pub tasks: Vec<WeekTask>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekThreadQuote {
    pub entry_id: String,
    pub date: String,
    pub quote: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekThreadDelta {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub mention_count: i64,
    pub last_date: String,
    pub quotes: Vec<WeekThreadQuote>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekAi {
    pub summary: Option<SummaryView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekView {
    pub week_start: String,
    pub week_end: String,
    pub days: Vec<WeekDay>,
    pub rest_count: i64,
    pub threads: Vec<WeekThreadDelta>,
    pub repeated_words: Vec<RepeatedWord>,
    pub ai: WeekAi,
}

impl Db {
    pub fn get_week(&self, week_start_raw: &str, today_raw: &str) -> Result<WeekView, AppError> {
        let start = parse_date(week_start_raw)?;
        let today = parse_date(today_raw)?;
        if week_start(start) != start {
            return Err(AppError::validation("周起始日必须是周一"));
        }
        if start > week_start(today) {
            return Err(AppError::validation("不能查看未来的周"));
        }
        let end = start + Duration::days(6);
        let start_str = start.format("%Y-%m-%d").to_string();
        let end_str = end.format("%Y-%m-%d").to_string();
        let today_str = today.format("%Y-%m-%d").to_string();

        let conn = self.lock()?;

        let entries = {
            let mut stmt = conn.prepare(
                "SELECT id, log_date, body, mood FROM entries
                 WHERE deleted_at IS NULL AND log_date BETWEEN ?1 AND ?2
                 ORDER BY log_date ASC",
            )?;
            let rows = stmt.query_map([&start_str, &end_str], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            })?;
            let mut map: HashMap<String, (String, String, Option<i64>)> = HashMap::new();
            for row in rows {
                let (id, date, body, mood) = row?;
                map.insert(date, (id, body, mood));
            }
            map
        };

        let mut tasks_by_date: HashMap<String, Vec<WeekTask>> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT t.id, e.log_date, t.text, t.source, t.stale, t.thread_id
                 FROM tasks t
                 JOIN entries e ON e.id = t.entry_id
                 WHERE t.deleted_at IS NULL AND e.deleted_at IS NULL
                   AND e.log_date BETWEEN ?1 AND ?2
                 ORDER BY e.log_date ASC, t.created_at ASC, t.rowid ASC",
            )?;
            let rows = stmt.query_map([&start_str, &end_str], |row| {
                Ok(WeekTask {
                    id: row.get(0)?,
                    date: row.get(1)?,
                    text: row.get(2)?,
                    source: row.get(3)?,
                    stale: row.get::<_, i64>(4)? != 0,
                    thread_id: row.get(5)?,
                })
            })?;
            for row in rows {
                let task = row?;
                tasks_by_date
                    .entry(task.date.clone())
                    .or_default()
                    .push(task);
            }
        }

        let mut days = Vec::with_capacity(7);
        let mut rest_count = 0i64;
        let mut docs: Vec<(String, String)> = Vec::new();
        for offset in 0..7 {
            let date = (start + Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            if date > today_str {
                days.push(WeekDay {
                    date,
                    state: "future".to_string(),
                    entry_id: None,
                    mood: None,
                    body: String::new(),
                    tasks: Vec::new(),
                });
                continue;
            }
            let (entry_id, body, mood) = match entries.get(&date) {
                Some((id, body, mood)) => (Some(id.clone()), body.clone(), *mood),
                None => (None, String::new(), None),
            };
            let tasks = tasks_by_date.remove(&date).unwrap_or_default();
            let state = if !body.trim().is_empty() {
                "recorded"
            } else if !tasks.is_empty() {
                "tasks_only"
            } else {
                "rest"
            };
            if state == "rest" {
                rest_count += 1;
            }

            let mut doc = body.clone();
            for task in tasks.iter().filter(|task| !task.stale) {
                doc.push('\n');
                doc.push_str(&task.text);
            }
            if !doc.trim().is_empty() {
                docs.push((date.clone(), doc));
            }

            days.push(WeekDay {
                date,
                state: state.to_string(),
                entry_id,
                mood,
                body,
                tasks,
            });
        }

        let threads = {
            let mut stmt = conn.prepare(
                "SELECT th.id, th.name, th.kind, m.log_date, m.entry_id, m.task_id IS NULL, m.quote
                 FROM thread_mentions m
                 JOIN threads th ON th.id = m.thread_id
                 JOIN entries e ON e.id = m.entry_id AND e.log_date = m.log_date
                 WHERE m.deleted_at IS NULL AND e.deleted_at IS NULL
                   AND th.deleted_at IS NULL
                   AND m.log_date BETWEEN ?1 AND ?2
                 ORDER BY th.id, m.log_date, m.rowid",
            )?;
            let mut rows = stmt.query([&start_str, std::cmp::min(&end_str, &today_str)])?;
            let mut threads: Vec<WeekThreadDelta> = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let thread = match threads.last_mut() {
                    Some(thread) if thread.id == id => thread,
                    _ => {
                        threads.push(WeekThreadDelta {
                            id,
                            name: row.get(1)?,
                            kind: row.get(2)?,
                            mention_count: 0,
                            last_date: String::new(),
                            quotes: Vec::new(),
                        });
                        threads.last_mut().unwrap()
                    }
                };
                thread.mention_count += 1;
                thread.last_date = row.get(3)?;
                if row.get::<_, bool>(5)? {
                    thread.quotes.push(WeekThreadQuote {
                        entry_id: row.get(4)?,
                        date: thread.last_date.clone(),
                        quote: row.get(6)?,
                    });
                }
            }
            threads.sort_by(|a, b| {
                b.mention_count
                    .cmp(&a.mention_count)
                    .then_with(|| b.last_date.cmp(&a.last_date))
                    .then_with(|| a.name.cmp(&b.name))
            });
            threads
        };

        Ok(WeekView {
            week_start: start_str,
            week_end: end_str,
            days,
            rest_count,
            threads,
            repeated_words: repeated_words(&docs),
            ai: WeekAi {
                summary: None,
                error: None,
            },
        })
    }
}

fn parse_date(raw: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .map_err(|_| AppError::validation("日期格式必须是 YYYY-MM-DD"))
}

#[cfg(test)]
mod tests {
    use super::Db;

    #[test]
    fn week_days_classify_states_and_future() {
        let db = Db::open_in_memory().unwrap();
        let recorded = db
            .save_entry("2026-12-07", "写了一段正文", Some(4), "")
            .unwrap();
        let tasks_only = db.save_entry("2026-12-08", "", None, "").unwrap();
        db.create_manual_task(&tasks_only.id, "只加了任务").unwrap();

        let view = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert_eq!(view.week_start, "2026-12-07");
        assert_eq!(view.week_end, "2026-12-13");
        assert_eq!(view.days.len(), 7);
        let states: Vec<&str> = view.days.iter().map(|day| day.state.as_str()).collect();
        assert_eq!(
            states,
            vec![
                "recorded",
                "tasks_only",
                "rest",
                "rest",
                "future",
                "future",
                "future"
            ]
        );
        assert_eq!(view.rest_count, 2);
        assert_eq!(view.days[0].entry_id.as_deref(), Some(recorded.id.as_str()));
        assert_eq!(view.days[0].mood, Some(4));
        assert_eq!(view.days[0].body, "写了一段正文");
        assert_eq!(view.days[1].tasks.len(), 1);
        assert_eq!(view.days[1].tasks[0].text, "只加了任务");
        assert_eq!(view.days[1].tasks[0].date, "2026-12-08");
        assert!(view.days[2].entry_id.is_none());
        assert!(view.days[4].tasks.is_empty());
    }

    #[test]
    fn week_rejects_non_monday_and_future_weeks() {
        let db = Db::open_in_memory().unwrap();
        assert_eq!(
            db.get_week("2026-12-08", "2026-12-10").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.get_week("2026-12-14", "2026-12-10").unwrap_err().code,
            "VALIDATION_FAILED"
        );
        assert_eq!(
            db.get_week("2026-12-07", "2026-12-10").unwrap().week_start,
            "2026-12-07"
        );
        assert!(db.get_week("2026-11-30", "2026-12-10").is_ok());
    }

    #[test]
    fn week_repeated_words_use_body_and_non_stale_tasks() {
        let db = Db::open_in_memory().unwrap();
        let entry = db
            .save_entry("2026-12-07", "文献 文献 文献", None, "")
            .unwrap();
        db.create_manual_task(&entry.id, "文献").unwrap();
        db.create_manual_task(&entry.id, "文献").unwrap();

        let view = db.get_week("2026-12-07", "2026-12-10").unwrap();
        let found = view
            .repeated_words
            .iter()
            .find(|word| word.word == "文献")
            .expect("文献 should be counted");
        assert_eq!(found.count, 5);
        assert_eq!(found.dates, vec!["2026-12-07"]);

        {
            let conn = db.lock().unwrap();
            conn.execute(
                "UPDATE tasks SET stale = 1 WHERE entry_id = ?1",
                [&entry.id],
            )
            .unwrap();
        }
        let view = db.get_week("2026-12-07", "2026-12-10").unwrap();
        let found = view
            .repeated_words
            .iter()
            .find(|word| word.word == "文献")
            .expect("body occurrences should remain");
        assert_eq!(found.count, 3);
        assert!(view.days[0].tasks.iter().all(|task| task.stale));
    }

    #[test]
    fn week_quotes_are_ordered_and_share_the_stats_cutoff() {
        let db = Db::open_in_memory().unwrap();
        let thread = db.create_thread("实验", "event").unwrap();
        for date in ["2026-12-10", "2026-12-06", "2026-12-11", "2026-12-14"] {
            let day = db.save_entry(date, date, None, "").unwrap();
            db.add_mention(&thread.id, &day.id, date).unwrap();
        }
        let day = db.save_entry("2026-12-07", "先后", None, "").unwrap();
        for quote in ["后", "先"] {
            db.add_mention(&thread.id, &day.id, quote).unwrap();
        }
        let task = db.create_manual_task(&day.id, "任务").unwrap();
        db.assign_task_thread(&task.id, Some(&thread.id)).unwrap();
        let week = db.get_week("2026-12-07", "2026-12-10").unwrap();
        let delta = &week.threads[0];
        assert_eq!(delta.mention_count, 4);
        assert_eq!(delta.last_date, "2026-12-10");
        assert_eq!(delta.quotes[0].entry_id, day.id);
        assert_eq!(delta.quotes[0].date, "2026-12-07");
        assert_eq!(
            delta
                .quotes
                .iter()
                .map(|q| q.quote.as_str())
                .collect::<Vec<_>>(),
            ["后", "先", "2026-12-10"]
        );
        let past = db.get_week("2026-12-07", "2026-12-15").unwrap();
        assert_eq!(past.threads[0].mention_count, 5);
        assert_eq!(past.threads[0].last_date, "2026-12-11");
    }

    #[test]
    fn week_excludes_deleted_mentions_entries_and_threads_but_keeps_archived_and_dormant() {
        let db = Db::open_in_memory().unwrap();
        for (i, name) in ["删除引用", "删除日记", "删除主题", "归档", "休眠"]
            .iter()
            .enumerate()
        {
            let day = db
                .save_entry(&format!("2026-12-{:02}", 7 + i), name, None, "")
                .unwrap();
            let thread = db.create_thread(name, "event").unwrap();
            db.add_mention(&thread.id, &day.id, name).unwrap();
        }
        db.lock()
            .unwrap()
            .execute_batch(
                "UPDATE thread_mentions SET deleted_at = 1 WHERE quote = '删除引用';
             UPDATE entries SET deleted_at = 1 WHERE body = '删除日记';
             UPDATE threads SET deleted_at = 1 WHERE name = '删除主题';
             UPDATE threads SET status = 'archived' WHERE name = '归档';
             UPDATE threads SET status = 'dormant' WHERE name = '休眠';",
            )
            .unwrap();
        let view = db.get_week("2026-12-07", "2026-12-13").unwrap();
        let mut names: Vec<&str> = view.threads.iter().map(|t| t.name.as_str()).collect();
        names.sort();
        assert_eq!(names, vec!["休眠", "归档"]);
    }

    #[test]
    fn week_threads_only_include_mentions_inside_the_week() {
        let db = Db::open_in_memory().unwrap();
        let earlier = db.save_entry("2026-11-30", "写了一段", None, "").unwrap();
        let task = db.create_manual_task(&earlier.id, "旧周任务").unwrap();
        let thread = db.create_thread("毕设", "event").unwrap();
        db.assign_task_thread(&task.id, Some(&thread.id)).unwrap();

        let current = db.get_week("2026-12-07", "2026-12-10").unwrap();
        assert!(current.threads.is_empty());
        let previous = db.get_week("2026-11-30", "2026-12-10").unwrap();
        assert_eq!(previous.threads.len(), 1);
        assert_eq!(previous.threads[0].mention_count, 1);
        assert_eq!(previous.threads[0].last_date, "2026-11-30");
    }
}
