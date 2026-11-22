-- 0001_init — Tidelog 本地库初始结构
-- 已发布的迁移文件禁止修改；后续结构变化一律新增 0002、0003…

CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- 主题线（先建，任务与提及都要引用它）
CREATE TABLE IF NOT EXISTS threads (
  id              TEXT PRIMARY KEY,
  name            TEXT NOT NULL,
  kind            TEXT NOT NULL,                  -- 'event' | 'issue'
  status          TEXT NOT NULL DEFAULT 'active', -- active | dormant | archived
  first_seen_date TEXT NOT NULL,
  last_seen_date  TEXT NOT NULL,
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 线名历史：重命名或合并后旧名仍可检索
CREATE TABLE IF NOT EXISTS thread_aliases (
  thread_id  TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  alias      TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (thread_id, alias)
);

-- 日记录：一天一条
CREATE TABLE IF NOT EXISTS entries (
  id              TEXT PRIMARY KEY,
  log_date        TEXT NOT NULL UNIQUE,           -- 'YYYY-MM-DD' 逻辑日
  body            TEXT NOT NULL DEFAULT '',
  mood            INTEGER,                        -- 1..5，NULL 为未选
  is_rest         INTEGER NOT NULL DEFAULT 0,
  plan            TEXT NOT NULL DEFAULT '',
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 任务条目：AI 条目必须是所属日记录正文的连续子串；手动条目允许脱离正文
CREATE TABLE IF NOT EXISTS tasks (
  id              TEXT PRIMARY KEY,
  entry_id        TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
  text            TEXT NOT NULL,
  char_start      INTEGER,                        -- UTF-16 码元，半开区间；手动条目为 NULL
  char_end        INTEGER,
  source          TEXT NOT NULL,                  -- 'ai' | 'manual'
  thread_id       TEXT REFERENCES threads(id) ON DELETE SET NULL,
  stale           INTEGER NOT NULL DEFAULT 0,     -- 正文改动后不再能对上原文
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 提及：一条线在某天被提到。任务和正文都可以承载提及
CREATE TABLE IF NOT EXISTS thread_mentions (
  id              TEXT PRIMARY KEY,
  thread_id       TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  entry_id        TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
  log_date        TEXT NOT NULL,
  task_id         TEXT REFERENCES tasks(id) ON DELETE SET NULL,
  quote           TEXT NOT NULL DEFAULT '',
  source          TEXT NOT NULL,                  -- 'manual' | 'ai_confirmed'
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 周期摘要：一周/月/年一条，可多版
CREATE TABLE IF NOT EXISTS summaries (
  id              TEXT PRIMARY KEY,
  kind            TEXT NOT NULL,                  -- 'week' | 'month' | 'year'
  period_start    TEXT NOT NULL,
  period_end      TEXT NOT NULL,
  version         INTEGER NOT NULL DEFAULT 1,
  body            TEXT NOT NULL DEFAULT '',
  edited          INTEGER NOT NULL DEFAULT 0,
  generated_at    TEXT,
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT,
  UNIQUE (kind, period_start, version)
);

-- 冲突副本：合并时被判定为旧版的另一版，永不自动删除
CREATE TABLE IF NOT EXISTS conflict_copies (
  id          TEXT PRIMARY KEY,
  table_name  TEXT NOT NULL,
  row_id      TEXT NOT NULL,
  payload     TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  resolved_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_tasks_entry   ON tasks(entry_id)             WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_tasks_thread  ON tasks(thread_id)            WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_mention_thr   ON thread_mentions(thread_id, log_date) WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_mention_entry ON thread_mentions(entry_id)   WHERE deleted_at IS NULL;
CREATE INDEX IF NOT EXISTS idx_sum_period    ON summaries(kind, period_start);
CREATE INDEX IF NOT EXISTS idx_entries_date  ON entries(log_date);