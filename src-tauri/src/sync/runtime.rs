use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::db::{AppError, Db, meta_get};

use super::{IDLE_TIMEOUT_SECS, SERVICE_TYPE, SYNC_PORT_RANGE};

pub struct SyncRuntime {
    pub inner: Arc<Inner>,
}

impl SyncRuntime {
    pub fn new(db: Db, data_dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            inner: Arc::new(Inner {
                db,
                data_dir,
                http,
                state: Mutex::new(RuntimeState::default()),
            }),
        }
    }
}

pub struct Inner {
    db: Db,
    data_dir: PathBuf,
    http: reqwest::Client,
    state: Mutex<RuntimeState>,
}

#[derive(Default)]
struct RuntimeState {
    listening: Option<ListenerHandle>,
    discovered: HashMap<String, DiscoveredDevice>,
    pending_pair: Option<PendingPair>,
    initiator: Option<InitiatorState>,
}

struct ListenerHandle {
    port: u16,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    mdns: Option<mdns_sd::ServiceDaemon>,
    last_activity: Instant,
}

#[derive(Clone)]
pub struct DiscoveredDevice {
    pub device_id: String,
    pub device_name: String,
    pub addr: String,
}

pub struct PendingPair {
    pub device_id: String,
    pub device_name: String,
    pub challenge: String,
    pub expires_at: DateTime<Utc>,
    pub expires_iso: String,
    pub key: Option<[u8; 32]>,
    pub failed_attempts: u8,
}

pub struct InitiatorState {
    pub addr: String,
    pub peer_device_id: String,
    pub peer_device_name: String,
    pub code: String,
    pub key: [u8; 32],
    pub challenge: String,
    pub expires_at: DateTime<Utc>,
    pub expires_iso: String,
    pub state: String,
    pub error: Option<String>,
}

