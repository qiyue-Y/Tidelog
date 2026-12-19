# SPEC-003 周复盘（M3 本地块）

| 项 | 值 |
|---|---|
| 状态 | 已确认（2026-12-15 需求对齐） |
| 版本 | 0.1 |
| 日期 | 2026-12-15 |
| 关联 | `PRD.html` v0.16、`SPEC-001` v0.22 |
| 平台 | Windows 桌面端（Tauri 2 + Vue 3） |

本文落实 M3 周复盘：只做本地数据块（日状态、线、词频、原文）与归线/挂线交互。AI 摘要生成（① 本周做了什么）留待 M4；① 在本轮显示空态占位，不编造内容。PRD 仍是唯一事实源。

## 1. 范围（已对齐的决定）

| # | 决定 |
|---|---|
| D1 | 侧栏「本周」启用；默认打开当前逻辑周；可翻看任意过去周，不可进入未来周；查看当前周时标注「本周尚未结束」，只统计到逻辑今天，今天之后的日期为 `future`，不算休息日 |
| D2 | 四块固定顺序：① 本周做了什么（空态占位）→ ② 本周动过的线（含任务归线）→ ③ 反复出现的词（无重复时整块不显示）→ ④ 原文（默认折叠） |
| D3 | ④ 原文展开到每天时展示：当天正文 + 任务条目 + 心情（文字档位） |
| D4 | 任务归线：两步点选（点任务选中 → 点线归属）；「不归类」清除；只对任务条目操作 |
| D5 | 原文挂线：只在 ④ 原文块内，选中正文片段 → 点「挂到线」→ 选一条线，记为该线一条提及 |
| D6 | 主题线最小能力：周复盘内可新建线（名称 + 类型：事件 / 问题）；改名、合并、归档、独立「线」页留 M5 |
| D7 | 反复出现的词用本地 `jieba-rs` 分词（0.12，已批准新增 Cargo 依赖），不调 AI；只取名词类与动词类词性（`n*` / `v*`：实测 jieba-rs 把「拖延 / 熬夜 / 开会」标成动词 v、「实验」标成 vn，只留 `n*` 会漏掉 PRD 里的例子）；只呈现计数与日期，不做解释 |
| D8 | 日状态沿用自动休息日规则：正文与任务条目都为空 = 休息日；有正文 = 已记录；无正文仅有任务 = 仅任务 |

**不做**：`generate_week` / `summarize_week` / `update_summary` / `list_summaries`（M4）、AI 线提议 `propose_links`（M4）、线的改名/合并/归档（M5）、导出（M6）、底部模块。

## 2. 数据模型（不新增迁移）

复用 `0001_init.sql` 已有的 `threads` / `thread_mentions` / `tasks.thread_id`：

- **线**：`threads.status` 新建为 `active`。`first_seen_date` / `last_seen_date` 列保留但写空串占位，不读取、不维护——按不变量 5，首末提及日与次数一律从 `thread_mentions` 派生。
- **归线落提及**：给任务设置 `tasks.thread_id` 时，同时写入一条 `thread_mentions`（`task_id` = 任务 id，`entry_id` / `log_date` 取任务所属日记录，`quote` = 任务文本，`source='manual'`）。改归到别的线或「不归类」时，软删除该任务原有的活跃提及；重复归到同一条线不产生重复提及。删除任务时一并软删除其活跃提及。
- **原文挂线落提及**：`task_id` 为 NULL，`quote` 为服务端校验后的正文片段，`source='manual'`。同一 `thread_id + entry_id + quote` 已有活跃提及时幂等返回旧行，不重复计数。
- **线程统计**：所有「提及次数 / 最近提及日 / 最近三次提及日期」都从 `thread_mentions`（`deleted_at IS NULL`）派生，不维护计数器。
- 不变量 4：`stale = 1` 的任务不进入周摘要/词频素材，但仍在周任务列表与原文块显示「原文已修改」。

## 3. 命令契约

沿用 `AppError { code, message }`；camelCase 参数与返回。

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_week` | `weekStart: string` | `WeekView` | 本地块始终可返回；`weekStart` 必须是周一且不晚于当前逻辑周的周一 |
| `list_threads` | `filter: 'active' \| 'all' \| 'archived'` | `ThreadCard[]` | 含最近三次提及日期 `recentDates`（日期去重、倒序） |
| `create_thread` | `name, kind` | `ThreadCard` | `name` 去空白后 1..=40 字符；`kind` 只能是 `event` / `issue`；同名活跃线拒绝；返回 `recentDates: []` |
| `assign_task_thread` | `taskId, threadId \| null` | `TaskView` | 归线/不归类/换线；`threadId` 必须存在且为活跃线；同步任务提及（见 §2） |
| `add_mention` | `threadId, entryId, quote` | `ThreadMention` | 原文挂线；`quote` 为选区文本，服务端在当天正文中定位校验，找不到拒绝 `VALIDATION_FAILED` |

### 3.1 `WeekView`

```ts
{
  weekStart: string;   // YYYY-MM-DD，周一
  weekEnd: string;     // YYYY-MM-DD，周日
  days: WeekDay[];     // 固定 7 项，周一到周日
  restCount: number;   // state='rest' 的天数（不含 future）
  threads: WeekThreadDelta[];
  repeatedWords: RepeatedWord[];
}

