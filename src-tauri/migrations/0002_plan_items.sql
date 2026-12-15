-- 0002_plan_items — 今日计划（待办）
-- 已发布的迁移文件禁止修改；后续结构变化一律新增 0003…

CREATE TABLE IF NOT EXISTS plan_items (
  id              TEXT PRIMARY KEY,
  log_date        TEXT NOT NULL,              -- 'YYYY-MM-DD' 逻辑日
  text            TEXT NOT NULL,
  done            INTEGER NOT NULL DEFAULT 0,
  carried         INTEGER NOT NULL DEFAULT 0, -- 1 = 从昨天继承 / 旧文本迁移
  position        INTEGER NOT NULL,
  done_at         TEXT,
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

CREATE INDEX IF NOT EXISTS idx_plan_items_date
  ON plan_items(log_date, deleted_at);

-- 每天的计划智能初始化一次（旧文本迁移 / 从昨天继承），避免重复继承
CREATE TABLE IF NOT EXISTS plan_days (
  log_date    TEXT PRIMARY KEY,
  seeded_at   TEXT NOT NULL,
  source_date TEXT
);
