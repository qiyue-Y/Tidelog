# SPEC-001 Tidelog 核心闭环

| 项 | 值 |
|---|---|
| 状态 | 已确认 |
| 版本 | 0.24 |
| 日期 | 2026-12-25 |
| 关联 | `PRD.html` v0.22 |
| 覆盖范围 | Windows 桌面端 P0 详细到可直接实现；月/年复盘只定契约；Android 与多端同步暂不实现 |
| 平台 | Windows 桌面（Tauri 2） |

本文把 PRD 的功能需求翻译成可实现的技术决定。PRD 说做什么，本文说怎么落地、边界在哪、哪些地方必须挡住。

---

## 1. 选型

### 1.1 主要决定

| 决定 | 选择 | 理由 | 放掉的方案 |
|---|---|---|---|
| 应用框架 | Tauri 2 | 单二进制体积小、内存低、Rust 侧可做数据库与同步 | Electron（体积与内存都过大） |
| 前端 | Vue 3 + TypeScript + Vite | 已有 Vue 基础，官方模板成熟 | React（学习成本无收益）、Svelte（生态小） |
| 组件库 | 不用 | 全部界面只有 4 个页面，引入组件库带来的主题改造成本高于自己写 | Naive UI / Element Plus |
| 界面与主题 | 方向 D「Lumen」+ 明暗两套 token | macOS 式圆角窗口、左侧栏、卡片分区，蓝色为唯一强调色；暗色服务夜间书写，不改变布局 | A「纸」、B「夜」、C「刻」、E「Broadsheet」、F「Acid Forest」（见 `ui/README.md`） |
| 状态 | Pinia | 与 Vue 3 配套，够用 | 全局单例、无状态管理 |
| 本地库 | SQLite，`rusqlite` + `bundled` | 编译内置 SQLite，不依赖系统 `winsqlite3.dll`。2026-11-22 已从 DSH 删除 Tidelog 工作区并清掉其 ACL/Low 标签，`cl.exe` 可正常执行 `c1.dll`；`check:rs` 12 个测试通过。本机 VS18 的 `vcvars64.bat` 仍坏，未加载 VS 环境的 shell 需手动设 MSVC `PATH/INCLUDE/LIB` | `winsqlite3`（仅当 C 工具链不可用）、`sqlx`、文件 + JSON |
| 迁移 | 手写 SQL 文件 + `rusqlite` 执行，版本号存 `meta` | 不引入额外 crate，迁移逻辑十行 | refinery（依赖过大） |
| 时间 | 本地时间计算用 `chrono`，存库用 UTC ISO8601 | 日期计算天然是本地语义 | 全 UTC（逻辑日会错） |
| 中文分词 | `jieba-rs`，保留名词/动词类词性（`n*` / `v*`） | 「反复出现的词」必须可复现、不依赖网络；实测 jieba-rs 把「拖延 / 熬夜 / 开会」标成 v、「实验」标成 vn，只取 `n*` 会漏掉 PRD 例子 | 交给 AI（不可复现、每次结果不同） |
| AI 接入 | OpenAI 兼容 `/chat/completions`，`base_url` 与 `model` 可配 | DeepSeek 等国内服务都兼容此协议，换供应商只改配置 | 绑定单一 SDK |
| 局域网服务 | `axum` 起临时 HTTP 服务 | 与 Tauri 同进程，端口可控 | WebSocket（首版无实时需求） |
| 局域网服务元数据 | `mdns-sd` | 桌面接收端注册 `_tidelog._tcp.local.`；首版不浏览/不自动发现，手机手输地址 | 只做手动 |
| 密钥存储 | `keyring`（Windows 下即凭据管理器 / DPAPI） | 密钥不落明文、不进配置文件与日志；换 key 不必改系统环境变量 | 环境变量（配置体验差）、明文配置文件（等于不加密） |
| 打包 | `tauri-bundler` | 官方 | — |

### 1.2 密钥与 Android

桌面端密钥来源：**设置页填写，存 Windows 凭据管理器**（`keyring` crate，底层 DPAPI 加密）。进程只在实际调用 AI 时读取，不写入数据库、不写入配置文件、不写日志、不回显。

不放环境变量：换 key 要改系统环境变量并重启应用，配置体验差。不放明文配置文件：用户目录里一份明文密钥，任何本地进程都能读，等于没加密。代价是多一个 Rust 模块和一次系统 API 调用。

**Android 推迟。** PRD v0.2 把移动端移出本期范围，等功能稳定后再做适配。届时 Android 端不调用任何 AI：移动端没有可靠的「用户环境变量」，密钥只能落到应用私有目录或系统 keystore，演进成本高；移动端只做输入（正文、心情）和只读的周摘要浏览。本期的桌面实现不受影响。

### 1.3 逻辑日

「一天」不是 00:00–23:59，而是从 04:00 起算。规则固定为：

```
logical_date(now) = now.hour < 4 ? now.date - 1 天 : now.date
```

- 03:59 写的算前一天，04:00 写的算当天。
- 周界随之顺延：周 = 逻辑日起止的周一至周日。
- 只用设备本地时区，不做跨时区换算，不联网校时。
- 归档时间戳用 UTC，归属日期用逻辑日，两者分开存。

---

## 2. 工程结构

```
Tidelog/
├─ docs/SPECS/                    本文
├─ PRD.html
├─ src-tauri/
│  ├─ Cargo.toml
│  ├─ tauri.conf.json
│  ├─ migrations/
│  │  ├─ 0001_init.sql
│  │  └─ 0002_sync.sql
│  └─ src/
│     ├─ main.rs                  入口，仅启动
│     ├─ lib.rs                   Builder 装配、命令注册
│     ├─ secrets.rs               API Key 读写（Windows 凭据管理器）
│     ├─ commands/                前端可调用的命令，一个模块一类对象
│     ├─ domain/
│     │  ├─ logical_date.rs       逻辑日、周、月、年界
│     │  └─ text.rs               子串校验、UTF-16 偏移换算
│     ├─ db/
│     │  ├─ mod.rs                连接、迁移、meta
│     │  ├─ entries.rs
│     │  ├─ tasks.rs
│     │  ├─ threads.rs
│     │  ├─ summaries.rs
│     │  └─ words.rs              分词与停用词
│     ├─ ai/
│     │  ├─ client.rs             OpenAI 兼容客户端
│     │  ├─ prompt.rs             提示词与黑名单
│     │  ├─ extract.rs
│     │  ├─ summarize.rs
│     │  └─ propose.rs
│     ├─ export/
│     │  ├─ markdown.rs
│     │  └─ json.rs
│     └─ sync/
│        ├─ protocol.rs           P2
│        ├─ transport.rs          P2
│        └─ discovery.rs          P2
└─ src/
   ├─ main.ts
   ├─ App.vue
   ├─ api/                        invoke 的类型化封装
   ├─ stores/
   ├─ views/{Today,Week,Threads,Settings}.vue
   └─ styles/tokens.css
```

`sync/` 在 P2 之前只保留空模块，不注册任何命令。

---

## 3. 数据模型

### 3.1 同步字段的统一约定

所有需要同步的表都带同一组字段，含义固定，后面不再重复解释：

| 字段 | 类型 | 含义 |
|---|---|---|
| `version_id` | TEXT | 本条记录的当前版本号，每次写入重新生成（UUID v4） |
| `base_version_id` | TEXT NULL | 本次写入所基于的上一版 `version_id` |
| `updated_at` | TEXT | 写入时间，ISO8601 UTC 毫秒 |
| `origin_device` | TEXT | 产生本版的设备 id |
| `seq` | INTEGER | 产生本版时设备内的单调序号（全局递增，跨表共用） |
| `deleted_at` | TEXT NULL | 软删除时间。非空即视为已删除，查询一律排除 |

`version_id` / `base_version_id` 只服务于冲突判定（见 §7.3），不参与展示。`seq` 只服务于增量传输。

### 3.2 表结构

