use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::db::AppError;

use super::runtime::Inner;
use super::{
    DISCOVERY_GROUP, DISCOVERY_MAX_PACKET_BYTES, DISCOVERY_MAX_SWEEP_HOSTS, DISCOVERY_PORT,
    DISCOVERY_PROBE_INTERVAL_MS, DISCOVERY_SCAN_TIMEOUT_MS, DISCOVERY_TTL, PROTO, SCHEMA_VERSION,
    SyncDiscoveredPeer,
};

const APP_ID: &str = "tidelog";
const KIND_DISCOVER: &str = "discover";
const KIND_ANNOUNCE: &str = "announce";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DiscoverMessage {
    app: String,
    kind: String,
    proto: u32,
    schema_version: i64,
    device_id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnnounceMessage {
    app: String,
    kind: String,
    proto: u32,
    schema_version: i64,
    device_id: String,
    device_name: String,
    port: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalV4 {
    ip: Ipv4Addr,
    netmask: Ipv4Addr,
    prefixlen: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AnnouncedPeer {
    device_id: String,
    device_name: String,
    port: u16,
}

pub struct DiscoveryHandle {
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
}

impl DiscoveryHandle {
    pub fn stop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
    }
}

fn local_interfaces() -> Vec<LocalV4> {
    let mut list = if_addrs::get_if_addrs()
        .map(|items| {
            items
                .into_iter()
                .filter_map(|interface| match interface.addr {
                    if_addrs::IfAddr::V4(v4)
                        if !v4.ip.is_loopback()
                            && !v4.ip.is_link_local()
                            && !v4.ip.is_unspecified() =>
                    {
                        Some(LocalV4 {
                            ip: v4.ip,
                            netmask: v4.netmask,
                            prefixlen: v4.prefixlen,
                        })
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    list.sort_by_key(|item| (u32::from(item.ip), u32::from(item.netmask)));
    list.dedup();
    list
}

fn same_subnet(ip: Ipv4Addr, interface: LocalV4) -> bool {
    let mask = u32::from(interface.netmask);
    mask != 0 && (u32::from(ip) & mask) == (u32::from(interface.ip) & mask)
}

fn is_local_source(ip: Ipv4Addr, interfaces: &[LocalV4]) -> bool {
    ip.is_loopback() || interfaces.iter().any(|item| same_subnet(ip, *item))
}

fn source_ipv4(addr: SocketAddr) -> Option<Ipv4Addr> {
    match addr.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

#[cfg_attr(not(mobile), allow(dead_code))]
fn subnet_broadcast(interface: LocalV4) -> Ipv4Addr {
    Ipv4Addr::from(u32::from(interface.ip) | !u32::from(interface.netmask))
}

fn sweep_targets(interface: LocalV4) -> Vec<Ipv4Addr> {
    let mask = u32::from(interface.netmask);
    if mask == 0 || interface.prefixlen < 22 {
        return Vec::new();
    }
    let host_bits = 32u32.saturating_sub(u32::from(interface.prefixlen));
    let host_count = 1u64 << host_bits;
    if host_count <= 2 || host_count > u64::from(DISCOVERY_MAX_SWEEP_HOSTS) {
        return Vec::new();
    }
    let network = u32::from(interface.ip) & mask;
    let broadcast = network | !mask;
    let own = u32::from(interface.ip);
    let mut targets = Vec::new();
    for raw in (u64::from(network) + 1)..u64::from(broadcast) {
        if raw as u32 != own {
            targets.push(Ipv4Addr::from(raw as u32));
        }
    }
    targets
}

fn encode_discover(local_device_id: &str) -> Result<Vec<u8>, AppError> {
    let message = DiscoverMessage {
        app: APP_ID.to_string(),
        kind: KIND_DISCOVER.to_string(),
        proto: PROTO,
        schema_version: SCHEMA_VERSION,
        device_id: local_device_id.to_string(),
    };
    serde_json::to_vec(&message)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("生成扫描请求失败：{error}")))
}

fn parse_discover(data: &[u8]) -> Option<DiscoverMessage> {
    if data.is_empty() || data.len() > DISCOVERY_MAX_PACKET_BYTES {
        return None;
    }
    let message: DiscoverMessage = serde_json::from_slice(data).ok()?;
    if message.app != APP_ID
        || message.kind != KIND_DISCOVER
        || message.proto != PROTO
        || message.schema_version != SCHEMA_VERSION
        || message.device_id.trim().is_empty()
    {
        return None;
    }
    Some(message)
}

fn encode_announce(device_id: &str, device_name: &str, port: u16) -> Result<Vec<u8>, AppError> {
    let message = AnnounceMessage {
        app: APP_ID.to_string(),
        kind: KIND_ANNOUNCE.to_string(),
        proto: PROTO,
        schema_version: SCHEMA_VERSION,
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        port,
    };
    serde_json::to_vec(&message)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("生成扫描响应失败：{error}")))
}

fn parse_announce(data: &[u8]) -> Option<AnnouncedPeer> {
    if data.is_empty() || data.len() > DISCOVERY_MAX_PACKET_BYTES {
        return None;
    }
    let message: AnnounceMessage = serde_json::from_slice(data).ok()?;
    if message.app != APP_ID
        || message.kind != KIND_ANNOUNCE
        || message.proto != PROTO
        || message.schema_version != SCHEMA_VERSION
    {
        return None;
    }
    let device_id = message.device_id.trim();
    let device_name = message.device_name.trim();
    if device_id.is_empty()
        || device_name.is_empty()
        || device_name.chars().count() > 40
        || message.port == 0
    {
        return None;
    }
    Some(AnnouncedPeer {
        device_id: device_id.to_string(),
        device_name: device_name.to_string(),
        port: message.port,
    })
}

#[cfg_attr(not(mobile), allow(dead_code))]
fn send_probe(
    socket: &UdpSocket,
    interfaces: &[LocalV4],
    payload: &[u8],
    include_sweep: bool,
) -> Result<bool, AppError> {
    let global_broadcast = SocketAddrV4::new(Ipv4Addr::BROADCAST, DISCOVERY_PORT);
    let group = SocketAddrV4::new(DISCOVERY_GROUP, DISCOVERY_PORT);
    let mut attempts = 0usize;
    let mut succeeded = 0usize;
    let mut last_error: Option<std::io::Error> = None;
    let mut permission_denied = false;
    let mut send = |target: SocketAddrV4| {
        attempts += 1;
        match socket.send_to(payload, target) {
            Ok(_) => succeeded += 1,
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(1));
                match socket.send_to(payload, target) {
                    Ok(_) => succeeded += 1,
                    Err(error) => last_error = Some(error),
                }
            }
            Err(error) => {
                if error.kind() == ErrorKind::PermissionDenied {
                    permission_denied = true;
                }
                last_error = Some(error);
            }
        }
    };
    send(group);
    send(global_broadcast);
    let mut seen_subnets: Vec<(u32, u32)> = Vec::new();
    for interface in interfaces {
        let mask = u32::from(interface.netmask);
        let key = (u32::from(interface.ip) & mask, mask);
        if mask == 0 || seen_subnets.contains(&key) {
            continue;
        }
        seen_subnets.push(key);
        send(SocketAddrV4::new(
            subnet_broadcast(*interface),
            DISCOVERY_PORT,
        ));
        if include_sweep {
            for ip in sweep_targets(*interface) {
                send(SocketAddrV4::new(ip, DISCOVERY_PORT));
            }
        }
    }
    if attempts > 0 && succeeded == 0 {
        if permission_denied {
            return Err(AppError::new(
                "SYNC_FAILED",
                "无法扫描附近电脑：请确认已允许 Tidelog 访问本地网络",
            ));
        }
        if let Some(error) = last_error {
            return Err(AppError::new(
                "SYNC_FAILED",
                format!("无法发送扫描请求：{error}"),
            ));
        }
    }
    Ok(succeeded > 0)
}

#[cfg_attr(not(mobile), allow(dead_code))]
pub async fn scan_peers(local_device_id: &str) -> Result<Vec<SyncDiscoveredPeer>, AppError> {
    let local_device_id = local_device_id.to_string();
    tokio::task::spawn_blocking(move || scan_peers_blocking(&local_device_id))
        .await
        .map_err(|error| AppError::new("SYNC_FAILED", format!("扫描任务失败：{error}")))?
}

#[cfg_attr(not(mobile), allow(dead_code))]
fn scan_peers_blocking(local_device_id: &str) -> Result<Vec<SyncDiscoveredPeer>, AppError> {
    let interfaces = local_interfaces();
    if interfaces.is_empty() {
        return Ok(Vec::new());
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .map_err(|error| AppError::new("SYNC_FAILED", format!("扫描端口绑定失败：{error}")))?;
    let _ = socket.set_broadcast(true);
    let _ = socket.set_multicast_ttl_v4(DISCOVERY_TTL);
    socket
        .set_nonblocking(true)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("设置扫描非阻塞失败：{error}")))?;
    let payload = encode_discover(local_device_id)?;
    send_probe(&socket, &interfaces, &payload, true)?;
    let start = Instant::now();
    let deadline = start + Duration::from_millis(DISCOVERY_SCAN_TIMEOUT_MS);
    let mut second_sent = false;
    let mut found: HashMap<String, SyncDiscoveredPeer> = HashMap::new();
    let mut buffer = [0u8; DISCOVERY_MAX_PACKET_BYTES];
    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        if !second_sent
            && now.duration_since(start) >= Duration::from_millis(DISCOVERY_PROBE_INTERVAL_MS)
        {
            second_sent = true;
            let _ = send_probe(&socket, &interfaces, &payload, false);
        }
        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => {
                let Some(peer) = parse_announce(&buffer[..length]) else {
                    continue;
                };
                let Some(source_ip) = source_ipv4(source) else {
                    continue;
                };
                if peer.device_id == local_device_id || !is_local_source(source_ip, &interfaces) {
                    continue;
                }
                found
                    .entry(peer.device_id.clone())
                    .or_insert_with(|| SyncDiscoveredPeer {
                        addr: format!("{}:{}", source_ip, peer.port),
                        device_id: peer.device_id,
                        device_name: peer.device_name,
                        proto: PROTO,
                        schema_version: SCHEMA_VERSION,
                    });
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) if error.kind() == ErrorKind::TimedOut => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionRefused
                ) =>
            {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    let mut peers: Vec<SyncDiscoveredPeer> = found.into_values().collect();
    peers.sort_by(|left, right| {
        left.device_name
            .cmp(&right.device_name)
            .then(left.device_id.cmp(&right.device_id))
    });
    Ok(peers)
}

pub async fn spawn_responder(
    inner: Arc<Inner>,
    tcp_port: u16,
) -> Result<DiscoveryHandle, AppError> {
    let bind_addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT));
    spawn_responder_on(inner, tcp_port, bind_addr, true)
        .await
        .map(|(handle, _)| handle)
}

