-- 0003_merge_logs — 主题合并记录（用于撤销合并）

CREATE TABLE IF NOT EXISTS merge_logs (
  id               TEXT PRIMARY KEY,
  target_thread_id TEXT NOT NULL REFERENCES threads(id),
  payload          TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  undone_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_merge_target
  ON merge_logs(target_thread_id) WHERE undone_at IS NULL;