```sql
-- 元信息：迁移版本、设备 id、逻辑日边界、seq 计数
CREATE TABLE meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- 主题线（先建，任务与提及都要引用它）
CREATE TABLE threads (
  id              TEXT PRIMARY KEY,
  name            TEXT NOT NULL,
  kind            TEXT NOT NULL,               -- 'event' | 'issue'
  status          TEXT NOT NULL DEFAULT 'active', -- active|dormant|archived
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
CREATE TABLE thread_aliases (
  thread_id       TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  alias           TEXT NOT NULL,
  created_at      TEXT NOT NULL,
  PRIMARY KEY (thread_id, alias)
);

-- 主题合并记录（0003_merge_logs；用于撤销合并，payload 为 JSON 映射）
CREATE TABLE merge_logs (
  id               TEXT PRIMARY KEY,
  target_thread_id TEXT NOT NULL REFERENCES threads(id),
  payload          TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  undone_at        TEXT
);

-- 日记录：一天一条
CREATE TABLE entries (
  id              TEXT PRIMARY KEY,
  log_date        TEXT NOT NULL UNIQUE,        -- 'YYYY-MM-DD' 逻辑日
  body            TEXT NOT NULL DEFAULT '',
  mood            INTEGER,                     -- 1..5，NULL 为未选
  is_rest         INTEGER NOT NULL DEFAULT 0,     -- 旧手动标记，已废弃：休息日由正文与任务条目是否为空派生
  plan            TEXT NOT NULL DEFAULT '',
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 任务条目：必须是所属日记录正文的连续子串
CREATE TABLE tasks (
  id              TEXT PRIMARY KEY,
  entry_id        TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
  text            TEXT NOT NULL,
  char_start      INTEGER,                     -- UTF-16 码元，半开区间；手动条目为 NULL
  char_end        INTEGER,
  source          TEXT NOT NULL,               -- 'ai' | 'manual'
  thread_id       TEXT REFERENCES threads(id) ON DELETE SET NULL,
  stale           INTEGER NOT NULL DEFAULT 0,  -- 正文改动后不再能对上原文
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 提及：一条线在某天被提到。任务和正文都可以承载提及
CREATE TABLE thread_mentions (
  id              TEXT PRIMARY KEY,
  thread_id       TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  entry_id        TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
  log_date        TEXT NOT NULL,
  task_id         TEXT REFERENCES tasks(id) ON DELETE SET NULL,
  quote           TEXT NOT NULL DEFAULT '',    -- 原文片段，给年报当证据
  source          TEXT NOT NULL,               -- 'manual' | 'ai_confirmed'
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);

-- 周期摘要：一周/月/年一条，可多版
CREATE TABLE summaries (
  id              TEXT PRIMARY KEY,
  kind            TEXT NOT NULL,               -- 'week' | 'month' | 'year'
  period_start    TEXT NOT NULL,               -- 逻辑日
  period_end      TEXT NOT NULL,
  version         INTEGER NOT NULL DEFAULT 1,
  body            TEXT NOT NULL DEFAULT '',    -- JSON，结构见 §6.3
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
CREATE TABLE conflict_copies (
  id          TEXT PRIMARY KEY,
  table_name  TEXT NOT NULL,
  row_id      TEXT NOT NULL,
  payload     TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  resolved_at TEXT
);

CREATE INDEX idx_tasks_entry   ON tasks(entry_id)            WHERE deleted_at IS NULL;
CREATE INDEX idx_tasks_thread  ON tasks(thread_id)           WHERE deleted_at IS NULL;
CREATE INDEX idx_mention_thr   ON thread_mentions(thread_id, log_date) WHERE deleted_at IS NULL;
CREATE INDEX idx_mention_entry ON thread_mentions(entry_id)  WHERE deleted_at IS NULL;
CREATE INDEX idx_sum_period    ON summaries(kind, period_start);
CREATE INDEX idx_entries_date  ON entries(log_date);
```

### 3.3 不变量

这些条件任何时刻都必须成立，实现时用代码保证，不只靠数据库约束：

1. `entries.log_date` 全局唯一，一天不存在两条记录。
2. `source = 'ai'` 的任务：两个下标非 NULL，且 `text` 必须等于 `entries.body` 在 `[char_start, char_end)` 上的切片。写入时校验一次；正文之后被修改，重新校验一次，对不上的任务置 `stale = 1`，**不删除**。
3. `source = 'manual'` 的任务：允许脱离正文（两个下标为 NULL），对应「仅任务」日。手动条目永不置 `stale`，正文改动也不影响它。
4. `stale = 1` 的任务不进入周摘要的素材，但在当日列表里以「原文已修改」显示，可手动重建或删除。
5. `threads.first_seen_date` / `last_seen_date` / 提及次数全部派生自 `thread_mentions`，不单独维护计数器。
6. `summaries.edited = 1` 的记录不参与自动重新生成；重新生成产生 `version + 1` 的新行。
7. AI 产出的任务条目，其 `char_start/char_end` 必须由本地重新计算，不信任模型返回的下标。

### 3.4 容量估算

单用户全年约 365 条日记录、1500–3000 条任务、几十条线。五年数据量在 2 万行以内，SQLite 单文件约几 MB。不需要分页、不需要全文索引、不需要缓存层。导出全量在 1 秒内完成。

---

## 4. 命令契约

前端只通过 `invoke` 调用下列命令。命名固定，参数用 camelCase（Tauri 自动转换）。

统一错误结构：

```rust
struct AppError { code: String, message: String }
```

| code | 触发 | 前端处理 |
|---|---|---|
| `VALIDATION_FAILED` | 子串校验失败、日期非法 | 显示 message，保留用户输入 |
| `AI_UNAVAILABLE` | 未配置密钥、网络失败、超时、返回非 JSON | 按钮置灰文案「暂时无法自动处理，可手动填写」 |
| `NOT_FOUND` | 目标记录不存在 | 刷新当前视图 |
| `CONFLICT` | 版本冲突（仅同步） | 保留双方，提示查看副本 |
| `IO_ERROR` | 文件读写失败 | 显示路径与原因 |

### 4.1 日记录

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_logical_date` | — | `{ date, weekStart }` | 按本地时间与 04:00 边界返回今天归属日与周起点；前端不自己算 |
| `get_entry` | `date: string` | `EntryWithTasks \| null` | 不存在返回 null，不自动建行 |
| `save_entry` | `date, body, mood, plan` | `EntryWithTasks` | 不存在则创建；保存后重新校验任务子串；不再接收 `isRest` |
| `list_entries` | `from, to` | `EntryBrief[]` | 只回日期、是否休息、是否有正文、任务数，给周视图用 |
| `delete_entry` | `date` | `void` | 软删除；重复删除幂等；同一天再次 `save_entry` 复用原行并清空 `deleted_at` |

`EntryWithTasks` = `id, date, body, mood, isRest, plan, tasks`。`isRest` 是派生字段（v0.20）：`trim(body)` 为空且没有未删除的任务条目时为 `true`（休息日），否则 `false`；前端不传、不存手动标记，旧 `entries.is_rest` 列保留不读不写。

`EntryBrief` = `date, isRest, hasBody, taskCount`；`list_entries` 只返回区间内未删除的行，按日期升序，给周视图用；`isRest` 同样按 `!hasBody && taskCount == 0` 派生。

`save_entry` 的副作用顺序固定：写 entries → 重新校验该日所有任务 → 返回最新状态。

#### 4.1.1 计划（今日待办，v0.10）

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_plan` | `date` | `PlanItemView[]` | 首次访问时初始化：旧 `entries.plan` 文本按行迁移；逻辑今天再按 §4.1.2 复制未完成项（carried=1） |
| `add_plan_item` | `date, text` | `PlanItemView` | text 去空白后 1..=140 字符；新项 carried=0 |
| `set_plan_item_done` | `id, done` | `PlanItemView` | 当天关闭/重开，写 done_at |
| `delete_plan_item` | `id` | `void` | 软删除；重复删除幂等 |

`PlanItemView` = `id, date, text, done, carried, position`。详细规则与 UI 见 `SPEC-002`。

#### 4.1.2 跨未记录日的继承（v0.16）

- `meta.lastPlanDay` 记录最近一次**在当天**实际初始化的计划日。`get_plan` / `add_plan_item` 以逻辑今天调用时更新它；查看过去日期（`date != today`）不更新。
- 今天首次初始化时，若 `lastPlanDay` 早于今天，就从该日复制未完成、未删除的计划项（carried=1）；`lastPlanDay` 不存在时退回“昨天”，兼容升级前的数据。
- 中间没打开应用的日子不写 `plan_days`、不建计划行（没有正文与任务条目，按休息日处理）；继承直接跨过它们。
- 某天实际打开但计划为空或被删空，`lastPlanDay` 仍更新到该日；次日从它继承 0 条，不再往前找，避免把已删除的旧任务复活。
- 旧 `entries.plan` 文本迁移优先于继承；迁移时同样更新 `lastPlanDay`。