async fn spawn_responder_on(
    inner: Arc<Inner>,
    tcp_port: u16,
    bind_addr: SocketAddr,
    join_group: bool,
) -> Result<(DiscoveryHandle, u16), AppError> {
    let socket = UdpSocket::bind(bind_addr).map_err(|error| {
        AppError::new(
            "SYNC_FAILED",
            format!("自动发现端口 {DISCOVERY_PORT} 无法绑定：{error}"),
        )
    })?;
    let port = socket
        .local_addr()
        .map_err(|error| AppError::new("SYNC_FAILED", format!("读取扫描端口失败：{error}")))?
        .port();
    if join_group {
        let interfaces = local_interfaces();
        for interface in &interfaces {
            if let Err(error) = socket.join_multicast_v4(&DISCOVERY_GROUP, &interface.ip) {
                eprintln!("UDP 自动发现组播加入失败（{}）：{error}", interface.ip);
            }
        }
    }
    socket
        .set_nonblocking(true)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("设置非阻塞失败：{error}")))?;
    let socket = tokio::net::UdpSocket::from_std(socket)
        .map_err(|error| AppError::new("SYNC_FAILED", format!("启动自动发现监听失败：{error}")))?;
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let interfaces = local_interfaces();
    tokio::spawn(async move {
        let mut buffer = [0u8; DISCOVERY_MAX_PACKET_BYTES];
        loop {
            tokio::select! {
                _ = &mut shutdown_rx => break,
                result = socket.recv_from(&mut buffer) => {
                    let Ok((length, source)) = result else {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                        continue;
                    };
                    let Some(request) = parse_discover(&buffer[..length]) else {
                        continue;
                    };
                    let Some(source_ip) = source_ipv4(source) else {
                        continue;
                    };
                    if !is_local_source(source_ip, &interfaces) {
                        continue;
                    }
                    let Ok(device_id) = inner.local_device_id() else {
                        continue;
                    };
                    if request.device_id == device_id {
                        continue;
                    }
                    let Ok(device_name) = inner.local_device_name() else {
                        continue;
                    };
                    let Ok(response) = encode_announce(&device_id, &device_name, tcp_port) else {
                        continue;
                    };
                    inner.touch_activity();
                    let _ = socket.send_to(&response, source).await;
                }
            }
        }
    });
    Ok((
        DiscoveryHandle {
            shutdown: Some(shutdown_tx),
        },
        port,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::sync::runtime::SyncRuntime;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tidelog-discover-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn discover_and_announce_round_trip() {
        let request = encode_discover("phone-1").unwrap();
        assert_eq!(parse_discover(&request).unwrap().device_id, "phone-1");
        assert!(parse_discover(b"{}").is_none(), "空对象应被拒绝");
        let announce = encode_announce("desk-1", "  书房电脑  ", 47821).unwrap();
        let peer = parse_announce(&announce).unwrap();
        assert_eq!(peer.device_id, "desk-1");
        assert_eq!(peer.device_name, "书房电脑");
        assert_eq!(peer.port, 47821);
        let mut wrong_kind: serde_json::Value = serde_json::from_slice(&announce).unwrap();
        wrong_kind["kind"] = serde_json::json!("discover");
        assert!(parse_announce(&serde_json::to_vec(&wrong_kind).unwrap()).is_none());
        let mut zero_port: serde_json::Value = serde_json::from_slice(&announce).unwrap();
        zero_port["port"] = serde_json::json!(0);
        assert!(parse_announce(&serde_json::to_vec(&zero_port).unwrap()).is_none());
        let oversized = vec![b' '; DISCOVERY_MAX_PACKET_BYTES + 1];
        assert!(parse_discover(&oversized).is_none());
        assert!(parse_announce(&oversized).is_none());
    }

    #[test]
    fn sweep_only_for_manageable_subnets() {
        let local = LocalV4 {
            ip: Ipv4Addr::new(192, 168, 1, 107),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
        };
        let targets = sweep_targets(local);
        assert_eq!(targets.len(), 253);
        assert!(targets.contains(&Ipv4Addr::new(192, 168, 1, 1)));
        assert!(targets.contains(&Ipv4Addr::new(192, 168, 1, 254)));
        assert!(!targets.contains(&Ipv4Addr::new(192, 168, 1, 107)));
        assert!(!targets.contains(&Ipv4Addr::new(192, 168, 1, 255)));
        let wide = LocalV4 {
            ip: Ipv4Addr::new(10, 0, 1, 7),
            netmask: Ipv4Addr::new(255, 255, 0, 0),
            prefixlen: 16,
        };
        assert!(sweep_targets(wide).is_empty());
        let slash22 = LocalV4 {
            ip: Ipv4Addr::new(10, 0, 0, 7),
            netmask: Ipv4Addr::new(255, 255, 252, 0),
            prefixlen: 22,
        };
        assert_eq!(sweep_targets(slash22).len(), 1021);
    }

    #[test]
    fn subnet_matching_filters_other_networks() {
        let local = LocalV4 {
            ip: Ipv4Addr::new(192, 168, 1, 107),
            netmask: Ipv4Addr::new(255, 255, 255, 0),
            prefixlen: 24,
        };
        assert!(is_local_source(Ipv4Addr::new(192, 168, 1, 104), &[local]));
        assert!(!is_local_source(Ipv4Addr::new(192, 168, 2, 10), &[local]));
        assert!(is_local_source(Ipv4Addr::LOCALHOST, &[local]));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "manual host discovery probe"]
    async fn scanner_discovers_local_responder() {
        let db = Db::open_in_memory().unwrap();
        let dir = temp_dir("scanner");
        let inner = SyncRuntime::new(db, dir.clone()).inner;
        let own_id = inner.local_device_id().unwrap();
        let mut handle = spawn_responder(inner, 47821).await.unwrap();
        let peers = scan_peers("scanner-test").await.unwrap();
        assert!(
            peers.iter().any(|peer| peer.device_id == own_id),
            "未发现本机应答器：{peers:?}"
        );
        handle.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn responder_replies_to_discover_on_loopback() {
        let db = Db::open_in_memory().unwrap();
        let dir = temp_dir("responder");
        let inner = SyncRuntime::new(db, dir.clone()).inner;
        let own_id = inner.local_device_id().unwrap();
        let (mut handle, port) = spawn_responder_on(
            inner,
            48000,
            SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            false,
        )
        .await
        .unwrap();
        let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let request = encode_discover("phone-1").unwrap();
        client
            .send_to(&request, SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
            .unwrap();
        let mut buffer = [0u8; DISCOVERY_MAX_PACKET_BYTES];
        let (length, _) = client.recv_from(&mut buffer).unwrap();
        let peer = parse_announce(&buffer[..length]).unwrap();
        assert_eq!(peer.device_id, own_id);
        assert_eq!(peer.port, 48000);
        assert!(!peer.device_name.is_empty());
        handle.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
