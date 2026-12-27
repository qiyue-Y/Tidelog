use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::db::{AppError, now_iso};

use super::crypto;
use super::keys;
use super::merge;
use super::runtime::{InitiatorProbe, InitiatorState, Inner, PeerRow, SyncStateView};
use super::store;
use super::{
    BATCH_ROWS, ConflictCopyView, PROTO, SCHEMA_VERSION, SyncPreview, SyncReport, TransferSize,
};

const JSON: &str = "application/json";
const OCTET: &str = "application/octet-stream";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairStartView {
    pub code: String,
    pub expires_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HelloResp {
    device_id: String,
    device_name: String,
    recv_seq: i64,
}

enum HelloOutcome {
    Paired {
        device_id: String,
        device_name: String,
        recv_seq: i64,
    },
    NotPaired {
        device_id: String,
        device_name: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SummaryResp {
    rows: u32,
    bytes: u64,
    #[allow(dead_code)]
    last_seq: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PushResp {
    applied: u32,
    conflicts: u32,
    last_seq: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullResp {
    rows: Vec<merge::SyncRow>,
    last_seq: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairStartResp {
    challenge: String,
    expires_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PairAck {
    ts: String,
    challenge: String,
    device_id: String,
    #[allow(dead_code)]
    device_name: String,
}

struct SyncPlanInternal {
    addr: String,
    peer: PeerRow,
    key: [u8; 32],
    peer_name: String,
    peer_has_mine: i64,
    outgoing: TransferSize,
    incoming: TransferSize,
    needs_confirm: bool,
}

pub fn validate_addr(raw: &str) -> Result<String, AppError> {
    let addr = raw.trim();
    let invalid = || AppError::validation("地址格式应为 IP:端口，例如 192.168.1.5:47821");
    if addr.is_empty() || addr.contains(char::is_whitespace) || addr.contains('/') {
        return Err(invalid());
    }
    let Some((host, port)) = addr.rsplit_once(':') else {
        return Err(invalid());
    };
    if host.is_empty() || host.contains(':') {
        return Err(invalid());
    }
    let port: u16 = port.parse().map_err(|_| invalid())?;
    if port == 0 {
        return Err(invalid());
    }
    Ok(format!("{host}:{port}"))
}

fn err_from_body(status: u16, body: &[u8]) -> AppError {
    let value: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let code = value.get("error").and_then(Value::as_str).unwrap_or("");
    let message = value
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| value.get("error").and_then(Value::as_str))
        .unwrap_or("同步请求失败");
    match (status, code) {
        (401, "NOT_PAIRED") => AppError::new("SYNC_UNPAIRED", "尚未配对，请先完成配对"),
        (401, "PAIR_REJECTED") => AppError::new("SYNC_UNPAIRED", message.to_string()),
        (401, "STALE") => AppError::new("SYNC_FAILED", "两端时间偏差过大，请检查系统时间"),
        (401, "BAD_ENVELOPE") => AppError::new("SYNC_FAILED", "配对密钥不匹配，请重新配对"),
        (403, "PEER_LIMIT") => AppError::new("SYNC_FAILED", "对方已与其它设备配对"),
        (409, "INCOMPATIBLE") => AppError::new("SYNC_INCOMPATIBLE", "两端应用版本不一致，请先升级"),
        (409, "PAIRING_BUSY") => {
            AppError::new("SYNC_FAILED", "对方已有待确认的配对请求，请稍后再试")
        }
        (422, _) => AppError::new("SYNC_FAILED", format!("同步失败：{message}")),
        _ => AppError::new(
            "SYNC_FAILED",
            if message.is_empty() {
                format!("同步请求失败（HTTP {status}）")
            } else {
                format!("{message}（HTTP {status}）")
            },
        ),
    }
}

fn friendly_network_error(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "连接超时".to_string()
    } else {
        "无法连接，请确认对方已开启同步并输入正确的 IP:端口".to_string()
    }
}

async fn http_post(
    inner: &Inner,
    url: &str,
    body: Vec<u8>,
    content_type: &str,
) -> Result<(u16, Vec<u8>), AppError> {
    let response = inner
        .http()
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .body(body)
        .send()
        .await
        .map_err(|error| {
            AppError::new(
                "SYNC_UNREACHABLE",
                format!("{}：{}", friendly_network_error(&error), url),
            )
        })?;
    let status = response.status().as_u16();
    let bytes = response.bytes().await.map_err(|error| {
        AppError::new(
            "SYNC_UNREACHABLE",
            format!("读取响应失败：{}", friendly_network_error(&error)),
        )
    })?;
    Ok((status, bytes.to_vec()))
}

async fn sync_hello(
    inner: &Arc<Inner>,
    addr: &str,
    recv_seq: i64,
) -> Result<HelloOutcome, AppError> {
    let my_id = inner.local_device_id()?;
    let my_name = inner.local_device_name()?;
    let payload = json!({
        "proto": PROTO,
        "schemaVersion": SCHEMA_VERSION,
        "deviceId": my_id,
        "deviceName": my_name,
        "recvSeq": recv_seq,
    });
    let body = serde_json::to_vec(&payload)
        .map_err(|error| AppError::new("SYNC_FAILED", error.to_string()))?;
    let (status, resp) = http_post(inner, &format!("http://{addr}/sync/hello"), body, JSON).await?;
    match status {
        200 => {
            let hello: HelloResp = serde_json::from_slice(&resp).map_err(|error| {
                AppError::new("SYNC_FAILED", format!("握手响应格式错误：{error}"))
            })?;
            Ok(HelloOutcome::Paired {
                device_id: hello.device_id,
                device_name: hello.device_name,
                recv_seq: hello.recv_seq,
            })
        }
        401 => {
            let value: Value = serde_json::from_slice(&resp).unwrap_or(Value::Null);
            if value.get("error").and_then(Value::as_str) == Some("NOT_PAIRED") {
                Ok(HelloOutcome::NotPaired {
                    device_id: value
                        .get("deviceId")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    device_name: value
                        .get("deviceName")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                })
            } else {
                Err(err_from_body(status, &resp))
            }
        }
        _ => Err(err_from_body(status, &resp)),
    }
}

fn resolve_target(inner: &Arc<Inner>, addr: Option<&str>) -> Result<(PeerRow, String), AppError> {
    let peer = store::get_peer(inner.db())?
        .ok_or_else(|| AppError::new("SYNC_UNPAIRED", "尚未配对，请先完成配对"))?;
    let raw = match addr {
        Some(addr) => addr.to_string(),
        None => peer.last_addr.clone(),
    };
    if raw.trim().is_empty() {
        return Err(AppError::validation("请先输入对方地址"));
    }
    let addr = validate_addr(&raw)?;
    Ok((peer, addr))
}

async fn build_plan(inner: &Arc<Inner>, addr: Option<&str>) -> Result<SyncPlanInternal, AppError> {
    let (peer, addr) = resolve_target(inner, addr)?;
    let key = keys::load_peer_key(inner.data_dir(), &peer.device_id)?
        .ok_or_else(|| AppError::new("SYNC_FAILED", "配对密钥缺失，请重新配对"))?;
    let (peer_name, peer_has_mine) = match sync_hello(inner, &addr, peer.recv_seq).await? {
        HelloOutcome::NotPaired { .. } => {
            return Err(AppError::new("SYNC_UNPAIRED", "尚未配对，请先完成配对"));
        }
        HelloOutcome::Paired {
            device_id,
            device_name,
            recv_seq,
        } => {
            if device_id != peer.device_id {
                return Err(AppError::new(
                    "SYNC_FAILED",
                    "对端设备与本机配对记录不一致，请重新配对",
                ));
            }
            (device_name, recv_seq)
        }
    };
    let my_id = inner.local_device_id()?;
    let outgoing = {
        let conn = inner.db().lock()?;
        let (rows, bytes, _) = merge::delta_stats(&conn, &my_id, peer_has_mine)?;
        TransferSize { rows, bytes }
    };
    let request = json!({ "ts": crypto::now_ts(), "since": peer.recv_seq });
    let encrypted = crypto::encrypt_json(&key, &request)?;
    let (status, body) = http_post(
        inner,
        &format!("http://{addr}/sync/summary"),
        encrypted,
        OCTET,
    )
    .await?;
    if status != 200 {
        return Err(err_from_body(status, &body));
    }
    let summary: SummaryResp = crypto::decrypt_json(&key, &body)
        .map_err(|error| AppError::new("SYNC_FAILED", error.message))?;
    let incoming = TransferSize {
        rows: summary.rows,
        bytes: summary.bytes,
    };
    let needs_confirm = merge::needs_confirm(outgoing.bytes, incoming.bytes);
    Ok(SyncPlanInternal {
        addr,
        peer,
        key,
        peer_name,
        peer_has_mine,
        outgoing,
        incoming,
        needs_confirm,
    })
}

pub async fn preview_sync(
    inner: &Arc<Inner>,
    addr: Option<String>,
) -> Result<SyncPreview, AppError> {
    let plan = build_plan(inner, addr.as_deref()).await?;
    store::set_peer_addr(inner.db(), &plan.peer.device_id, &plan.addr)?;
    Ok(SyncPreview {
        peer_name: plan.peer_name,
        outgoing: plan.outgoing,
        incoming: plan.incoming,
        needs_confirm: plan.needs_confirm,
    })
}

pub async fn run_sync(
    inner: &Arc<Inner>,
    addr: Option<String>,
    confirmed: bool,
) -> Result<SyncReport, AppError> {
    let plan = build_plan(inner, addr.as_deref()).await?;
    if plan.needs_confirm && !confirmed {
        return Err(AppError::validation(
            "传输量较大，请先确认预计传输量后再同步",
        ));
    }
    let my_id = inner.local_device_id()?;
    let mut applied = 0u32;
    let mut conflicts = 0u32;
    let mut outgoing_rows = 0u32;
    let mut incoming_rows = 0u32;

    // 推送本机差量（只含 origin_device = 本机且 seq > 对方已收到的游标）。
    let mut out_cursor = plan.peer_has_mine;
    loop {
        let batch = {
            let conn = inner.db().lock()?;
            merge::collect_batch(&conn, &my_id, out_cursor)?
        };
        if batch.is_empty() {
            break;
        }
        let batch_last = batch
            .iter()
            .filter_map(|row| row.row.get("seq").and_then(Value::as_i64))
            .max()
            .unwrap_or(out_cursor);
        let request = json!({
            "ts": crypto::now_ts(),
            "proto": PROTO,
            "rows": batch,
        });
        let encrypted = crypto::encrypt_json(&plan.key, &request)?;
        let (status, body) = http_post(
            inner,
            &format!("http://{}/sync/push", plan.addr),
            encrypted,
            OCTET,
        )
        .await?;
        if status != 200 {
            return Err(err_from_body(status, &body));
        }
        let resp: PushResp = crypto::decrypt_json(&plan.key, &body)
            .map_err(|error| AppError::new("SYNC_FAILED", error.message))?;
        outgoing_rows += batch.len() as u32;
        applied += resp.applied;
        conflicts += resp.conflicts;
        let next_cursor = resp.last_seq.max(batch_last);
        if next_cursor <= out_cursor {
            break;
        }
        out_cursor = next_cursor;
    }

    // 拉取对端差量并按批合并。
    let mut in_cursor = plan.peer.recv_seq;
    loop {
        let request = json!({
            "ts": crypto::now_ts(),
            "since": in_cursor,
            "limit": BATCH_ROWS,
        });
        let encrypted = crypto::encrypt_json(&plan.key, &request)?;
        let (status, body) = http_post(
            inner,
            &format!("http://{}/sync/pull", plan.addr),
            encrypted,
            OCTET,
        )
        .await?;
        if status != 200 {
            return Err(err_from_body(status, &body));
        }
        let resp: PullResp = crypto::decrypt_json(&plan.key, &body)
            .map_err(|error| AppError::new("SYNC_FAILED", error.message))?;
        if resp.rows.is_empty() {
            break;
        }
        let batch_last = resp
            .rows
            .iter()
            .filter_map(|row| row.row.get("seq").and_then(Value::as_i64))
            .max()
            .unwrap_or(0)
            .max(resp.last_seq);
        incoming_rows += resp.rows.len() as u32;
        let report = {
            let mut conn = inner.db().lock()?;
            let tx = conn.transaction()?;
            let report = merge::apply_rows(&tx, &resp.rows)?;
            store::advance_peer_recv_seq(&tx, &plan.peer.device_id, batch_last, &now_iso())?;
            tx.commit()?;
            report
        };
        applied += report.applied;
        conflicts += report.conflicts;
        if batch_last <= in_cursor {
            break;
        }
        in_cursor = batch_last;
    }

    store::set_peer_addr(inner.db(), &plan.peer.device_id, &plan.addr)?;
    {
        let conn = inner.db().lock()?;
        store::touch_peer_synced(&conn, &plan.peer.device_id, &now_iso())?;
    }
    Ok(SyncReport {
        applied,
        conflicts,
        outgoing_rows,
        incoming_rows,
    })
}

async fn pairing_verify_loop(inner: Arc<Inner>) {
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(probe) = inner.initiator_probe() else {
            break;
        };
        if probe.state != "waiting_code" {
            break;
        }
        if Utc::now() >= probe.expires_at {
            inner.update_initiator_state("expired", Some("配对码已过期，请重新发起".to_string()));
            break;
        }
        if let Err(error) = pairing_verify_once(&inner, &probe).await {
            // 网络错误继续等（对方可能稍后才打开同步页）；协议类错误立即结束。
            if error.code == "SYNC_UNREACHABLE" {
                continue;
            }
            inner.update_initiator_state("rejected", Some(error.message));
            break;
        }
        if let Some(probe) = inner.initiator_probe()
            && probe.state == "paired"
        {
            break;
        }
    }
}

async fn pairing_verify_once(inner: &Arc<Inner>, probe: &InitiatorProbe) -> Result<(), AppError> {
    let my_id = inner.local_device_id()?;
    let my_name = inner.local_device_name()?;
    let payload = json!({
        "ts": crypto::now_ts(),
        "challenge": probe.challenge,
        "proto": PROTO,
        "schemaVersion": SCHEMA_VERSION,
        "deviceId": my_id,
        "deviceName": my_name,
    });
    let encrypted = crypto::encrypt_json(&probe.key, &payload)?;
    let (status, body) = http_post(
        inner,
        &format!("http://{}/sync/pair/verify", probe.addr),
        encrypted,
        OCTET,
    )
    .await?;
    match status {
        202 => Ok(()),
        200 => {
            let ack: PairAck = crypto::decrypt_json(&probe.key, &body)
                .map_err(|_| AppError::new("SYNC_FAILED", "对方配对响应校验失败"))?;
            if ack.challenge != probe.challenge || ack.device_id != probe.peer_device_id {
                return Err(AppError::new("SYNC_FAILED", "对方配对响应校验失败"));
            }
            crypto::require_ts(&ack.ts)?;
            store::save_peer(
                inner.db(),
                &probe.peer_device_id,
                &ack.device_name,
                &probe.addr,
            )?;
            keys::save_peer_key(inner.data_dir(), &probe.peer_device_id, &probe.key)?;
            inner.update_initiator_state("paired", None);
            Ok(())
        }
        401 => {
            let error = err_from_body(status, &body);
            Err(AppError::new(
                "SYNC_UNPAIRED",
                if error.message.contains("配对码") {
                    "配对码不正确或已过期".to_string()
                } else {
                    error.message
                },
            ))
        }
        _ => Err(err_from_body(status, &body)),
    }
}

pub async fn request_pair(inner: &Arc<Inner>, addr: &str) -> Result<PairStartView, AppError> {
    let addr = validate_addr(addr)?;
    if store::get_peer(inner.db())?.is_some() {
        return Err(AppError::validation("本机已配对，暂不支持重新配对"));
    }
    let my_id = inner.local_device_id()?;
    let my_name = inner.local_device_name()?;
    let (peer_id, peer_name) = match sync_hello(inner, &addr, 0).await? {
        HelloOutcome::Paired { .. } => {
            return Err(AppError::new("SYNC_FAILED", "对方已配对，可直接同步"));
        }
        HelloOutcome::NotPaired {
            device_id,
            device_name,
        } => {
            if device_id.is_empty() {
                return Err(AppError::new("SYNC_FAILED", "对方设备信息不完整"));
            }
            (device_id, device_name)
        }
    };
    let code = crypto::generate_code()?;
    let key = crypto::derive_key(&code, &my_id, &peer_id)?;
    let body = serde_json::to_vec(&json!({
        "deviceId": my_id,
        "deviceName": my_name,
    }))
    .map_err(|error| AppError::new("SYNC_FAILED", error.to_string()))?;
    let (status, resp) =
        http_post(inner, &format!("http://{addr}/sync/pair/start"), body, JSON).await?;
    if status != 200 {
        return Err(err_from_body(status, &resp));
    }
    let start: PairStartResp = serde_json::from_slice(&resp)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("配对响应格式错误：{error}")))?;
    let expires_at = DateTime::parse_from_rfc3339(&start.expires_at)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| AppError::new("SYNC_FAILED", "对方返回的过期时间无效"))?;
    inner.set_initiator(Some(InitiatorState {
        addr: addr.clone(),
        peer_device_id: peer_id,
        peer_device_name: peer_name,
        code: code.clone(),
        key,
        challenge: start.challenge,
        expires_at,
        expires_iso: start.expires_at.clone(),
        state: "waiting_code".to_string(),
        error: None,
    }));
    let inner_task = inner.clone();
    tokio::spawn(async move {
        pairing_verify_loop(inner_task).await;
    });
    Ok(PairStartView {
        code,
        expires_at: start.expires_at,
    })
}

#[cfg_attr(not(mobile), allow(dead_code))]
pub fn cancel_pair(inner: &Arc<Inner>) -> Result<(), AppError> {
    inner.set_initiator(None);
    inner.set_pending_pair(None);
    Ok(())
}

pub fn submit_pair_code(inner: &Arc<Inner>, code: &str) -> Result<(), AppError> {
    let code = code.trim();
    if code.len() != 6 || !code.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(AppError::validation("配对码为 6 位数字"));
    }
    let my_id = inner.local_device_id()?;
    inner.with_pending_pair(|slot| {
        let Some(pending) = slot.as_mut() else {
            return Err(AppError::validation("没有待确认的配对请求"));
        };
        if pending.key.is_some() {
            return Ok(());
        }
        let key = crypto::derive_key(code, &my_id, &pending.device_id)?;
        pending.key = Some(key);
        Ok(())
    })
}