### 4.2 任务

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `extract_tasks` | `date` | `Candidate[]` | 调 AI，结果已过子串校验；AI 不可用抛 `AI_UNAVAILABLE` |
| `accept_task` | `entryId, start, end` | `Task` | 由服务端从正文切片取值，不接受前端传 text |
| `create_manual_task` | `entryId, text` | `Task` | 正文之外的手动条目，正文为空也可用；`text` 由使用者输入，不做子串校验 |
| `delete_task` | `taskId` | `void` | 软删除，正文不动 |
| `assign_task_thread` | `taskId, threadId \| null` | `Task` | 传 null 即取消归属 |

`Candidate` 结构：

```ts
{ start: number; end: number; text: string }
```

M2 状态（2026-12-15）：已实现 `create_manual_task`、`delete_task`（软删除、幂等）与 `accept_task`；`accept_task` 在服务端按 UTF-16 半开区间切片正文，并把写入位置规范到首次出现处。`save_entry` 写完正文后在同一事务里重新校验当天 `source='ai'` 的任务：对不上原位置就置 `stale=1` 并保留，手动条目不参与校验。`extract_tasks` 仍留待 M4，`assign_task_thread` 留待 M5。前端「选中文字建任务」入口已于 v0.20 移除（前端也不再暴露 `acceptTask` 封装）；Rust 命令 `accept_task` 保留，供 M4 收下 AI 候选时使用。

### 4.3 主题线

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `list_threads` | `filter: 'active' \| 'all' \| 'archived'` | `ThreadCard[]` | 含最近三次提及的日期 |
| `get_thread` | `id` | `ThreadDetail` | 按时间正序的提及列表 |
| `create_thread` | `name, kind` | `Thread` | 手动创建 |
| `rename_thread` | `id, name` | `Thread` | 旧名自动进 `thread_aliases` |
| `merge_threads` | `targetId, sourceIds[]` | `Thread` | 提及全部迁移到 target，可撤销 |
| `undo_merge` | `mergeLogId` | `Thread` | 撤销合并 |
| `archive_thread` | `id` | `Thread` | 仅事件线可归档 |
| `unarchive_thread` | `id` | `Thread` | 仅事件线可取消归档（0003 后补充） |
| `add_mention` | `threadId, entryId, quote` | `ThreadMention` | 周复盘原文块里选中片段挂线（「思考」上线入口）；`quote` 为选区文本，服务端在正文定位校验 |

M3 状态（2026-12-15，详见 `SPEC-003`）：已实现 `list_threads` / `create_thread` / `assign_task_thread` / `add_mention`。`assign_task_thread` 同步写 `thread_mentions`（`task_id` = 任务 id、`quote` = 任务文本）；换线/不归类/删除任务会软删除旧提及；`add_mention` 校验选区在正文中并幂等；线的首末提及日与次数全部从 `thread_mentions` 派生。改名、合并、归档仍留 M5。

M5 状态（2026-12-25，详见 `SPEC-007`）：已实现 `get_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread`；`list_threads` 返回派生字段 `dormant` / `mentionCount` / `firstDate` / `lastDate` / `recentDates` 并按活跃非休眠→休眠→已归档排序；休眠按逻辑今天派生（超过 30 天，不写 `status='dormant'`）；合并记录存 `merge_logs`（迁移 `0003_merge_logs.sql`），撤销时还原提及/任务归属与来源主题；`get_week` 取消 `status='active'` 过滤，归档/休眠主题的历史提及仍保留在周复盘。事务内改动的行仍更新 `version_id` / `base_version_id` / `updated_at` / `origin_device` / `seq`。

### 4.4 周期摘要

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_week` | `weekStart` | `WeekView` | 本地数据部分始终可返回 |
| `generate_week` | `weekStart` | `Summary` | 调 AI；已是 `edited` 则新建一版 |
| `update_summary` | `summaryId, body` | `Summary` | 手动编辑，置 `edited = 1` |
| `list_summaries` | `kind, limit` | `SummaryBrief[]` | 历史摘要列表 |

M3 状态（2026-12-15）：`get_week` 已实现本地块，结构见 `SPEC-003` §3.1（`weekStart, weekEnd, days[WeekDay], restCount, threads[WeekThreadDelta], repeatedWords[RepeatedWord]`；`WeekDay.state` 为 `rest` / `tasks_only` / `recorded` / `future`，不再有 `unrecordedCount`）。`generate_week` / `update_summary` / `list_summaries` 留 M4。

`get_week` 的返回结构在设计上分成「本地块」和「AI 块」，AI 不可用时前者照常渲染：

```ts
{
  weekStart: string;
  weekEnd: string;
  days: DaySlot[];            // 七天的日状态（周一..周日）
  restCount: number;
  threads: ThreadDelta[];     // 本周有新增提及的线
  repeatedWords: WordCount[]; // 本地分词结果
  ai: { summary: SummaryDraft | null; error?: string }; // M4 接入
}
```

### 4.5 导出与设置

| 命令 | 入参 | 出参 |
|---|---|---|
| `export_markdown` | `dir, from, to` | `string`（生成的文件路径） |
| `export_json` | `dir` | `string` |
| `get_settings` | — | `Settings` |
| `set_settings` | `Settings` | `Settings` |

`Settings` 在 2b 先只落地 `theme`（`'system' | 'light' | 'dark' | null`，`null` 表示尚未初始化，首次读取落到 `system` 并写回）；`boundaryHour`、`aiBaseUrl`、`aiModel`、`deviceName` 随设置页轮次加入。密钥不在其中，也不出现在 `get_settings` 的返回里。

`theme` 默认 `system`；跟随系统时监听 `prefers-color-scheme` 并实时应用，选 `light` / `dark` 后固定。旧 `localStorage['tidelog-theme']` 在首次启动作为旧偏好迁移到 `meta.theme`，写库成功后删除旧键，之后切换只走 `get_settings` / `set_settings`。

密钥单独走两条命令，只处理存在性：

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `set_ai_key` | `key: string` | `void` | 写入 Windows 凭据管理器，写后不回显、不落库、不进日志 |
| `get_ai_key_status` | — | `{ configured: boolean }` | 只回是否已配置，永不回密钥本身 |

### 4.6 任务便签（v0.15）

窗口与数据命令：

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_sticky_note` | — | `{ enabled, edge }` | 读 `meta.stickyNote` / `meta.stickyEdge`；设置页与便签初始化 |
| `set_sticky_note` | `enabled` | `{ enabled, edge }` | 写开关；主窗口最小化/不可见时才创建收起标签，主窗口打开时不创建；关闭销毁窗口；成功后发 `sticky-changed` |
| `set_sticky_collapsed` | `collapsed` | `edge` | 收起/展开窗口；收起前按当前窗口矩形选择最近支持边并写偏移；返回吸附边 |
| `save_sticky_position` | — | `void` | 展开态拖动后更新最近支持边与对应偏移；前端 400ms 防抖调用 |
| `open_main_window` | — | `void` | 还原、显示并聚焦主窗口 |

这些命令中**碰窗口的全部是 `async fn`**：Tauri 同步命令跑在主线程，创建/移动/显示窗口会等待主线程而自锁；只有 `get_sticky_note` 是同步的纯 DB 读取。

窗口契约：