pub struct InitiatorProbe {
    pub addr: String,
    pub peer_device_id: String,
    pub challenge: String,
    pub key: [u8; 32],
    pub state: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerView {
    pub device_id: String,
    pub device_name: String,
    pub last_addr: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairView {
    pub role: String,
    pub state: String,
    pub device_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingPairView {
    pub device_name: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredView {
    pub device_id: String,
    pub device_name: String,
    pub addr: String,
    pub paired: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStateView {
    pub device_id: String,
    pub device_name: String,
    pub listening: bool,
    pub port: Option<u16>,
    pub addresses: Vec<String>,
    pub discovered: Vec<DiscoveredView>,
    pub peer: Option<PeerView>,
    pub pair: Option<PairView>,
    pub pending_pair: Option<PendingPairView>,
    pub unresolved_conflicts: i64,
}

#[derive(Debug, Clone)]
pub struct PeerRow {
    pub device_id: String,
    pub device_name: String,
    pub recv_seq: i64,
    pub last_addr: String,
    #[allow(dead_code)]
    pub paired_at: String,
    pub last_synced_at: Option<String>,
}

impl Inner {
    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn data_dir(&self) -> &std::path::Path {
        &self.data_dir
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    fn state(&self) -> MutexGuard<'_, RuntimeState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn local_device_id(&self) -> Result<String, AppError> {
        let conn = self.db.lock()?;
        meta_get(&conn, "deviceId")
    }

    pub fn local_device_name(&self) -> Result<String, AppError> {
        self.db.device_name()
    }

    pub fn touch_activity(&self) {
        let mut state = self.state();
        if let Some(listener) = state.listening.as_mut() {
            listener.last_activity = Instant::now();
        }
    }

    fn upsert_discovered(&self, device_id: String, device_name: String, addr: String) {
        self.state().discovered.insert(
            device_id.clone(),
            DiscoveredDevice {
                device_id,
                device_name,
                addr,
            },
        );
    }

    pub fn clear_discovered(&self) {
        self.state().discovered.clear();
    }

    pub fn listening_port(&self) -> Option<u16> {
        self.state()
            .listening
            .as_ref()
            .map(|listener| listener.port)
    }

    pub fn set_listener(
        &self,
        port: u16,
        shutdown: tokio::sync::oneshot::Sender<()>,
        mdns: Option<mdns_sd::ServiceDaemon>,
    ) {
        let mut state = self.state();
        state.discovered.clear();
        state.listening = Some(ListenerHandle {
            port,
            shutdown: Some(shutdown),
            mdns,
            last_activity: Instant::now(),
        });
    }

    pub fn stop_listening(&self) {
        let handle = self.state().listening.take();
        if let Some(mut listener) = handle {
            if let Some(shutdown) = listener.shutdown.take() {
                let _ = shutdown.send(());
            }
            if let Some(mdns) = listener.mdns.take() {
                let _ = mdns.shutdown();
            }
        }
        self.clear_discovered();
    }

    pub fn on_serve_end(&self, port: u16) {
        let should_clear = {
            let mut state = self.state();
            if state.listening.as_ref().map(|listener| listener.port) == Some(port) {
                if let Some(mdns) = state
                    .listening
                    .take()
                    .and_then(|mut listener| listener.mdns.take())
                {
                    let _ = mdns.shutdown();
                }
                true
            } else {
                false
            }
        };
        if should_clear {
            self.clear_discovered();
        }
    }

    /// 3 分钟无活动自动关闭监听。
    pub fn take_if_idle(&self) -> bool {
        let mut state = self.state();
        let idle = state
            .listening
            .as_ref()
            .map(|listener| {
                listener.last_activity.elapsed() >= Duration::from_secs(IDLE_TIMEOUT_SECS)
            })
            .unwrap_or(false);
        if !idle {
            return false;
        }
        if let Some(mut listener) = state.listening.take() {
            if let Some(shutdown) = listener.shutdown.take() {
                let _ = shutdown.send(());
            }
            if let Some(mdns) = listener.mdns.take() {
                let _ = mdns.shutdown();
            }
        }
        state.discovered.clear();
        true
    }

    pub fn set_pending_pair(&self, pending: Option<PendingPair>) {
        self.state().pending_pair = pending;
    }

    pub fn with_pending_pair<T>(&self, action: impl FnOnce(&mut Option<PendingPair>) -> T) -> T {
        let mut state = self.state();
        if let Some(pending) = &state.pending_pair
            && pending.expires_at <= Utc::now()
        {
            state.pending_pair = None;
        }
        action(&mut state.pending_pair)
    }

    pub fn pending_pair_view(&self) -> Option<PendingPairView> {
        self.with_pending_pair(|pending| {
            pending.as_ref().map(|pending| PendingPairView {
                device_name: pending.device_name.clone(),
                expires_at: pending.expires_iso.clone(),
            })
        })
    }

    pub fn set_initiator(&self, initiator: Option<InitiatorState>) {
        self.state().initiator = initiator;
    }

    pub fn initiator_probe(&self) -> Option<InitiatorProbe> {
        let state = self.state();
        let initiator = state.initiator.as_ref()?;
        Some(InitiatorProbe {
            addr: initiator.addr.clone(),
            peer_device_id: initiator.peer_device_id.clone(),
            challenge: initiator.challenge.clone(),
            key: initiator.key,
            state: initiator.state.clone(),
            expires_at: initiator.expires_at,
        })
    }

    pub fn update_initiator_state(&self, new_state: &str, error: Option<String>) {
        let mut state = self.state();
        if let Some(initiator) = state.initiator.as_mut() {
            initiator.state = new_state.to_string();
            initiator.error = error;
        }
    }

    pub fn snapshot_state(&self) -> SyncStateView {
        let device_id = self.local_device_id().unwrap_or_default();
        let device_name = self.local_device_name().unwrap_or_default();
        let (listening, port, discovered) = {
            let state = self.state();
            let listening = state.listening.is_some();
            let port = state.listening.as_ref().map(|listener| listener.port);
            let discovered = state
                .discovered
                .values()
                .cloned()
                .map(|item| (item.device_id, item.device_name, item.addr))
                .collect::<Vec<_>>();
            (listening, port, discovered)
        };
        let addresses = port.map(local_addresses).unwrap_or_default();
        let peer = super::store::get_peer(&self.db).ok().flatten();
        let paired_id = peer.as_ref().map(|row| row.device_id.clone());
        let discovered = discovered
            .into_iter()
            .map(|(device_id, device_name, addr)| DiscoveredView {
                paired: paired_id.as_deref() == Some(device_id.as_str()),
                device_id,
                device_name,
                addr,
            })
            .collect();
        let pair = {
            let state = self.state();
            match state.initiator.as_ref() {
                None => None,
                Some(initiator)
                    if initiator.expires_at <= Utc::now() && initiator.state != "paired" =>
                {
                    Some(PairView {
                        role: "initiator".to_string(),
                        state: "expired".to_string(),
                        device_name: initiator.peer_device_name.clone(),
                        code: None,
                        expires_at: initiator.expires_iso.clone(),
                        error: Some("配对码已过期，请重新发起".to_string()),
                    })
                }
                Some(initiator) => Some(PairView {
                    role: "initiator".to_string(),
                    state: initiator.state.clone(),
                    device_name: initiator.peer_device_name.clone(),
                    code: if initiator.state == "waiting_code" {
                        Some(initiator.code.clone())
                    } else {
                        None
                    },
                    expires_at: initiator.expires_iso.clone(),
                    error: initiator.error.clone(),
                }),
            }
        };
        let pending_pair = self.pending_pair_view();
        let unresolved_conflicts = self
            .db
            .lock()
            .ok()
            .and_then(|conn| super::merge::unresolved_conflict_count(&conn).ok())
            .unwrap_or(0);
        SyncStateView {
            device_id,
            device_name,
            listening,
            port,
            addresses,
            discovered,
            peer: peer.map(|row| PeerView {
                device_id: row.device_id,
                device_name: row.device_name,
                last_addr: row.last_addr,
                last_synced_at: row.last_synced_at,
            }),
            pair,
            pending_pair,
            unresolved_conflicts,
        }
    }
}

fn local_ipv4_strings() -> Vec<String> {
    let mut ips = if_addrs::get_if_addrs()
        .map(|list| {
            list.into_iter()
                .filter_map(|interface| match interface.addr {
                    if_addrs::IfAddr::V4(v4) if !v4.ip.is_loopback() => Some(v4.ip.to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    ips.sort();
    ips.dedup();
    ips
}

pub fn local_addresses(port: u16) -> Vec<String> {
    local_ipv4_strings()
        .into_iter()
        .map(|ip| format!("{ip}:{port}"))
        .collect()
}

fn start_mdns(inner: &Arc<Inner>, port: u16) -> Option<mdns_sd::ServiceDaemon> {
    let device_id = inner.local_device_id().ok()?;
    let device_name = inner.local_device_name().ok()?;
    let ips = local_ipv4_strings();
    let ip = if ips.is_empty() {
        "127.0.0.1".to_string()
    } else {
        ips.join(",")
    };
    let daemon = match mdns_sd::ServiceDaemon::new() {
        Ok(daemon) => daemon,
        Err(error) => {
            eprintln!("mDNS 启动失败，仅能手输地址：{error}");
            return None;
        }
    };
    let short = &device_id.replace('-', "")[..8.min(device_id.replace('-', "").len())];
    let instance = format!("tidelog-{short}");
    let host = format!("tidelog-{short}.local.");
    let mut props = HashMap::new();
    props.insert("deviceId".to_string(), device_id.clone());
    props.insert("deviceName".to_string(), device_name);
    props.insert("proto".to_string(), "1".to_string());
    let info =
        match mdns_sd::ServiceInfo::new(SERVICE_TYPE, &instance, &host, ip, port, Some(props)) {
            Ok(info) => info,
            Err(error) => {
                eprintln!("mDNS 服务信息无效，仅能手输地址：{error}");
                let _ = daemon.shutdown();
                return None;
            }
        };
    if let Err(error) = daemon.register(info) {
        eprintln!("mDNS 注册失败，仅能手输地址：{error}");
        let _ = daemon.shutdown();
        return None;
    }
    let receiver = match daemon.browse(SERVICE_TYPE) {
        Ok(receiver) => receiver,
        Err(error) => {
            eprintln!("mDNS 浏览失败：{error}");
            return Some(daemon);
        }
    };
    let inner_clone = inner.clone();
    let own_id = device_id;
    std::thread::spawn(move || {
        while let Ok(event) = receiver.recv() {
            if let mdns_sd::ServiceEvent::ServiceResolved(resolved) = event {
                let Some(device_id) = resolved.get_property_val_str("deviceId") else {
                    continue;
                };
                if device_id == own_id {
                    continue;
                }
                let Some(ip) = resolved.get_addresses_v4().into_iter().next() else {
                    continue;
                };
                let device_name = resolved
                    .get_property_val_str("deviceName")
                    .unwrap_or("未命名设备")
                    .to_string();
                inner_clone.upsert_discovered(
                    device_id.to_string(),
                    device_name,
                    format!("{ip}:{}", resolved.get_port()),
                );
            }
        }
    });
    Some(daemon)
}

pub async fn start_sync_listen(inner: &Arc<Inner>) -> Result<super::ListenStart, AppError> {
    if let Some(port) = inner.listening_port() {
        return Ok(super::ListenStart {
            port,
            addresses: local_addresses(port),
        });
    }
    let mut bound = None;
    for port in SYNC_PORT_RANGE {
        match tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await {
            Ok(listener) => {
                bound = Some((listener, port));
                break;
            }
            Err(_) => continue,
        }
    }
    let Some((listener, port)) = bound else {
        return Err(AppError::new(
            "SYNC_FAILED",
            "同步端口 47821–47830 均被占用，无法开启监听",
        ));
    };
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let mdns = start_mdns(inner, port);
    inner.set_listener(port, shutdown_tx, mdns);
    let router = super::server::router(inner.clone());
    let inner_serve = inner.clone();
    tokio::spawn(async move {
        let shutdown = async move {
            let _ = shutdown_rx.await;
        };
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(shutdown)
            .await;
        inner_serve.on_serve_end(port);
    });
    let inner_idle = inner.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            if inner_idle.listening_port().is_none() {
                break;
            }
            inner_idle.take_if_idle();
        }
    });
    Ok(super::ListenStart {
        port,
        addresses: local_addresses(port),
    })
}

pub fn stop_sync_listen(inner: &Arc<Inner>) {
    inner.stop_listening();
}

#[cfg(test)]
pub(crate) async fn start_test_listener(inner: &Arc<Inner>) -> Result<u16, AppError> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| AppError::new("SYNC_FAILED", format!("测试监听失败：{error}")))?;
    let port = listener
        .local_addr()
        .map_err(|error| AppError::new("SYNC_FAILED", error.to_string()))?
        .port();
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    inner.set_listener(port, shutdown_tx, None);
    let router = super::server::router(inner.clone());
    let inner_serve = inner.clone();
    tokio::spawn(async move {
        let shutdown = async move {
            let _ = shutdown_rx.await;
        };
        let _ = axum::serve(listener, router)
            .with_graceful_shutdown(shutdown)
            .await;
        inner_serve.on_serve_end(port);
    });
    Ok(port)
}

#[cfg(test)]
mod tests {
    use super::PeerRow;

    #[test]
    fn peer_row_shape_is_stable() {
        let row = PeerRow {
            device_id: "a".to_string(),
            device_name: "电脑".to_string(),
            recv_seq: 0,
            last_addr: String::new(),
            paired_at: "t".to_string(),
            last_synced_at: None,
        };
        assert_eq!(row.recv_seq, 0);
    }
}