WeekDay = {
  date: string;
  state: 'rest' | 'tasks_only' | 'recorded' | 'future';
  entryId: string | null;
  mood: number | null;   // 1..5
  body: string;          // 空正文为 ''
  tasks: WeekTask[];     // 按创建顺序；含 stale 条目
}

WeekTask = { id, date, text, source: 'ai' | 'manual', stale: boolean, threadId: string | null }

WeekThreadDelta = { id, name, kind: 'event' | 'issue', mentionCount: number, lastDate: string }
RepeatedWord = { word: string, count: number, dates: string[] }
```

- `state` 判定顺序：`date > 逻辑今天` → `future`；否则 `trim(body) != ''` → `recorded`；否则有未删除任务 → `tasks_only`；否则 `rest`。
- `threads`：本周（`weekStart..=weekEnd`）有活跃提及、未删除且非归档的线，按提及次数降序、最近提及日降序、名称升序；提及统计只含 `log_date` 在本周内的活跃提及。
- `entryId` 为当天未删除 entry 的 id（没有 entry 行时为 null）；原文挂线只对 `entryId != null` 且正文非空的日期可用。

### 3.2 `ThreadCard` / `ThreadMention`

```ts
ThreadCard = { id, name, kind: 'event' | 'issue', status: 'active' | 'archived', recentDates: string[] }
ThreadMention = { id, threadId, entryId, logDate, taskId: string | null, quote, source: 'manual' | 'ai_confirmed' }
```

## 4. 反复出现的词（本地，不调 AI）

- **素材**：本周 `state != 'future'` 的每一天，取 `body` 与未 `stale` 任务文本；每天拼成一份文档，同词跨天累计。
- **分词**：`jieba-rs` `Jieba::tag(text, true)`；保留词性以 `n` 或 `v` 开头的词（`n*` 含 `nr`/`ns`/`nt`/`nz` 等专有名词；`v*` 含 `vn`，覆盖 jieba 标成动词的「拖延 / 熬夜 / 开会」与标成 `vn` 的「实验」）。
- **过滤**：词字符数 ≥ 2；去掉停用词表（时间词、代词、泛化名词，如「今天 / 下午 / 时候 / 东西 / 事情 / 自己」等，常量放在 `domain/word_freq.rs`）。
- **阈值与输出**：出现次数 ≥ 3；按次数降序、词字典序升序取前 5；`dates` 为该词出现的日期去重升序；没有词时返回空数组（前端整块不显示）。
- 语料为空或不足阈值时直接返回空。

## 5. 周界与导航

- 周起点由后端算：`week_start(date)` 固定周一；`get_logical_date` 已返回当前逻辑日的 `weekStart`。`get_week` 校验 `weekStart` 为合法周一且 ≤ 当前逻辑周的周一，否则 `VALIDATION_FAILED`。
- 前端周导航：前一周 / 后一周（当前周时禁用后一周）/ 「回到本周」；周标签如「12 月 8 日 – 12 月 14 日」，meta 显示年份。
- 当前周显示「本周尚未结束」徽标；过去周不显示。

## 6. 页面结构与交互

```
┌ 日期行：‹ 12 月 8 日 – 12 月 14 日 2026 › [回本周]   [本周尚未结束] ┐
│ ① 本周做了什么（卡）：空态占位「本周摘要将在接入 AI 后提供」           │
│ ② 本周动过的线（卡）：                                                │
│     - 线列表：名称 · 类型 · 本周 N 次 · 最近 MM/DD；空态               │
│     - 分割线                                                          │
│     - 归线：提示「先点一条任务，再点一条线」；左右两栏                  │
│         左：本周任务（日期、文本、已归属显示 → 线名、stale 标「原文已修改」）│
│         右：活跃线列表 + 「不归类」 + 新建线（名称输入 + 事件/问题 + 添加）│
│ ③ 反复出现的词（卡，仅当有词时渲染）：词 · N 次（MM/DD、MM/DD…）        │
│ ④ 原文（卡，默认折叠）：头部「原文」+ 展开/收起按钮；展开后按天列出       │
│     - 每一天：日期 + 日状态徽标（休息日 / 仅任务）；心情（有则显示文字档位）；│
│       正文（保留换行）；任务条目（带「原文已修改」标记）                  │
│     - 正文可选中：出现「已选：…」操作条 → 点「挂到线」→ 选一条线 → 落库    │
└───────────────────────────────────────────────────────────────────────┘
```

交互细则：

- **任务选中**：点任务行切换选中态（强调色描边/淡底）；再点同一条取消；选周或刷新后清空选中。
- **归线**：选中任务后点某条线 → 调 `assign_task_thread(taskId, threadId)`；成功清空选中并重拉 `get_week`；点「不归类」→ 调 `assign_task_thread(taskId, null)`；失败在卡内显示错误。未选任务时点线或「不归类」无效，提示先选任务。
- **新建线**：输入名称 + 选类型（事件 / 问题，默认事件）→ 回车或点「添加」→ `create_thread` 成功后清空输入并重拉线列表；空名/重名显示后端错误。新建的线立刻出现在归线可选列表里。
- **原文块**：默认折叠（`expanded = false`）；点击「展开」后显示本周已有日期的原文（`future` 天不显示）；切换周时自动收起并清空选区状态。
- **原文挂线**：`selectionchange` 时若选区落在某天正文节点内，记录 `{ entryId, quote }` 并在该块顶部显示操作条「已选：摘要文本」+「挂到线」+「取消」；点「挂到线」展开活跃线按钮列表，点其中一条调用 `add_mention`，成功重拉 `get_week` 并清空选区；若本周还没有线，提示「先在上方新建一条线」。选区只在正文节点内有效；无选区/跨天选择忽略。
- **空态**：
  - ①：固定占位文案「本周摘要将在接入 AI 后提供。」
  - ② 线列表：本周还没有动过的线；任务列：本周还没有任务条目；无线时归线右栏提示「还没有线，先在下面新建一条」。
  - ④：某天休息日显示「休息日」，仅任务日显示任务列表、无正文。
- **错误与加载**：载入失败在页内提示可重试；操作失败显示在对应卡片内，不清空已有界面。
- **导航**：App.vue 侧栏「本周」启用；进入周视角前先 `flushSave()` 当前今天页记录，保存失败留在今天页；周页自身不触发 AI。

## 7. 视觉

- 沿用方向 D「Lumen」与现有 token/字号基线（小字 15px、正文 17px、卡片圆角 16、投影 `--shadow-card`、蓝色唯一强调色）。
- 周页与今天页同宽（`--page-max` 980px，内容区 padding 32/40/60），卡片间距 16px，卡片内边距 22/26。
- 线列表与任务列表分隔线用 `--line-soft`；选中任务用 `--accent` 描边 + `--accent-softer` 底；「本周尚未结束」用 `--accent-soft` 徽标。
- 不新增装饰图形、不做统计图表/完成率。

## 8. 测试

**Rust（`check:rs`）**
- 词频：≥3 次才入选、长度 <2 与停用词丢弃、名词/动词类与 `vn` 保留（拖延 / 熬夜 / 开会 / 实验）、dates 去重升序、最多 5 个、无数据返回空。
- 线：创建去空白/长度/类型/重名校验；`list_threads` 各 filter 与 `recentDates`；`get_week` 拒绝非周一与未来周。
- 归线：写 `tasks.thread_id` 并落提及；换线/不归类/删任务同步软删除旧提及；重复归同一线不重复计数；对不存在/已归档线报错。
- 挂线：`quote` 不在当天正文内拒绝；合法片段落库并可重复幂等；`get_week` 的线统计随之变化。
- `get_week` 日状态：有正文 `recorded`、仅任务 `tasks_only`、空 `rest`、当前周未来天 `future`；`restCount` 不含 future；stale 任务标记且不进词频素材。

**前端（`check:web`）**
- `src/api/week.ts` / `threads.ts`：命令名与 camelCase 参数 mock 测试。
- 类型检查与构建通过。

**CDP 真实窗口（测试库）**
1. 侧栏进入本周；① 占位；② 空态；④ 展开/收起；当前周显示「本周尚未结束」，后一周禁用；翻到上一周可回本周。
2. 新建线（事件 / 问题）→ 给本周任务归线 → 任务行显示线名，② 线统计出现并更新；改归另一条线、不归类后统计回落；刷新/重开保持。
3. 原文展开 → 选中片段 → 挂到线 → 线统计 +1；重复同一片段不重复计数。
4. 空周切换 week 数据、1000×600 无横向溢出、明暗主题截图。

## 9. 实施顺序

1. `Cargo.toml` 加 `jieba-rs = "0.12"`；`domain/word_freq.rs` + 测试。
2. `db/threads.rs`、`db/week.rs`、`db/tasks.rs` 删任务同步提及；`commands/threads.rs`、`commands/week.rs`；`lib.rs` 注册；Rust 测试全绿。
3. `src/api/week.ts`、`src/api/threads.ts` + mock 测试；`src/components/WeekView.vue`；`App.vue` 侧栏启用与视图切换。
4. 文档同步（PRD v0.16、SPEC-001 v0.22、AGENTS 决定 26、PROGRESS）。
5. `check:web` + CDP 验收 + 截图 → 汇报；等用户确认后 commit。