- label `sticky`；URL `index.html?sticky=1&edge={right|left|top}`；窗口只在主窗口最小化/不可见时创建，初始就是收起标签。
- 支持 `right` / `left` / `top` 三条边；`bottom` 不支持，选择最近边时忽略下边。
- `always_on_top(true)`、`skip_taskbar(true)`、`decorations(false)`、`transparent(true)`、`resizable(false)`、`closable(false)`、`focused(false)`、`shadow(false)`、`no_redirection_bitmap(true)`。
- 展开外层统一 344×424（卡片 320×400，四周 12px 透明边）；收起：右边/左边 40×120（标签 28×96），顶部 96×40（标签 96×28，贴顶）。收起标签只显示 Urbanist 13px 的「TideLog」，不加图标或拖点；卡片和标签不画投影。
- 右侧默认顶部偏移 96px；左/右按 `stickyTop` 夹在 `work_area` 高度内；顶部按 `stickyLeft` 夹在工作区宽度内，并让横条与展开卡片中心对齐。
- 吸附边与偏移：`meta.stickyEdge` + `meta.stickyTop`（左右）或 `meta.stickyLeft`（顶部）；无迁移，旧数据默认 right / 96。
- Windows 会给首次创建的窄窗口套最小宽度，所以创建时先按展开尺寸建、`visible(false)`，再缩到标签并显示。
- ACL：`src-tauri/capabilities/sticky.json`，权限 `core:default` + `core:window:allow-start-dragging`；拖动头部走 `data-tauri-drag-region`。
- 事件：`plan-updated` `{ date, source: 'main' | 'sticky' }`、`theme-changed` `{ theme }`、`sticky-changed` `{ enabled, edge }`。自己发的 event 用 `source` 忽略，避免回环刷新。
- 主窗口 `Resized` / `Focused` 事件触发 `sync_visibility`：开关开启且主窗口最小化或不可见时才创建收起标签；主窗口打开/恢复时销毁标签，开关保持开启。启动时主窗口可见，不创建标签。
- 关闭主窗口改为隐藏到托盘（`hide_main_window`），应用不退出；`Destroyed` 只在托盘退出/`app.exit` 时出现，Rust 仍调 `app.exit(0)` 兜底。便签头部不放关闭按钮，关闭只走设置页开关（`set_sticky_note(false)`）。
- 便签只读 `get_plan` / `set_plan_item_done`；不新增、不编辑、不删除任务，不出现完成率、逾期或提醒。逻辑日到下一个 04:00 自动重载；主窗口仍保持「不自动切当前日期」。
- 自动收起只在窗口到左/右/上任一支持边的距离 ≤64 逻辑像素时触发；鼠标移开 650ms 后判断，不靠近就保持展开。头部不提供收起按钮；从屏幕中间拖回支持边附近再移开才能收起，关闭走设置页开关。

### 4.7 托盘与开机自启动（v0.17）

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `hide_main_window` | — | `void` | 隐藏主窗口并同步便签可见性；关闭主窗口走这里，不退出 |
| `quit_app` | — | `void` | `app.exit(0)`；只由托盘退出路径在保存完成后调用 |
| `get_autostart_enabled` | — | `boolean` | 查询 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `Tidelog` 值 |
| `set_autostart_enabled` | `enabled` | `boolean` | 写入/删除当前用户 Run 值；值内容是 `"<current_exe>" --hidden` |
| `get_close_action` | — | `"tray" \| "exit"` | 读 `meta.closeAction`，缺失/非法回 `tray` |
| `set_close_action` | `action` | `"tray" \| "exit"` | 校验并写 `meta.closeAction`；其他值拒绝 |

- Cargo 开启 `tauri` 的 `tray-icon` feature；托盘菜单 `show` / `quit`，左键点击托盘图标恢复主窗口。`quit` 发 `tray-exit-requested` 给前端，前端 `flushSave()` 成功后调 `quit_app`；保存失败则显示主窗口让用户看到错误。
- 主窗口配置 `visible: false`，`setup` 中根据启动参数 `--hidden` 决定隐藏到托盘还是异步显示主窗口；正常启动不会闪出隐藏窗口。启动隐藏时再跑 `sync_visibility`，让已开启的任务便签按规则出现。
- 开机自启动只写当前用户 Run 键，不需要管理员权限，不新增 Cargo/npm 依赖（调用系统 `reg.exe`，`CREATE_NO_WINDOW`）。
- 关闭主窗口：前端 `onCloseRequested` 拦截，`flushSave()` 成功后按 `meta.closeAction` 分支：`tray` 调 `hide_main_window` 隐藏、不退出；`exit` 调 `quit_app` 退出。默认 `tray`；托盘菜单「退出 Tidelog」不受该设置影响，始终先保存再退出。
- 设置页「启动与托盘」卡拆成两个独立控件：开机自启动开关；关闭主窗口时二选一分段按钮（隐藏到托盘 / 退出应用）。

---

## 5. 前端结构

### 5.1 页面

| 路由 | 页面 | 内容 |
|---|---|---|
| `/` | 今天 | 完整：日期与日期导航、正文、任务条目（M2）、今日计划（待办）、心情（在正文卡头部）；AI 提取入口留待 M4 |
| `/week/:start?` | 周复盘 | 完整：四块 + 归线 + 原文挂线 |
| `/threads` | 主题线 | 完整：列表、合并、归档 |
| `/settings` | 设置 | 完整：日边界、AI 地址与模型、密钥、设备名、外观（跟随系统 / 浅色 / 暗色） |

全局外壳：窗口最大 1280×880，最小 1000×600；无应用内顶栏；左侧 228px 侧栏可折叠为 64px 图标栏（折叠状态存 `localStorage`），主内容区最大 980px；明暗切换在设置页「外观」。窄屏字号缩小与堆叠断点已移除（最小 1000×600）。

Android 推迟，本期不建移动端路由与条件编译分支。将来做时按「今天页 + 只读周摘要」两页实现。

### 5.2 今天页

自上而下：日期与日期导航（箭头 / 自绘月历 / 回今天），同一行右侧心情五档（无底衬背景）；正文卡（头部左侧「今天」或「补写」，下方正文区，正文下方分割线隔开任务条目区：任务列表与添加输入都在正文卡内）；今日计划（待办）卡；卡片纵向排列，间距 16px。

交互细则：

- 日期导航支持前一天、后一天、日历选择和「回今天」。过去日期可补写；未来日期不可选；正文不显示占位文案。不再提供手动休息开关：当天正文与任务条目都为空时自动视为休息日（`isRest` 由后端派生）。
- 切换日期前先保存当前记录：保存函数接收日期+正文+心情+计划（legacy 字段）的快照，不读取切换后的页面状态；保存失败则停在当前日期。
- 正文失焦 800ms 后自动保存，写入 `save_entry`。切换日期或退出前强制保存一次。界面不常驻显示「已保存 / 保存中」，仅保存失败时在正文卡内提示原因。心情点击后立即保存。
- 今日计划为待办列表：新增项当天用强调色，继承项中性色；勾选完成当天关闭，未完成项在下次实际打开计划时从最近一次计划日继承，跨过未记录日；每天只初始化一次（见 SPEC-002）。计划条目之间留 7px 间隙，分隔线画在条目盒之间的空隙中央（上下各 3px），不贴在条目盒上；条目上下内边距 6px。
- 任务条目区位于正文卡内、正文下方，用 1px 分割线与正文隔开（不再有独立任务卡）：输入框回车/加号新增手动条目并保持焦点；删除为软删除、不改正文。没有 entry 行的日期首次加任务时先创建空记录，因此可产生「仅任务」日。AI 来源条目在正文改动后失配时显示「原文已修改」并保留；手动条目永不失配。不再提供「将选中文字建为任务」的选区入口（v0.20 移除）。AI 提取按钮与候选高亮留待 M4。
- 心情五档用本地内嵌的 Tabler Icons 单色表情图标（`mood-sad-2` / `mood-sad` / `mood-empty` / `mood-smile` / `mood-happy`，MIT，许可证随 `src/assets/icons/` 保留），选中为强调色；`aria-label` 与 `title` 保留文字档位。互斥单选，再次点击已取消；位于日期行右侧、与日期同一行，选择器无底衬背景。
- 正文卡头部显示「今天」或蓝色「补写」徽标；点击正文/计划标题会聚焦对应输入；正文卡的分隔线在标题下方（整宽），输入区本身不再画下划线；「回今天」为图标按钮。
- 计划回车后保持输入焦点，连续录入；提示文案不含「回车确认」。

### 5.3 周复盘页

M3 已实现（2026-12-15，详见 `SPEC-003`）：周导航（前一周 / 后一周 / 回到本周，未来周不可进入；当前周标「本周尚未结束」）；① 本周做了什么（空态占位）；② 本周动过的线 + 任务归线（两步点选、不归类、新建线）；③ 反复出现的词（本地分词，无重复整块不显示）；④ 原文（默认折叠，展开到每天显示正文 + 任务 + 心情，可选中正文片段挂到线）。

归线的交互是两步点选：

```
点一条任务 → 选中态（描边加粗）
点一条线   → 归属完成，任务行尾部显示「→ 线名」
点「不归类」→ 清除归属
```

归线只在任务粒度上发生，不对整天记录操作。

### 5.4 视觉基线

不引入组件库，用一套 CSS 变量描述颜色、间距、圆角、字号。

