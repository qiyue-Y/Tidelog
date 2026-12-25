-- 0004_sync — 同步行身份与对端状态
-- 旧表 thread_aliases / merge_logs 的数据拷贝与同步字段回填在 db/schema_v4.rs 中完成。

CREATE TABLE IF NOT EXISTS sync_peers (
  device_id      TEXT PRIMARY KEY,             -- 对端 deviceId；最多一行（两台设备上限）
  device_name    TEXT NOT NULL,
  recv_seq       INTEGER NOT NULL DEFAULT 0,   -- 本机已收到该对端的最大 seq（该对端的 seq 空间）
  last_addr      TEXT NOT NULL DEFAULT '',     -- 上次成功地址 host:port
  paired_at      TEXT NOT NULL,
  last_synced_at TEXT
);

CREATE TABLE thread_aliases_v4 (
  id              TEXT PRIMARY KEY,
  thread_id       TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  alias           TEXT NOT NULL,
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

CREATE TABLE merge_logs_v4 (
  id               TEXT PRIMARY KEY,
  target_thread_id TEXT NOT NULL REFERENCES threads(id),
  payload          TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  undone_at        TEXT,
  version_id       TEXT NOT NULL,
  base_version_id  TEXT,
  updated_at       TEXT NOT NULL,
  origin_device    TEXT NOT NULL,
  seq              INTEGER NOT NULL,
  deleted_at       TEXT
);