pub fn reject_pair(inner: &Arc<Inner>) -> Result<(), AppError> {
    inner.set_pending_pair(None);
    Ok(())
}

pub fn get_sync_state(inner: &Arc<Inner>) -> SyncStateView {
    inner.snapshot_state()
}

pub fn list_conflict_copies(inner: &Arc<Inner>) -> Result<Vec<ConflictCopyView>, AppError> {
    merge::list_conflict_copies(inner.db())
}

pub fn resolve_conflict_copy(inner: &Arc<Inner>, id: &str, action: &str) -> Result<(), AppError> {
    merge::resolve_conflict_copy(inner.db(), id, action)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::db::Db;
    use crate::sync::runtime::{SyncRuntime, start_test_listener};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tidelog-sync-session-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn wait_until(mut check: impl FnMut() -> bool, timeout_secs: u64) -> bool {
        for _ in 0..(timeout_secs * 10) {
            if check() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }

    #[test]
    fn validate_addr_rejects_bad_shapes() {
        assert_eq!(
            validate_addr(" 192.168.1.5:47821 ").unwrap(),
            "192.168.1.5:47821"
        );
        assert!(validate_addr("192.168.1.5").is_err());
        assert!(validate_addr("http://192.168.1.5:47821").is_err());
        assert!(validate_addr("192.168.1.5:0").is_err());
        assert!(validate_addr("192.168.1.5:abc").is_err());
    }

    #[tokio::test]
    async fn pair_then_sync_both_directions_and_conflict() {
        let db_a = Db::open_in_memory().unwrap();
        let db_b = Db::open_in_memory().unwrap();
        let dir_a = temp_dir("a");
        let dir_b = temp_dir("b");
        let inner_a = SyncRuntime::new(db_a.clone(), dir_a.clone()).inner;
        let inner_b = SyncRuntime::new(db_b.clone(), dir_b.clone()).inner;
        let port_b = start_test_listener(&inner_b).await.unwrap();
        let addr_b = format!("127.0.0.1:{port_b}");

        let started = request_pair(&inner_a, &addr_b).await.unwrap();
        assert_eq!(started.code.len(), 6);
        submit_pair_code(&inner_b, &started.code).unwrap();
        let paired = wait_until(|| inner_a.snapshot_state().peer.is_some(), 10).await;
        assert!(paired, "配对未完成：{:?}", inner_a.snapshot_state().pair);
        assert_eq!(
            inner_a.snapshot_state().peer.unwrap().device_id,
            inner_b.local_device_id().unwrap()
        );
        assert!(inner_b.snapshot_state().peer.is_some());

        let entry = db_a
            .save_entry("2026-12-25", "A 的日记", Some(4), "")
            .unwrap();
        db_a.create_manual_task(&entry.id, "A 的任务").unwrap();
        let preview = preview_sync(&inner_a, None).await.unwrap();
        assert!(preview.outgoing.rows >= 2);
        assert_eq!(preview.incoming.rows, 0);
        assert!(!preview.needs_confirm);

        let report = run_sync(&inner_a, None, false).await.unwrap();
        assert!(report.outgoing_rows >= 2);
        let b_entry = db_b.get_entry("2026-12-25").unwrap().unwrap();
        assert_eq!(b_entry.body, "A 的日记");
        assert_eq!(b_entry.tasks.len(), 1);

        let report = run_sync(&inner_a, None, false).await.unwrap();
        assert_eq!(report.outgoing_rows, 0);
        assert_eq!(report.incoming_rows, 0);
        assert_eq!(report.applied, 0);
        assert_eq!(report.conflicts, 0);

        db_b.save_entry("2026-12-24", "B 的补记", Some(3), "")
            .unwrap();
        let report = run_sync(&inner_a, None, false).await.unwrap();
        assert_eq!(report.incoming_rows, 1);
        assert_eq!(
            db_a.get_entry("2026-12-24").unwrap().unwrap().body,
            "B 的补记"
        );

        // 并发修改同一天：较晚者胜，落败者进冲突副本。
        db_a.save_entry("2026-12-25", "A 改的", Some(4), "")
            .unwrap();
        tokio::time::sleep(Duration::from_millis(20)).await;
        db_b.save_entry("2026-12-25", "B 改的", Some(2), "")
            .unwrap();
        let report = run_sync(&inner_a, None, false).await.unwrap();
        assert!(report.conflicts >= 1, "report: {report:?}");
        assert_eq!(
            db_a.get_entry("2026-12-25").unwrap().unwrap().body,
            "B 改的"
        );
        let copies = list_conflict_copies(&inner_a).unwrap();
        let restore = copies
            .iter()
            .find(|copy| copy.content.contains("A 改的"))
            .expect("缺少 A 的冲突副本");
        resolve_conflict_copy(&inner_a, &restore.id, "apply").unwrap();
        assert_eq!(
            db_a.get_entry("2026-12-25").unwrap().unwrap().body,
            "A 改的"
        );
        run_sync(&inner_a, None, false).await.unwrap();
        assert_eq!(
            db_b.get_entry("2026-12-25").unwrap().unwrap().body,
            "A 改的"
        );

        inner_a.stop_listening();
        inner_b.stop_listening();
        let _ = std::fs::remove_dir_all(&dir_a);
        let _ = std::fs::remove_dir_all(&dir_b);
    }

    #[tokio::test]
    async fn wrong_pair_code_is_rejected_after_attempts() {
        let db_a = Db::open_in_memory().unwrap();
        let db_b = Db::open_in_memory().unwrap();
        let dir_a = temp_dir("wrong-a");
        let dir_b = temp_dir("wrong-b");
        let inner_a = SyncRuntime::new(db_a, dir_a.clone()).inner;
        let inner_b = SyncRuntime::new(db_b, dir_b.clone()).inner;
        let port_b = start_test_listener(&inner_b).await.unwrap();
        let addr_b = format!("127.0.0.1:{port_b}");

        let started = request_pair(&inner_a, &addr_b).await.unwrap();
        submit_pair_code(&inner_b, "000000").unwrap();
        // 等待 A 轮询（最多约 2 秒），应进入 rejected；B 一直未配对。
        let rejected = wait_until(
            || {
                inner_a
                    .snapshot_state()
                    .pair
                    .map(|pair| pair.state == "rejected")
                    .unwrap_or(false)
            },
            6,
        )
        .await;
        assert!(rejected, "错误配对码未被拒绝");
        assert!(inner_b.snapshot_state().peer.is_none());
        assert!(!started.code.is_empty());
        inner_a.stop_listening();
        inner_b.stop_listening();
        let _ = std::fs::remove_dir_all(&dir_a);
        let _ = std::fs::remove_dir_all(&dir_b);
    }
}