- 窗口与结构：最大 1280×880，最小 1000×600；无应用内顶栏；左侧 228px 侧栏可折叠为 64px 图标栏，主内容区最大 980px。
- 颜色分两套：`:root` 浅色，`html[data-theme="dark"]` 覆盖；组件只引用语义变量，不写死色值。
  - 浅色：桌面 `#dfdedb`、窗口 `#f2f1ec`、内容 `#f7f6f1`、卡片 `#fffdf8`、正文 `#26251e`、次级 `#5a5850`、强调 `#2456d6`。
  - 暗色：桌面 `#1a1915`、窗口 `#23221c`、内容 `#1e1d18`、卡片 `#292822`、正文 `#dfdedb`、次级 `#9e9d99`、强调 `#7ea2ff`。
- 圆角同一套：窗口 20、卡片 16、面板 12、控件 9–10；侧栏、标题栏、卡片不另起一套。
- 字体：西文/数字默认系统 `Segoe UI`；中文与日期数字用 `OPPO Sans 4.0`（官方可变字体，原样 TTF 打包到 `src/assets/fonts/`；按用户 2026-11-28 确认不再署名；禁止修改字体文件、禁止单独分发字体）；品牌名用 Urbanist，等宽数字用 DM Mono；全局默认字重 450（标签 500、标题/按钮 600 不变），缓解无 hinting 字体在 100% 缩放下的偏淡；Urbanist / DM Mono 以 WOFF2 本地打包，不走 Google Fonts。桌面小字最小 15px（12px 档 +3；13px/13.5px 档 +3；导航 15、计划 16），小字不用 600 字重、不加中文字距。正文 17px / 1.9，最大 62ch。
- 切换入口在设置页「外观」，三态分段控件：跟随系统 / 浅色 / 暗色。默认跟随系统；选 `system` 时监听 `prefers-color-scheme` 实时应用，选浅色或暗色后固定。切换只改 `data-theme`，字号、行高、栏宽不变。
- 侧栏选中项用蓝色淡底 + 蓝色图标；蓝色只出现在选中态、主按钮和焦点环，正文保持中性。
- 第 1 轮保留 Tauri 原生标题栏；D 原型的红黄绿窗口按钮不搬，应用内顶栏承担品牌、Rust 通道状态与明暗切换。自绘标题栏需要额外窗口权限，后续再评估。

### 5.5 任务便签窗口

- `src/main.ts` 按查询参数 `?sticky=1` 挂 `StickyNote.vue`，不挂 `App.vue`；`html[data-window="sticky"]` 把根背景改透明，卡片自己画背景，不画投影。便签窗口只在主窗口最小化/不可见时创建，加载时固定从收起标签开始。
- 收起态：左/右边是 28×96 竖条按钮，顶部是 96×28 横条按钮；两者都只显示 Urbanist 13px 的「TideLog」，不带图标或拖点。展开态统一 320×400 卡片。悬停展开；靠近左/右/上边缘时鼠标移开 650ms 收起，拖到屏幕中间则保持展开；头部只有「打开 Tidelog」一个按钮，不提供收起/关闭。展开/收起时先让卡片淡出，再改窗口尺寸，避免窗口缩放闪动。
- 便签复用 `src/api/plan.ts` 与 `src/api/sticky.ts`；任务文字、勾选框和完成态与今天页计划一致。空态只写「今天还没有任务」。
- 主题读取 `get_settings`，并监听主窗口 `theme-changed`；系统主题下自行监听 `prefers-color-scheme`。窗口自己不做主题迁移，迁移只由主窗口负责。

---

## 6. AI 层

### 6.1 客户端

- 密钥：从 Windows 凭据管理器读取（见 §1.2），只在实际调用时读，不缓存到磁盘。
- 请求：`POST {baseUrl}/chat/completions`，`response_format = {"type":"json_object"}`。
- `temperature = 0.2`，`max_tokens` 按任务分别设，超时 30 秒。
- 只发必要字段：日期、正文、任务文本、线名与近期提及摘要。不发历史全量、不发设备信息、不发文件路径。
- 失败分类：未配置 → `AI_UNAVAILABLE`；HTTP 非 2xx → `AI_UNAVAILABLE` 并记一条本地日志（不含正文）；JSON 解析失败重试一次，仍失败则 `AI_UNAVAILABLE`。

### 6.2 三个任务

| 任务 | 输入 | 输出 JSON | 本地校验 |
|---|---|---|---|
| `extract_tasks` | 当天正文 | `{"candidates":[{"text":"..."}]}` | 逐个在正文里定位；定位不到丢弃；同时出现多次取第一处；返回 UTF-16 偏移 |
| `summarize_week` | 七天的正文与任务、本周线变动、本地词频 | `{"did":["..."],"threadNotes":[{"id":"...","note":"..."}]}` | `did` 最多 5 条，每条必须能在素材里找到依据；找不到依据的条目丢弃 |
| `propose_links` | 未归线任务 + 线名与最近提及 | `{"links":[{"taskId":"...","threadId":"..."}]}` | id 必须存在；单次最多 20 条 |

模型不返回下标，下标一概由本地重新计算。原因：字符索引在模型侧不可靠，而一旦偏移错位，高亮就会切在句子中间，用户会立刻失去信任。

### 6.3 摘要存储结构

`summaries.body` 存 JSON，形状固定：

```json
{
  "did": ["推进了毕设第三章，文献综述改完，实验脚本跑通。"],
  "threadNotes": [
    { "id": "th_...", "note": "本周推进 3 次" }
  ],
  "basis": [
    { "claim": 0, "entryDates": ["2026-11-04", "2026-11-06"], "taskIds": ["tk_..."] }
  ]
}
```

`basis` 是「摘要中的每一句能指回哪几天」。它不展示，但保留在本地，用于回答「这句是编的还是有出处」。PRD 的可溯源要求落在这里。

### 6.4 提示词约束

系统提示固定包含以下硬规则，顺序与措辞不随调用变化：

1. 只做压缩、串联、定位、计数。
2. 不评价、不建议、不鼓励、不预测。
3. 不生成原文中不存在的事实。
4. 摘要每条不超过一句话，总条数不超过 5。
5. 输出仅为 JSON，不带解释文字。
6. 以下词不得出现在输出中：效率、完成率、坚持、执行力、进步、退步、优秀、不足、应该、建议、加油、继续保持、低于上周、超过平均。

第 6 条在代码里再做一次本地过滤：命中即整条丢弃并记录一次，不静默放行。理由是不能指望模型每次都遵守。

### 6.5 降级矩阵

| 能力 | AI 不可用时 | 数据是否完整 |
|---|---|---|
| 任务提取 | 手动选片段建任务 | 是 |
| 周摘要 | 只渲染本地块（线变动、词频、原文） | 是 |
| 线提议 | 手动创建与归属 | 是 |
| 导出 | 不受影响 | 是 |

---

## 7. 同步协议（P2，契约先定）

> 2026-12-25：桌面端实现见 `docs/SPECS/SPEC-008-lan-sync.md`；`entries`/`summaries` 确定性 id、`thread_aliases`/`merge_logs` 同步列、`sync_peers`、配对/信封/端点/游标细节以 SPEC-008 为准（Android 客户端见 `SPEC-009`）。**角色固定不可颠倒：桌面端只负责接收同步请求（B），手机端只负责发起同步（A）；桌面不发现、不连接对端、不发起同步，手机不监听。**

### 7.1 基本假设

- 两台设备（桌面 + 手机），不设中心。
- 不同时在线是常态，同步是「见面即同步」，不是实时。
- 冲突以条目为最小单位，条目内部不允许字段级拆分合并。

### 7.2 握手

角色固定：手机端只发起、桌面端只接收并应答，二者不可颠倒。以下用 A（手机发起方）、B（桌面接收方）描述：

1. B（桌面）在「开启接收」时注册 mDNS 服务 `_tidelog._tcp.local.`（首版不浏览/不自动发现）；A（手机）直接手输桌面显示或上次成功的 `主机:端口`。
2. A 发 `POST /sync/hello`，带 `{deviceId, deviceName, recvSeqFromB}`。
3. B 校验配对状态，返回 `{deviceId, deviceName, recvSeqFromA}`。未配对则返回 401，走 §7.4 配对。
4. 双方各自判断：对方已有我的哪些记录（`recvSeqFromA` / `recvSeqFromB`），据此生成差量。
5. A 发 `POST /sync/push`，只带 `seq > recvSeqFromA` 的行，含软删除行。
6. B 逐行合并，回 `{applied, conflicts}`；B 反向执行第 5 步。
7. 双方更新 `recvSeq`，落库。

