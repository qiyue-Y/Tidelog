// 同步模块保留发起方（手机）与接收方（桌面）的共享协议代码，各端只暴露自己角色的命令；
// 另一侧实现仅供测试使用，非测试构建抑制对应 dead_code 告警。
#![cfg_attr(not(all(desktop, test)), allow(dead_code))]

pub mod crypto;
pub mod discover;
pub mod keys;
#[cfg(target_os = "android")]
pub mod local_network;
pub mod merge;
pub mod runtime;
pub mod server;
pub mod session;
pub mod store;

use std::net::Ipv4Addr;

use serde::Serialize;

pub const PROTO: u32 = 1;
pub const SCHEMA_VERSION: i64 = 4;
pub const SYNC_PORT_RANGE: std::ops::RangeInclusive<u16> = 47821..=47830;
pub const DISCOVERY_PORT: u16 = 47831;
pub const DISCOVERY_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
#[cfg_attr(not(mobile), allow(dead_code))]
pub const DISCOVERY_TTL: u32 = 1;
pub const DISCOVERY_MAX_PACKET_BYTES: usize = 1024;
#[cfg_attr(not(mobile), allow(dead_code))]
pub const DISCOVERY_SCAN_TIMEOUT_MS: u64 = 2500;
#[cfg_attr(not(mobile), allow(dead_code))]
pub const DISCOVERY_PROBE_INTERVAL_MS: u64 = 400;
pub const DISCOVERY_MAX_SWEEP_HOSTS: u32 = 1024;
pub const IDLE_TIMEOUT_SECS: u64 = 180;
pub const TS_SKEW_SECS: i64 = 300;
pub const PAIR_TTL_SECS: i64 = 300;
pub const PAIR_MAX_ATTEMPTS: u8 = 5;
pub const PAIR_CODE_SPACE: u32 = 1_000_000;
pub const BATCH_ROWS: usize = 200;
pub const MAX_BATCH_BYTES: usize = 1024 * 1024;
pub const LARGE_SYNC_BYTES: u64 = 1024 * 1024;

#[cfg_attr(not(mobile), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDiscoveredPeer {
    pub device_id: String,
    pub device_name: String,
    pub addr: String,
    pub proto: u32,
    pub schema_version: i64,
}

pub struct TableSchema {
    pub name: &'static str,
    pub columns: &'static [&'static str],
    pub rank: usize,
}

pub const SYNC_TABLES: &[TableSchema] = &[
    TableSchema {
        name: "threads",
        columns: &[
            "id",
            "name",
            "kind",
            "status",
            "first_seen_date",
            "last_seen_date",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 0,
    },
    TableSchema {
        name: "entries",
        columns: &[
            "id",
            "log_date",
            "body",
            "mood",
            "is_rest",
            "plan",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 1,
    },
    TableSchema {
        name: "plan_items",
        columns: &[
            "id",
            "log_date",
            "text",
            "done",
            "carried",
            "position",
            "done_at",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 2,
    },
    TableSchema {
        name: "summaries",
        columns: &[
            "id",
            "kind",
            "period_start",
            "period_end",
            "version",
            "body",
            "edited",
            "generated_at",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 3,
    },
    TableSchema {
        name: "tasks",
        columns: &[
            "id",
            "entry_id",
            "text",
            "char_start",
            "char_end",
            "source",
            "thread_id",
            "stale",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 4,
    },
    TableSchema {
        name: "thread_mentions",
        columns: &[
            "id",
            "thread_id",
            "entry_id",
            "log_date",
            "task_id",
            "quote",
            "source",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 5,
    },
    TableSchema {
        name: "thread_aliases",
        columns: &[
            "id",
            "thread_id",
            "alias",
            "created_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 6,
    },
    TableSchema {
        name: "merge_logs",
        columns: &[
            "id",
            "target_thread_id",
            "payload",
            "created_at",
            "undone_at",
            "version_id",
            "base_version_id",
            "updated_at",
            "origin_device",
            "seq",
            "deleted_at",
        ],
        rank: 7,
    },
];

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub applied: u32,
    pub conflicts: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictCopyView {
    pub id: String,
    pub table: String,
    pub row_id: String,
    pub created_at: String,
    pub label: String,
    pub content: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenStart {
    pub port: u16,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPreview {
    pub peer_name: String,
    pub outgoing: TransferSize,
    pub incoming: TransferSize,
    pub needs_confirm: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferSize {
    pub rows: u32,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub applied: u32,
    pub conflicts: u32,
    pub outgoing_rows: u32,
    pub incoming_rows: u32,
}
