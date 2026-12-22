use chrono::Local;
use serde::Serialize;
use tauri::State;

use crate::ai::{client, prompt};
use crate::db::summaries::{SummaryBody, SummaryBrief, SummaryView, ThreadNote, basis_for_claim};
use crate::db::{AppError, Db, now_iso};
use crate::domain::logical_date::logical_date;
use crate::domain::{blacklist, text};
use crate::secrets;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AiKeyStatus {
    pub configured: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[tauri::command]
pub fn set_ai_key(key: String) -> Result<(), AppError> {
    secrets::set_key(&key)
}

#[tauri::command]
pub fn get_ai_key_status() -> Result<AiKeyStatus, AppError> {
    Ok(AiKeyStatus {
        configured: secrets::configured()?,
    })
}

#[tauri::command]
pub async fn test_ai_connection(db: State<'_, Db>) -> Result<(), AppError> {
    client::test_connection(db.inner()).await
}

#[tauri::command]
pub async fn list_ai_models(db: State<'_, Db>) -> Result<Vec<String>, AppError> {
    client::list_models(db.inner()).await
}

#[tauri::command]
pub async fn extract_tasks(db: State<'_, Db>, date: String) -> Result<Vec<Candidate>, AppError> {
    let db = db.inner();
    let entry = db
        .get_entry(&date)?
        .ok_or_else(|| AppError::validation("当天没有记录"))?;
    if entry.body.trim().is_empty() {
        return Err(AppError::validation("正文为空，不执行提取"));
    }

    let value = client::chat_json(db, &prompt::extract_system(), &entry.body, 512).await?;
    let (kept, dropped) = blacklist::filter(prompt::parse_candidates(&value));
    if dropped > 0 {
        eprintln!("[ai] 黑名单丢弃候选 {dropped} 条");
    }

    let mut candidates = Vec::new();
    for item in kept {
        if let Some((start, end)) = text::locate_substring(&entry.body, &item) {
            candidates.push(Candidate {
                start,
                end,
                text: item,
            });
        }
    }
    Ok(candidates)
}

fn lines_to_did(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

#[tauri::command]
pub async fn generate_week(db: State<'_, Db>, week_start: String) -> Result<SummaryView, AppError> {
    let db = db.inner();
    let today = logical_date(Local::now().naive_local(), db.boundary_hour()?);
    let week = db.get_week(&week_start, &today.format("%Y-%m-%d").to_string())?;

    let has_content = week
        .days
        .iter()
        .any(|day| day.state == "recorded" || day.state == "tasks_only");

    let (did, notes) = if has_content {
        let mut material = String::new();
        for day in week.days.iter().filter(|day| day.state != "future") {
            material.push_str(&format!("{}（{}）\n{}\n", day.date, day.state, day.body));
            for task in day.tasks.iter().filter(|task| !task.stale) {
                material.push_str(&format!("- 任务 {}\n", task.text));
            }
        }
        for thread in &week.threads {
            material.push_str(&format!(
                "线 {}（{}，本周提及 {} 次，id={}）\n",
                thread.name, thread.kind, thread.mention_count, thread.id
            ));
        }
        let value = client::chat_json(db, &prompt::summarize_system(), &material, 1024).await?;
        let (did, notes) = prompt::parse_summary(&value);
        let (did, dropped) = blacklist::filter(did);
        if dropped > 0 {
            eprintln!("[ai] 黑名单丢弃摘要 {dropped} 条");
        }
        let notes: Vec<(String, String)> = notes
            .into_iter()
            .filter(|(id, note)| {
                !blacklist::hits(note) && week.threads.iter().any(|thread| &thread.id == id)
            })
            .collect();
        (did, notes)
    } else {
        (vec!["本周没有记录。".to_string()], Vec::new())
    };

    let mut kept_did = Vec::new();
    let mut basis = Vec::new();
    for claim in did {
        if !has_content {
            kept_did.push(claim);
            continue;
        }
        if let Some(mut item) = basis_for_claim(&claim, &week.days) {
            item.claim = kept_did.len();
            basis.push(item);
            kept_did.push(claim);
        }
    }

    let body = SummaryBody {
        did: kept_did,
        thread_notes: notes
            .into_iter()
            .map(|(id, note)| ThreadNote { id, note })
            .collect(),
        basis,
    };

    let now = now_iso();
    match db.current_summary("week", &week.week_start)? {
        Some(current) if current.edited => db.insert_summary(
            "week",
            &week.week_start,
            &week.week_end,
            current.version + 1,
            &body,
            false,
            Some(&now),
        ),
        Some(current) => db.regenerate_summary(&current.id, &body, &now),
        None => db.insert_summary(
            "week",
            &week.week_start,
            &week.week_end,
            1,
            &body,
            false,
            Some(&now),
        ),
    }
}

#[tauri::command]
pub fn update_summary(
    db: State<'_, Db>,
    summary_id: String,
    body: String,
) -> Result<SummaryView, AppError> {
    let existing = db
        .get_summary(&summary_id)?
        .ok_or_else(|| AppError::validation("摘要不存在"))?;
    let next = SummaryBody {
        did: lines_to_did(&body),
        thread_notes: existing.body.thread_notes.clone(),
        basis: Vec::new(),
    };
    db.update_summary(&summary_id, &next)
}

#[tauri::command]
pub fn save_manual_summary(
    db: State<'_, Db>,
    week_start: String,
    body: String,
) -> Result<SummaryView, AppError> {
    let today = logical_date(Local::now().naive_local(), db.boundary_hour()?);
    let week = db.get_week(&week_start, &today.format("%Y-%m-%d").to_string())?;
    let version = db.next_summary_version("week", &week.week_start)?;
    let next = SummaryBody {
        did: lines_to_did(&body),
        thread_notes: Vec::new(),
        basis: Vec::new(),
    };
    db.insert_summary(
        "week",
        &week.week_start,
        &week.week_end,
        version,
        &next,
        true,
        None,
    )
}

#[tauri::command]
pub fn get_summary(db: State<'_, Db>, summary_id: String) -> Result<SummaryView, AppError> {
    db.get_summary(&summary_id)?
        .ok_or_else(|| AppError::validation("摘要不存在"))
}

#[tauri::command]
pub fn list_summaries(
    db: State<'_, Db>,
    kind: String,
    limit: i64,
) -> Result<Vec<SummaryBrief>, AppError> {
    if kind != "week" && kind != "month" && kind != "year" {
        return Err(AppError::validation("kind 只能是 week、month 或 year"));
    }
    db.list_summaries(&kind, limit.clamp(1, 100))
}