`recvSeq` 存本地，一个对端一行。它表示「我从对方那里已经收到了到哪一号」。因为 `seq` 由产生方单调递增，这个游标不会错位。

### 7.3 合并单行

```
if 本地不存在该 id        → 直接插入
else if 本地.deleted_at 且 远端更新  → 按软删除生效
else if 远端.base_version_id == 本地.version_id → 远端是直接后继，接受
else if 本地.base_version_id == 远端.version_id → 本地更新，忽略远端
else if 远端 == 本地（内容相同）        → 无操作
else                                    → 并发修改
```

并发修改的处理：比较 `updated_at`，晚的胜出；时间相同则比较 `origin_device` 字典序，大者胜。**落败的一方原样写进 `conflict_copies`**，不丢弃、不合并字段。

不选 CRDT 的原因：单用户、冲突极少、且正文是自然语言段落，字段级合并会产生读不通的句子。保住两版让人自己挑，比自动拼出一个缝合物更有用。

### 7.4 配对与传输

- 首次配对：A 显示 6 位数字码，5 分钟过期；B 输入后双方用 `Argon2id(码, salt = 两个 deviceId 排序后拼接)` 派生密钥。
- 传输加密：`XChaCha20-Poly1305`，每请求随机 24 字节 nonce，nonce 明文前缀随包。
- 服务端口 47821，占用则顺延到 47830；握手包携带实际端口。
- B 只在收到 `hello` 后才接受后续请求，空闲 3 分钟自动关闭监听。

### 7.5 已删除与游标清理

- 软删除保留 12 个月，之后物理清理。若一台设备离线超过 12 个月，同步后可能复活已删数据，属于可接受代价，文档里写明。
- 不实现「多端全体一致」的强保证：本协议保证各端最终收敛到同一集合，但不保证任意时刻一致。

### 7.6 明确不做

- 不做实时同步、不做后台常驻监听。
- 不做第三方云盘中转。
- 不做超过两台设备。三台以上需要重新设计，不在本期范围。

---

## 8. 导出格式

### 8.1 Markdown

按周分章、按天成节，摘要与原文并列：

```markdown
# Tidelog · 2026-11-02 ~ 2026-11-08

## 第 45 周

### 本周摘要

- 推进了毕设第三章，文献综述改完，实验脚本跑通。
- 和导师过了一次开题结构，方向暂时没有改动。

**本周动过的线**

- 毕设（事件）· 3 次 · 最近 11/06
- 拖延（问题）· 5 次 · 最近 11/07

**反复出现的词**：拖延 5 次（11/02、11/03、11/04、11/06、11/07）

### 2026-11-04 周三 · 休息日

心情：不错

> 今天改完了第三章的文献综述。把实验脚本跑通了。下午有点拖，刷了两小时手机。

- 任务：改完第三章的文献综述（毕设）
- 任务：把实验脚本跑通了

计划：明天想把实验数据整理一下
```

规则：休息日保留标记；没有任何记录行的日子不输出空节；`stale` 任务标注「原文已修改」；不写入任何日志、设备 id、路径。

### 8.2 JSON

单文件，顶层带 `schemaVersion`，四张表原样数组化，`conflict_copies` 也导出（否则用户无法追溯）。不导出 `meta` 与同步游标。

---

## 9. 边界与错误

| 场景 | 行为 |
|---|---|
| 正文与任务条目都为空 | 允许保存，自动视为休息日（无手动开关），无提示 |
| 只手动加了任务、没写正文 | 日状态为「仅任务」，不算休息日，正常参与周摘要 |
| 正文被改，任务位置失效 | 任务置 `stale`，保留文本，展示「原文已修改」 |
| 同一天重复打开 | 读取同一行，永不新建 |
| 跨零点持续输入 | 以打开编辑器时的逻辑日为准，中途不换天 |
| 周内没有 AI 密钥 | 本地块照常，AI 块显示「可手动填写」 |
| 周只有休息日 | 摘要如实写「本周休息」，不补内容 |
| 周中打开周视图 | 标注「本周尚未结束」，只统计已有天数 |
| 摘要已手动编辑后再生成 | 新建 `version + 1`，旧版保留可切换 |
| 导出目录不可写 | 报 `IO_ERROR`，保留用户已选范围与目录 |
| 线合并 | 提及迁移，可撤销；旧名进别名 |
| 线数量超过 100 | 提示整理，不自动删 |

---

## 10. 测试

只写必要的，不追求覆盖率数字。

**Rust 单元测试**

- 逻辑日：03:59 / 04:00 边界、跨月、跨年、闰年 2 月 29 日。
- 周界：周一为起点，周日为终点，跨年那一周。
- 子串校验：中文、emoji（代理对）、换行、重复出现取第一处、越界、空串。
- UTF-16 偏移与 Rust `char` 偏移互转，含 4 字节字符。
- 合并状态机：§7.3 六个分支逐条断言，含并发落败进 `conflict_copies`。
- entries：插入/读取往返、同日第二次写入的 `version_id` / `base_version_id` / `seq`、非法日期与心情拒绝；休息日派生（正文与任务条目都为空为休息日，有正文或有任务条目即不是，删掉任务后回到休息日，`list_entries` 同样派生）。
- list/delete：区间过滤、已删行排除、软删除幂等、同日再次写入复用原行并清空 `deleted_at`。
- settings：空值默认、`theme` 的 `system` / `light` / `dark` 往返、非法主题拒绝；任务便签开关与 `stickyTop` 往返。
- 便签布局：默认顶部 96px、左右/上下夹取、展开/收起外层尺寸，右/左/上三边吸附与最近边选择；下边不参与。
- 导出：固定一组数据，比对生成的 Markdown 全文（golden 文件）。
- 词频：停用词过滤、单字丢弃、专有名词保留。
- 手动条目（`char_*` 为 NULL）不参与子串校验，正文改动后不被置 `stale`。
- 任务条目（M2）：空正文可建手动条目并去空白；删除为软删除、幂等且不动正文；`accept_task` 按 UTF-16 切片（emoji 代理对）并取首次出现位置；改正文后 AI 条目标 `stale` 且保留、手动条目不 stale；越界/空选区/缺记录被拒。

**前端**

- 候选高亮的偏移在含 emoji 的正文里不偏位。
- 心情取消选择并保存。
- 周视图在 AI 报错时仍渲染本地块。
- `src/api/entries.ts` / `settings.ts` 的 invoke 封装：命令名与 camelCase 参数，含 `list_entries` / `delete_entry` / `get_settings` / `set_settings`。
- 主题迁移：库里的 `theme`（`system` / `light` / `dark`）优先，旧 localStorage 的浅色/暗色次之，最后默认 `system`。
- 跟随系统：`system` 下切换系统明暗会实时改 `data-theme`；选浅色/暗色后系统变化不影响；重开保留选择。
- 日期工具：前后一天跨月/跨年/闰日；切日期前的保存快照不把旧正文写到新日期。
- 补写：过去日期可读可写，未来日期不可选；切回今天刷新逻辑日。
- 明暗切换：三态分段控件；`system` 跟随系统实时变化，浅色/暗色固定；只改 `data-theme`，切换前后栏宽、字号不变；重开保留上次选择。
- 最小窗口 1000×600：侧栏 + 主内容不横向溢出；侧栏折叠 64px 后布局不破；心情五档图标保持单行。
- `src/api/sticky.ts`：命令名与 `enabled` / `collapsed` 参数；任务便签设置开关与两向 `plan-updated` 刷新（Rust 布局测试 + 前端 mock）。
- `src/api/autostart.ts`：`get_autostart_enabled` / `set_autostart_enabled` 命令名与布尔参数。
- 计划继承：跨未记录日从 `lastPlanDay` 继续；实际打开但删空的一天会阻断继续回溯；过去日期补看不更新 `lastPlanDay`。
- `src/api/tasks.ts`：`create_manual_task` / `delete_task` 的命令名与 camelCase 参数（`entryId`、`taskId`）。
- 今天页布局与交互（M2）：正文卡头部不显示「已保存」；心情五档在日期行右侧且无底衬背景；任务条目在正文卡内、分割线下方，无独立任务卡；计划间隔线不贴条目盒；任务手动输入回车、删除与 stale 标签；页面无休息开关与选区建任务按钮。

**人工验证（Windows）**

