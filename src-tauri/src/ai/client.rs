use std::time::Duration;

use serde_json::{Value, json};

use crate::db::{AppError, Db};
use crate::secrets;

const TIMEOUT: Duration = Duration::from_secs(30);

pub fn unavailable(message: impl Into<String>) -> AppError {
    AppError::new("AI_UNAVAILABLE", message)
}

async fn chat_once(
    base: &str,
    model: &str,
    key: &str,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<String, AppError> {
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| unavailable(format!("客户端初始化失败: {error}")))?;
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let response = client
        .post(&url)
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": user }
            ],
            "response_format": { "type": "json_object" },
            "temperature": 0.2,
            "max_tokens": max_tokens,
        }))
        .send()
        .await
        .map_err(|error| {
            eprintln!("[ai] 请求失败: {error}");
            unavailable("暂时无法连接 AI 服务")
        })?;
    if !response.status().is_success() {
        eprintln!("[ai] HTTP {}", response.status());
        return Err(unavailable("AI 服务返回错误"));
    }
    let payload: Value = response.json().await.map_err(|error| {
        eprintln!("[ai] 响应解析失败: {error}");
        unavailable("AI 响应格式错误")
    })?;
    payload["choices"][0]["message"]["content"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| unavailable("AI 响应缺少内容"))
}

/// 调一次模型并解析 JSON；JSON 解析失败重试一次，仍失败归 AI_UNAVAILABLE。
pub async fn chat_json(
    db: &Db,
    system: &str,
    user: &str,
    max_tokens: u32,
) -> Result<Value, AppError> {
    let (base, model) = db.ai_config()?;
    if base.is_empty() || model.is_empty() {
        return Err(unavailable("尚未配置 AI 地址与模型"));
    }
    let key = secrets::read_key()?.ok_or_else(|| unavailable("尚未配置 AI 密钥"))?;

    let content = chat_once(&base, &model, &key, system, user, max_tokens).await?;
    match serde_json::from_str::<Value>(&content) {
        Ok(value) => Ok(value),
        Err(_) => {
            let retry = chat_once(&base, &model, &key, system, user, max_tokens).await?;
            serde_json::from_str::<Value>(&retry).map_err(|_| unavailable("AI 输出不是合法 JSON"))
        }
    }
}

fn configured_endpoint(db: &Db) -> Result<(String, String, String), AppError> {
    let (base, model) = db.ai_config()?;
    if base.is_empty() {
        return Err(unavailable("尚未配置 AI 服务地址"));
    }
    let key = secrets::read_key()?.ok_or_else(|| unavailable("尚未配置 AI 密钥"))?;
    Ok((base, model, key))
}

fn http_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| unavailable(format!("客户端初始化失败: {error}")))
}

/// 获取 OpenAI 兼容 `/models` 列表（模型 id，去重升序）。
pub async fn list_models(db: &Db) -> Result<Vec<String>, AppError> {
    let (base, _model, key) = configured_endpoint(db)?;
    let url = format!("{}/models", base.trim_end_matches('/'));
    let response = http_client()?
        .get(&url)
        .bearer_auth(&key)
        .send()
        .await
        .map_err(|error| {
            eprintln!("[ai] 模型列表请求失败: {error}");
            unavailable("暂时无法连接 AI 服务")
        })?;
    if !response.status().is_success() {
        eprintln!("[ai] models HTTP {}", response.status());
        return Err(unavailable("AI 服务返回错误"));
    }
    let payload: Value = response.json().await.map_err(|error| {
        eprintln!("[ai] 模型列表解析失败: {error}");
        unavailable("模型列表格式错误")
    })?;
    let mut models: Vec<String> = payload["data"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["id"].as_str())
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    models.sort();
    models.dedup();
    Ok(models)
}

/// 测试按钮：用已配置的地址、模型、密钥发一次最小 chat 请求。
pub async fn test_connection(db: &Db) -> Result<(), AppError> {
    let (base, model, key) = configured_endpoint(db)?;
    if model.is_empty() {
        return Err(unavailable("尚未配置 AI 模型"));
    }
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let response = http_client()?
        .post(&url)
        .bearer_auth(&key)
        .json(&json!({
            "model": model,
            "messages": [{ "role": "user", "content": "ping" }],
            "max_tokens": 1,
            "temperature": 0,
        }))
        .send()
        .await
        .map_err(|error| {
            eprintln!("[ai] 测试请求失败: {error}");
            unavailable("暂时无法连接 AI 服务")
        })?;
    if !response.status().is_success() {
        eprintln!("[ai] test HTTP {}", response.status());
        return Err(unavailable("AI 服务返回错误"));
    }
    Ok(())
}
