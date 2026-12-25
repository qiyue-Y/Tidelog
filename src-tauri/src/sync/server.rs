use std::sync::Arc;

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::db::{AppError, now_iso};

use super::crypto;
use super::keys;
use super::merge::{self, SyncRow};
use super::runtime::{Inner, PeerRow, PendingPair};
use super::store;
use super::{PAIR_MAX_ATTEMPTS, PAIR_TTL_SECS, PROTO, SCHEMA_VERSION};

type Resp = (StatusCode, Vec<u8>, &'static str);

const JSON: &str = "application/json";
const OCTET: &str = "application/octet-stream";

pub fn router(inner: Arc<Inner>) -> Router {
    Router::new()
        .route("/sync/hello", post(hello_handler))
        .route("/sync/pair/start", post(pair_start_handler))
        .route("/sync/pair/verify", post(pair_verify_handler))
        .route("/sync/pair/cancel", post(pair_cancel_handler))
        .route("/sync/summary", post(summary_handler))
        .route("/sync/push", post(push_handler))
        .route("/sync/pull", post(pull_handler))
        .with_state(inner)
}

fn json_ok<T: Serialize>(value: &T) -> Resp {
    match serde_json::to_vec(value) {
        Ok(body) => (StatusCode::OK, body, JSON),
        Err(error) => error_resp(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL",
            &format!("响应序列化失败：{error}"),
        ),
    }
}

fn json_status<T: Serialize>(status: StatusCode, value: &T) -> Resp {
    match serde_json::to_vec(value) {
        Ok(body) => (status, body, JSON),
        Err(error) => error_resp(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL",
            &format!("响应序列化失败：{error}"),
        ),
    }
}

fn error_resp(status: StatusCode, code: &str, message: &str) -> Resp {
    let body = json!({ "error": code, "message": message });
    json_status(status, &body)
}

fn encrypted_ok<T: Serialize>(key: &[u8; 32], value: &T) -> Resp {
    match crypto::encrypt_json(key, value) {
        Ok(body) => (StatusCode::OK, body, OCTET),
        Err(error) => error_resp(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL",
            &error.message,
        ),
    }
}

fn parse_json<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, Resp> {
    serde_json::from_slice(body).map_err(|error| {
        error_resp(
            StatusCode::BAD_REQUEST,
            "BAD_REQUEST",
            &format!("请求不是有效 JSON：{error}"),
        )
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HelloReq {
    #[serde(default)]
    proto: u32,
    #[serde(default)]
    schema_version: i64,
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    device_name: String,
    #[serde(default)]
    recv_seq: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HelloResp {
    proto: u32,
    device_id: String,
    device_name: String,
    recv_seq: i64,
}

fn hello_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    let req: HelloReq = match parse_json(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    if req.proto != PROTO || req.schema_version != SCHEMA_VERSION {
        return error_resp(
            StatusCode::CONFLICT,
            "INCOMPATIBLE",
            "两端应用版本不一致，请先升级",
        );
    }
    let _ = (req.device_name.as_str(), req.recv_seq);
    if req.device_id.trim().is_empty() {
        return error_resp(StatusCode::BAD_REQUEST, "BAD_REQUEST", "缺少 deviceId");
    }
    let own_id = match inner.local_device_id() {
        Ok(id) => id,
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    };
    let own_name = inner.local_device_name().unwrap_or_default();
    let peer = match store::get_peer(inner.db()) {
        Ok(peer) => peer,
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    };
    match peer {
        None => {
            let body = json!({
                "error": "NOT_PAIRED",
                "message": "尚未配对",
                "deviceId": own_id,
                "deviceName": own_name,
            });
            json_status(StatusCode::UNAUTHORIZED, &body)
        }
        Some(peer) if peer.device_id != req.device_id => {
            error_resp(StatusCode::FORBIDDEN, "PEER_LIMIT", "本机已与其它设备配对")
        }
        Some(peer) => json_ok(&HelloResp {
            proto: PROTO,
            device_id: own_id,
            device_name: own_name,
            recv_seq: peer.recv_seq,
        }),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairStartReq {
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    device_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairStartResp {
    challenge: String,
    expires_at: String,
}

fn format_ts(time: chrono::DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn pair_start_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    let req: PairStartReq = match parse_json(body) {
        Ok(req) => req,
        Err(resp) => return resp,
    };
    if req.device_id.trim().is_empty() || req.device_name.trim().is_empty() {
        return error_resp(StatusCode::BAD_REQUEST, "BAD_REQUEST", "设备信息不完整");
    }
    match store::get_peer(inner.db()) {
        Ok(Some(_)) => {
            return error_resp(StatusCode::FORBIDDEN, "PEER_LIMIT", "本机已与其它设备配对");
        }
        Ok(None) => {}
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    }
    let busy = inner.with_pending_pair(|pending| pending.is_some());
    if busy {
        return error_resp(StatusCode::CONFLICT, "PAIRING_BUSY", "已有待确认的配对请求");
    }
    let challenge_bytes = match crypto::random_bytes(16) {
        Ok(bytes) => bytes,
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    };
    let expires_at = Utc::now() + chrono::Duration::seconds(PAIR_TTL_SECS);
    let expires_iso = format_ts(expires_at);
    inner.set_pending_pair(Some(PendingPair {
        device_id: req.device_id,
        device_name: req.device_name,
        challenge: crypto::hex(&challenge_bytes),
        expires_at,
        expires_iso: expires_iso.clone(),
        key: None,
        failed_attempts: 0,
    }));
    json_ok(&PairStartResp {
        challenge: crypto::hex(&challenge_bytes),
        expires_at: expires_iso,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairVerifyPlain {
    ts: String,
    challenge: String,
    #[serde(default)]
    proto: u32,
    #[serde(default)]
    schema_version: i64,
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    device_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairAck {
    ts: String,
    challenge: String,
    device_id: String,
    device_name: String,
}

fn pair_verify_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    inner.with_pending_pair(|pending_slot| {
        let Some(pending) = pending_slot.as_mut() else {
            return error_resp(
                StatusCode::UNAUTHORIZED,
                "PAIR_REJECTED",
                "没有待确认的配对请求",
            );
        };
        let Some(key) = pending.key else {
            return json_status(StatusCode::ACCEPTED, &json!({ "status": "pending" }));
        };
        let plain = match crypto::decrypt_envelope(&key, body) {
            Ok(plain) => plain,
            Err(_) => {
                pending.failed_attempts = pending.failed_attempts.saturating_add(1);
                if pending.failed_attempts >= PAIR_MAX_ATTEMPTS {
                    *pending_slot = None;
                }
                return error_resp(StatusCode::UNAUTHORIZED, "PAIR_REJECTED", "配对码不正确");
            }
        };
        let req: PairVerifyPlain = match serde_json::from_slice(&plain) {
            Ok(req) => req,
            Err(_) => {
                pending.failed_attempts = pending.failed_attempts.saturating_add(1);
                return error_resp(
                    StatusCode::UNAUTHORIZED,
                    "PAIR_REJECTED",
                    "配对校验内容无效",
                );
            }
        };
        if crypto::require_ts(&req.ts).is_err() {
            return error_resp(
                StatusCode::UNAUTHORIZED,
                "STALE",
                "请求时间戳无效或偏差过大",
            );
        }
        if req.proto != PROTO || req.schema_version != SCHEMA_VERSION {
            return error_resp(
                StatusCode::CONFLICT,
                "INCOMPATIBLE",
                "两端应用版本不一致，请先升级",
            );
        }
        let _ = req.device_name;
        if req.challenge != pending.challenge || req.device_id != pending.device_id {
            pending.failed_attempts = pending.failed_attempts.saturating_add(1);
            if pending.failed_attempts >= PAIR_MAX_ATTEMPTS {
                *pending_slot = None;
            }
            return error_resp(StatusCode::UNAUTHORIZED, "PAIR_REJECTED", "配对校验失败");
        }
        let challenge = pending.challenge.clone();
        let device_id = pending.device_id.clone();
        let device_name = pending.device_name.clone();
        let own_id = match inner.local_device_id() {
            Ok(id) => id,
            Err(error) => {
                return error_resp(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL",
                    &error.message,
                );
            }
        };
        let own_name = inner.local_device_name().unwrap_or_default();
        {
            let Ok(conn) = inner.db().lock() else {
                return error_resp(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL",
                    "数据库不可用",
                );
            };
            if let Err(error) = store::save_peer_conn(&conn, &device_id, &device_name, "") {
                return error_resp(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL",
                    &error.message,
                );
            }
        }
        if let Err(error) = keys::save_peer_key(inner.data_dir(), &device_id, &key) {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
        *pending_slot = None;
        let ack = PairAck {
            ts: now_iso(),
            challenge,
            device_id: own_id,
            device_name: own_name,
        };
        encrypted_ok(&key, &ack)
    })
}

fn pair_cancel_core(inner: &Arc<Inner>) -> Resp {
    inner.set_pending_pair(None);
    json_ok(&json!({ "ok": true }))
}

fn authenticate(inner: &Arc<Inner>, body: &[u8]) -> Result<(PeerRow, [u8; 32], Value), Resp> {
    let Some(peer) = store::get_peer(inner.db()).map_err(|error| {
        error_resp(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL",
            &error.message,
        )
    })?
    else {
        return Err(error_resp(
            StatusCode::UNAUTHORIZED,
            "NOT_PAIRED",
            "尚未配对",
        ));
    };
    let key = keys::load_peer_key(inner.data_dir(), &peer.device_id)
        .map_err(|error| {
            error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            )
        })?
        .ok_or_else(|| {
            error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                "配对密钥文件缺失",
            )
        })?;
    let plain = crypto::decrypt_envelope(&key, body)
        .map_err(|_| error_resp(StatusCode::UNAUTHORIZED, "BAD_ENVELOPE", "无法解密请求"))?;
    let value: Value = serde_json::from_slice(&plain).map_err(|_| {
        error_resp(
            StatusCode::BAD_REQUEST,
            "BAD_REQUEST",
            "加密内容不是有效 JSON",
        )
    })?;
    let ts = value.get("ts").and_then(Value::as_str).unwrap_or("");
    if crypto::require_ts(ts).is_err() {
        return Err(error_resp(
            StatusCode::UNAUTHORIZED,
            "STALE",
            "请求时间戳无效或偏差过大",
        ));
    }
    let _ = body;
    Ok((peer, key, value))
}

fn summary_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    let (_peer, key, value) = match authenticate(inner, body) {
        Ok(parts) => parts,
        Err(resp) => return resp,
    };
    let since = value.get("since").and_then(Value::as_i64).unwrap_or(0);
    let own_id = match inner.local_device_id() {
        Ok(id) => id,
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    };
    let result = {
        let Ok(conn) = inner.db().lock() else {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                "数据库不可用",
            );
        };
        merge::delta_stats(&conn, &own_id, since)
    };
    match result {
        Ok((rows, bytes, last_seq)) => encrypted_ok(
            &key,
            &json!({ "ts": now_iso(), "rows": rows, "bytes": bytes, "lastSeq": last_seq }),
        ),
        Err(error) => error_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "SYNC_FAILED",
            &error.message,
        ),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PushResp {
    ts: String,
    applied: u32,
    conflicts: u32,
    last_seq: i64,
}

fn push_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    let (peer, key, value) = match authenticate(inner, body) {
        Ok(parts) => parts,
        Err(resp) => return resp,
    };
    if value.get("proto").and_then(Value::as_u64).map(|v| v as u32) != Some(PROTO) {
        return error_resp(
            StatusCode::CONFLICT,
            "INCOMPATIBLE",
            "两端应用版本不一致，请先升级",
        );
    }
    let rows: Vec<SyncRow> = match value.get("rows").cloned() {
        Some(rows) => match serde_json::from_value(rows) {
            Ok(rows) => rows,
            Err(_) => return error_resp(StatusCode::BAD_REQUEST, "BAD_REQUEST", "rows 格式错误"),
        },
        None => Vec::new(),
    };
    let last_seq = rows
        .iter()
        .filter_map(|row| row.row.get("seq").and_then(Value::as_i64))
        .max()
        .unwrap_or(0);
    let result = (|| -> Result<super::ApplyReport, AppError> {
        let mut conn = inner.db().lock()?;
        let tx = conn.transaction()?;
        let report = merge::apply_rows(&tx, &rows)?;
        store::advance_peer_recv_seq(&tx, &peer.device_id, last_seq, &now_iso())?;
        tx.commit()?;
        Ok(report)
    })();
    match result {
        Ok(report) => encrypted_ok(
            &key,
            &PushResp {
                ts: now_iso(),
                applied: report.applied,
                conflicts: report.conflicts,
                last_seq,
            },
        ),
        Err(error) => error_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "SYNC_FAILED",
            &error.message,
        ),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PullResp {
    ts: String,
    rows: Vec<SyncRow>,
    last_seq: i64,
}

fn pull_core(inner: &Arc<Inner>, body: &[u8]) -> Resp {
    let (peer, key, value) = match authenticate(inner, body) {
        Ok(parts) => parts,
        Err(resp) => return resp,
    };
    let since = value.get("since").and_then(Value::as_i64).unwrap_or(0);
    let _limit = value.get("limit").and_then(Value::as_u64).unwrap_or(200);
    let own_id = match inner.local_device_id() {
        Ok(id) => id,
        Err(error) => {
            return error_resp(
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL",
                &error.message,
            );
        }
    };
    let result = (|| -> Result<Vec<SyncRow>, AppError> {
        let conn = inner.db().lock()?;
        let rows = merge::collect_batch(&conn, &own_id, since)?;
        store::touch_peer_synced(&conn, &peer.device_id, &now_iso())?;
        Ok(rows)
    })();
    match result {
        Ok(rows) => {
            let last_seq = rows
                .iter()
                .filter_map(|row| row.row.get("seq").and_then(Value::as_i64))
                .max()
                .unwrap_or(0);
            encrypted_ok(
                &key,
                &PullResp {
                    ts: now_iso(),
                    rows,
                    last_seq,
                },
            )
        }
        Err(error) => error_resp(
            StatusCode::UNPROCESSABLE_ENTITY,
            "SYNC_FAILED",
            &error.message,
        ),
    }
}

fn respond(resp: Resp) -> Response {
    let (status, body, content_type) = resp;
    (status, [(header::CONTENT_TYPE, content_type)], body).into_response()
}

async fn hello_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(hello_core(&inner, &body))
}

async fn pair_start_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(pair_start_core(&inner, &body))
}

async fn pair_verify_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(pair_verify_core(&inner, &body))
}

async fn pair_cancel_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    let _ = body;
    respond(pair_cancel_core(&inner))
}

async fn summary_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(summary_core(&inner, &body))
}

async fn push_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(push_core(&inner, &body))
}

async fn pull_handler(State(inner): State<Arc<Inner>>, body: Bytes) -> Response {
    inner.touch_activity();
    respond(pull_core(&inner, &body))
}

#[cfg(test)]
pub(crate) fn resp_json(resp: &Resp) -> Value {
    serde_json::from_slice(&resp.1).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Resp, hello_core, pair_start_core, pair_verify_core, resp_json};
    use crate::db::Db;
    use crate::sync::crypto;
    use crate::sync::runtime::{Inner, SyncRuntime};
    use crate::sync::session::submit_pair_code;
    use crate::sync::{PROTO, SCHEMA_VERSION};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tidelog-sync-server-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn inner(tag: &str) -> Arc<Inner> {
        SyncRuntime::new(Db::open_in_memory().unwrap(), temp_dir(tag)).inner
    }

    fn code_of(resp: &Resp) -> u16 {
        resp.0.as_u16()
    }

    fn pair_start_body(device_id: &str, device_name: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "deviceId": device_id,
            "deviceName": device_name,
        }))
        .unwrap()
    }

    fn hello_body(device_id: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "proto": PROTO,
            "schemaVersion": SCHEMA_VERSION,
            "deviceId": device_id,
            "deviceName": "手机",
            "recvSeq": 0,
        }))
        .unwrap()
    }

    fn pair_verify_body(key: &[u8; 32], ts: &str, challenge: &str, peer_id: &str) -> Vec<u8> {
        let plain = serde_json::json!({
            "ts": ts,
            "challenge": challenge,
            "proto": PROTO,
            "schemaVersion": SCHEMA_VERSION,
            "deviceId": peer_id,
            "deviceName": "手机",
        });
        crypto::encrypt_json(key, &plain).unwrap()
    }

    #[test]
    fn hello_and_pair_verify_rules() {
        let inner = inner("rules");
        let own_id = inner.local_device_id().unwrap();

        let hello = hello_core(&inner, &hello_body("peer-a"));
        assert_eq!(code_of(&hello), 401);
        let value = resp_json(&hello);
        assert_eq!(value["error"], "NOT_PAIRED");
        assert_eq!(value["deviceId"], own_id.as_str());

        let start = pair_start_core(&inner, &pair_start_body("peer-a", "手机"));
        assert_eq!(code_of(&start), 200);
        let challenge = resp_json(&start)["challenge"].as_str().unwrap().to_string();
        let busy = pair_start_core(&inner, &pair_start_body("peer-b", "平板"));
        assert_eq!(code_of(&busy), 409);

        // 尚未输入配对码 → 202 pending。
        let pending = pair_verify_core(&inner, b"not-decrypted-yet");
        assert_eq!(code_of(&pending), 202);

        // 输入配对码后可校验；时间戳过旧拒绝。
        submit_pair_code(&inner, "123456").unwrap();
        let key = crypto::derive_key("123456", &own_id, "peer-a").unwrap();
        let stale = pair_verify_core(
            &inner,
            &pair_verify_body(&key, "2000-01-01T00:00:00.000Z", &challenge, "peer-a"),
        );
        assert_eq!(code_of(&stale), 401);
        assert_eq!(resp_json(&stale)["error"], "STALE");

        // 成功校验后 B 记录对端并写出配对密钥文件。
        let ok = pair_verify_core(
            &inner,
            &pair_verify_body(&key, &crypto::now_ts(), &challenge, "peer-a"),
        );
        assert_eq!(code_of(&ok), 200);
        assert_eq!(ok.2, "application/octet-stream");
        assert!(crate::sync::store::get_peer(inner.db()).unwrap().is_some());
        assert!(
            crate::sync::keys::load_peer_key(inner.data_dir(), "peer-a")
                .unwrap()
                .is_some()
        );
        let hello = hello_core(&inner, &hello_body("peer-a"));
        assert_eq!(code_of(&hello), 200);
        assert_eq!(code_of(&hello_core(&inner, &hello_body("peer-b"))), 403);
    }

    #[test]
    fn wrong_code_is_rejected_after_five_attempts() {
        let inner = inner("attempts");
        let start = pair_start_core(&inner, &pair_start_body("peer-a", "手机"));
        assert_eq!(code_of(&start), 200);
        submit_pair_code(&inner, "111111").unwrap();
        let wrong_key = crypto::derive_key("999999", "whatever", "peer-a").unwrap();
        for attempt in 0..5 {
            let resp = pair_verify_core(
                &inner,
                &pair_verify_body(&wrong_key, &crypto::now_ts(), "challenge", "peer-a"),
            );
            assert_eq!(code_of(&resp), 401, "第 {attempt} 次应拒绝");
        }
        // 5 次错误后待确认请求作废，可以重新发起。
        let again = pair_start_core(&inner, &pair_start_body("peer-a", "手机"));
        assert_eq!(code_of(&again), 200);
    }
}