- 单实例：应用已打开时再次启动，不开第二个窗口，已有窗口被唤到前台。
- 补写：切到昨天写入，切回今天再切回昨天，内容仍在；今天不出现昨天的正文。
- 字体：断网启动时 Urbanist / DM Mono 仍从本地加载，中文走本地 OPPO Sans 4.0；小字在 1000×600 下不横向溢出。
- 最小窗口布局、中文输入法候选框不遮正文。
- 快照：连续启动两次，`backups/` 只新增一份且不超过 7 份。
- 断网且未配置密钥：全应用可用，只有 AI 块降级。
- 任务便签：开关后右侧标签出现，悬停展开、靠边移开收起；左/右/上三边吸附与顶部横标签；下边缘不触发自动收起；始终置顶，Win+D 后标签仍可见；标签内勾选与主窗口双向同步；拖动后重启保持吸附边与位置；关主窗口隐藏到托盘、进程仍在，托盘退出后进程结束。
- 托盘与启动：关闭行为为 `tray` 时进程存活、主窗口不可见、托盘图标在；为 `exit` 时进程退出；托盘菜单可重新显示/退出（退出前保存）；开机自启动写入当前用户 Run 键且值为 exe + `--hidden`，关闭后删除；`--hidden` 启动时主窗口不显示。
- 关闭行为设置：默认 `tray`；`set_close_action` 拒绝非法值；两个分段按钮切换后刷新仍保持。

---

## 11. 实施顺序

按能力切分，每一阶段结束都能真实用起来。

| 阶段 | 内容 | 完成判据 |
|---|---|---|
| M0 | 骨架：Tauri 窗口、`ping`、token、明暗切换 | 窗口起得来；ping 往返一次；切换即时生效且重开保留 |
| M1 | 数据层、迁移、逻辑日、今天页读写、日期导航/补写、单实例、主题入库、list/delete | 能连续记三天，关掉重开内容都在；补写日期不串日；第二次启动只聚焦已有窗口 |
| M2 | 任务条目：手动建、子串校验、`stale` 处理（2026-12-15 完成） | 改正文后旧任务标为失效而不是消失 |
| M3 | 周视图：本地四块、归线（2026-12-15 完成，见 SPEC-003） | 不看原文能说出本周做了什么 |
| M4 | AI：任务提取、周摘要、黑名单过滤 | 断网时全部功能仍可用，只缺自动部分 |
| M5 | 主题线：创建、合并、归档、月度与年度 | 能查出一条线的完整生命周期 |
| M6 | 导出 Markdown 与 JSON、本地每日快照 | 导出的文件脱离应用可读；`backups/` 保留 7 份 |

Android 与多端同步（原 M7 / M8）推迟到 M1–M6 在真实使用中稳定之后再评估，本期不写任何对应代码。M1–M6 全部在 Windows 单端闭环。

---

## 12. 未决

| 编号 | 问题 | 影响 | 当前处理 |
|---|---|---|---|
| S-1 | 周摘要触发时机 | 影响是否产生用户没要求的调用成本 | 已定（v0.2）：显式按钮，与「正文只在主动触发时送出」一致 |
| S-2 | 词频候选的最小词频 | 阈值过低会给出无意义的词 | 先取 ≥3 次、长度 ≥2、仅名词类 |
| S-3 | 合并撤销的保留期 | 影响数据表增长 | 保留全部，不做清理 |
| S-4 | 是否允许两个进程同时打开同一份数据库 | 会影响 SQLite 的写入正确性 | 已实现（v0.7）：`tauri-plugin-single-instance`，后启动的进程唤醒前者 |

S-1、S-4 已在 v0.2 拍板（见上表）。以下三项来自 PRD 的待定问题，结论不变：

| 编号 | 结论 |
|---|---|
| Q-1 | 心情用五档 |
| Q-2 | 逻辑日边界 04:00 |
| Q-3 | 线休眠阈值 30 天，仅影响排序 |

---

## 13. 变更记录

| 版本 | 日期 | 变更 |
|---|---|---|
| 0.24 | 2026-12-25 | 局域网同步角色固定（详见 SPEC-008 v0.3）：桌面端只接收同步请求（开启接收、显示本机地址、输入手机配对码、处理冲突副本），不发现/不输对端地址/不发起同步；手机端只发起同步（手输桌面地址、显示 6 位配对码、立即同步/大传输确认）；§7 同步协议改为 A=手机发起方、B=桌面接收方。 |
| 0.23 | 2026-12-25 | M5 主题页（详见 SPEC-007）：新增迁移 `0003_merge_logs.sql`；`list_threads` 增加 `dormant` / `mentionCount` / `firstDate` / `lastDate` / `recentDates` 派生与排序；新增 `get_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread`（SPEC-001 §4.3 的 `unarchive_thread` 为 0003 后补充）；`get_week` 保留归档/休眠主题当周提及（修改 SPEC-003 旧约定）；报错文案统一用「主题」而非「线」。`check:rs` 78、`check:web` 45 通过；浏览器 `/tests/threads-page.html`、`/tests/frontend-polish.html`、`/tests/ai-flows.html` PASS。 |
| 0.22 | 2026-12-15 | M3 周复盘本地块落地（详见 SPEC-003）：新增 `domain/word_freq.rs`（jieba-rs、`n*`/`v*` + 停用词 + ≥3 次/≥2 字/前 5）、`db/threads.rs`、`db/week.rs` 与 `commands/threads.rs`、`commands/week.rs`，注册 `get_week` / `list_threads` / `create_thread` / `assign_task_thread` / `add_mention`；删任务同步软删除任务提及；`Cargo.toml` 新增 `jieba-rs = "0.12"`。前端 `src/api/week.ts`、`threads.ts`、`components/WeekView.vue`，侧栏「本周」启用。`get_week` 本地结构改为 `weekStart/weekEnd/days/restCount/threads/repeatedWords`（去掉 `unrecordedCount`，`DaySlot.state` 含 `future`）。`check:rs` 58、`check:web` 36 测试通过；WebView2 CDP 实测新建线、归线/改线/不归类、原文挂线、翻周、空态、刷新持久化、1000×600 无溢出、明暗截图。 |
| 0.21 | 2026-12-15 | 今天页布局调整：心情五档从正文卡头部移到日期行右侧（与日期同一行），移除心情选择器的底衬背景；取消独立任务卡，任务列表与添加输入并入正文卡、置于正文内容下方并用 1px 分割线隔开（无任务时添加行不画额外上边线）。`check:web` 31 测试与构建通过；WebView2 实测心情与日期同行靠右、无背景，任务在正文卡内顺序为正文→分割线→任务列表→添加行，1000×600 今天与补写日无重叠、无横向溢出；截图 `.screenshots/r6-{light,dark,1000,light-empty}.png`。 |
| 0.20 | 2026-12-15 | 取消「将选中文字建为任务」的选区入口（frontend 移除选区监听、按钮与 `acceptTask` 封装；Rust `accept_task` 保留给 M4）。取消「工作日 / 休息日」手动开关：`save_entry` 不再接收 `isRest`，`EntryWithTasks.isRest` 与 `EntryBrief.isRest` 改为按「正文 `trim` 为空且无未删除任务条目」派生，旧 `entries.is_rest` 列保留不读不写；PRD FR-03 日状态收敛为休息（自动）/ 已记录 / 仅任务。`check:rs` 44、`check:web` 31 测试通过；WebView2 实测按钮与开关已消失、正文/空正文/仅任务/删除任务后的 `isRest` 派生与 `list_entries` 一致。 |
| 0.19 | 2026-12-15 | M2 任务条目：新增 `domain/text.rs`（UTF-16 偏移换算、连续子串定位）、`db/tasks.rs` 与 `commands/tasks.rs`，注册 `accept_task` / `create_manual_task` / `delete_task`；`save_entry` 事务内重校验 AI 条目并置 `stale`（不删除），手动条目不过校验。今天页布局：取消常驻「已保存」，心情五档移入正文卡头部右上角；任务卡在正文下方、计划卡下移，两卡铺满整行；计划条目加 7px 间隔，分隔线画在盒间空隙（上下各 3px）并补 6px 纵向内边距。修心情/休息开关点击因未标脏导致不落库的问题。`check:rs` 43、`check:web` 32 测试通过；WebView2 实测布局、选区建任务、手动任务、仅任务日、AI 条目 stale 标签、删除与心情/休息入库。 |
| 0.18 | 2026-12-03 | 托盘设置拆成两个独立控件：开机自启动开关、关闭主窗口时（隐藏到托盘 / 退出应用，默认 tray）。新增 `meta.closeAction` 与 `get_close_action` / `set_close_action`；关闭守卫按设置隐藏或退出，托盘菜单退出不受影响。`check:rs` 34、`check:web` 29；实测 exit 关闭进程退出、tray 关闭进程存活。 |
| 0.17 | 2026-12-03 | 新增托盘与开机自启动（FR-12）：`tray-icon` feature、托盘菜单显示/退出、左键显示主窗口；关闭主窗口改为隐藏到托盘，`hide_main_window` + `quit_app`，托盘退出先 `flushSave` 再退出；设置页「开机自启动」写当前用户 Run 键 `--hidden`；主窗口 `visible:false` + 启动参数控制显示/隐藏。`check:rs` 33、`check:web` 27；实测关窗进程存活、托盘图标存在、Run 键写删、`--hidden` 启动。 |
| 0.16 | 2026-12-03 | 计划继承跨未记录日：新增 `meta.lastPlanDay`，记录最近一次在当天实际初始化的计划日；今天首次初始化从它复制未完成项，没打开的日子不建 `plan_days`/计划行；实际打开但为空/删空则次日不回溯；过去日期补看不更新。存量数据把 12 月 1 日 2 条未完成项补入 12 月 3 日（库备份 `tidelog.sqlite3.bak-20261203-plan-repair`）。`check:rs` 33、`check:web` 25 测试通过。 |
| 0.15 | 2026-11-30 | 任务便签只在主窗口最小化/不可见时显示，主窗口恢复即销毁标签、启动不显示（托盘入口未做）；扩展到左/右/上三条边吸附（下边不支持）：收起按最近支持边，左右竖条 28×96、顶部横条 96×28，标签只显示 TideLog；头部只保留打开按钮，关闭走设置页；卡片/标签无投影；`meta.stickyEdge` / `meta.stickyTop` / `meta.stickyLeft`；`set_sticky_collapsed` 返回吸附边，`save_sticky_top` 改为 `save_sticky_position`；URL 带 `edge`。靠支持边移开 650ms 自动收起，拖到中间保持展开，手动收起按最近边。`check:rs` 30、`check:web` 25 测试通过；WebView2 实测右/左/上吸附、顶部横条、下边不触发、重启保持左右/左上位置。 |
| 0.14 | 2026-11-30 | 新增任务便签（FR-11）：第二个 `sticky` 置顶窗口，右侧 96px 常驻，收起 32×128 / 展开 320×400，悬停展开；靠右边缘时移开 650ms 收起，拖到屏幕中间则保持展开，手动收起仍回右侧；数据复用今日计划并双向同步；设置页一个开关；`meta.stickyNote` / `meta.stickyTop`；新增 `capabilities/sticky.json`；窗口命令全为 async，避免 Tauri 主线程自锁；主窗口关闭退出应用。`check:rs` 27、`check:web` 25 测试通过；WebView2 实测悬停/收起、置顶、Win+D、双向勾选、拖动记忆、重启恢复、关主窗口退出。 |
| 0.13 | 2026-11-29 | 外观改为三态：`system` / `light` / `dark`。设置页用「跟随系统 / 浅色 / 暗色」分段控件；默认 `system`，监听 `prefers-color-scheme` 实时跟随，选浅色/暗色后固定。Rust `set_settings` 接受 `system`；旧 localStorage 仍按浅/暗迁移；`check:rs` 21、`check:web` 20 测试通过。 |
| 0.12 | 2026-11-29 | 心情五档由手绘 SVG 换成本地内嵌的 Tabler Icons（MIT）：`mood-sad-2` / `mood-sad` / `mood-empty` / `mood-smile` / `mood-happy`，保留 26px 尺寸、1.6px 线宽与文字 `aria-label` / `title`；许可证放在 `src/assets/icons/`，不新增 npm 依赖。同日把正文卡分隔线从输入区底部移到卡头下方，输入区不再画线。`check:web` 20 个测试与构建通过；浏览器实测 5 个 SVG、26×26、1.6px，颜色走 `currentColor`；正文卡卡头 border 生效、输入区 border 为 0。 |
| 0.11 | 2026-11-28 | 外壳与心情微调：移除应用内顶栏，明暗入口移入设置页；侧栏可折叠为 64px 图标栏（状态存 `localStorage`）；最小窗口 1000×600，移除窄屏字号缩小与堆叠断点；心情五档改为单色表情图标；补写徽标移到正文卡头部，「回今天」改图标按钮；正文下划线、标题点击聚焦、计划回车保持焦点。 |
| 0.10 | 2026-11-28 | 今天页结构改为「正文 + 今日计划（待办）+ 心情」，任务区与提取入口本轮移除（FR-02 延后）；新增计划命令（`get_plan` / `add_plan_item` / `set_plan_item_done` / `delete_plan_item`），详见 SPEC-002；日期选择改为自绘月历，休息开关文案「工作日 / 休息日」；小字下限 12→15px，导航 15、计划 16。 |
| 0.9 | 2026-11-28 | 字体定稿：中文与日期数字统一 `OPPO Sans 4.0`（官方可变字体，原样 TTF 打包并署名），其余西文/数字保持 Segoe UI / Urbanist（品牌名）/ DM Mono；全局默认字重 450（实测 WebView2 忽略字体渲染参数，450 让无 hinting 字体更实）。明暗主题去暖改中性（浅色纯白、暗色灰黑）。审查修复：禁用按钮对比、休息日文字色、心情/计划断点 850px、计划卡焦点环、保存失败内联原因（含 Rust `AppError` 解包）。 |
| 0.8 | 2026-11-24 | 字体与补写：UI 改用系统 `Segoe UI` / `Microsoft YaHei UI`，Urbanist / DM Mono 本地 WOFF2；桌面小字最小 12px。今天页增加日期导航与过去日期补写，未来不可选；正文取消占位文案；保存改为日期快照，切日期前等待保存，防止串日。`check:rs` 12、`check:web` 16 测试通过；WebView2 CDP 验证补写/回今天/字体加载，900×600 今天与补写状态均无横向溢出。 |
| 0.7 | 2026-11-22 | 2b：单实例（`tauri-plugin-single-instance`）；`get_settings` / `set_settings` 只落地 `theme`，旧 localStorage 迁移到 `meta.theme`；`list_entries` 返回 `EntryBrief[]`，`delete_entry` 软删除且同日可重新写入。`check:rs` 12 测试、`check:web` 13 测试通过；WebView2 CDP 实窗验证主题持久化与单实例窗口数，`list/delete` 仍无 UI。 |
| 0.6 | 2026-11-22 | 环境恢复：从 DSH 删除 Tidelog 工作区后，对根目录执行 `icacls /reset` 清掉 DSH 的 capability ACE 与 `Everyone` deny，再执行 `setintegritylevel Medium`，继承子项随之恢复；SQLite 从 `winsqlite3` 切回 `rusqlite bundled`，`check:rs` 8 测试、`check:web` 6 测试通过。 |
| 0.5 | 2026-11-22 | 实现 M1 前半：迁移 0001 + meta/entries 等表；逻辑日与周起点；`get_logical_date` / `get_entry` / `save_entry`；今天页自动保存。SQLite 改用 Windows 自带 `winsqlite3`：本机 VS18 C 工具链在 agent 进程树里无法启动 `c1.dll`，`bundled` 编不过。 |
| 0.4 | 2026-11-21 | 对齐 PRD v0.4：界面方向改为 D「Lumen」（macOS 式圆角窗口、228px 侧栏、卡片、蓝色强调）；视觉基线与测试按 D 更新（§1.1、§5.1、§5.4、§10）。 |
| 0.3 | 2026-11-21 | 对齐 PRD v0.3：界面方向定为 A「纸」，新增明暗主题（§1.1、§4.5、§5.4）；`Settings` 增加 `theme`，骨架轮用 `localStorage` 暂存、M1 迁到 `meta`；测试与实施顺序补主题项（§10、§11）。 |
| 0.2 | 2026-11-21 | 对齐 PRD v0.2：密钥改存 Windows 凭据管理器（§1.2）；任务提取改为纯手动触发（§6.1）；手动条目允许脱离正文，不变量按 `source` 区分（§3.2、§3.3）；新增 `create_manual_task`、`set_ai_key`、`get_ai_key_status`；原文挂线入口定在周复盘（§4.3）；Android 与同步移出本期（§11、§5.1）；S-1、S-4 拍板（§12）。 |
| 0.1 | 2026-11-09 | 初稿。 |
