# SPEC-007 主题页（M5 第一部分）

| 项 | 值 |
|---|---|
| 状态 | 已确认（2026-12-25 需求对齐） |
| 版本 | 0.1 |
| 日期 | 2026-12-25 |
| 关联 | `PRD.html` v0.21、`SPEC-001` v0.23、`SPEC-003` v0.5 |
| 平台 | Windows 桌面端（Tauri 2 + Vue 3） |

本文定义独立「主题」页：查看每条主题的完整生命周期，并支持改名、合并/撤销合并、归档/取消归档。本轮不做 AI 合并提议与月度/年度复盘。PRD 仍是唯一事实源。

## 1. 范围与已对齐决定

| # | 决定 |
|---|---|
| D1 | 侧栏「主题」启用，进入独立主题页；默认筛选「活跃」，可切「已归档」「全部」。面向用户的页面与报错文案统一用「主题」，Rust 命令、表名、API 字段继续沿用 `thread`。 |
| D2 | 列表每条显示：名称、类型标签（事件 / 问题）、提及次数、首次提及日、最近提及日、最近三次提及日；无提及时日期显示「—」，仍可点进详情。 |
| D3 | 休眠：活跃主题最近一次有效提及距逻辑今天**超过 30 天**（`today - last_date > 30`）显示「休眠」标签并排在非休眠主题之后。无提及的主题不算休眠。休眠只影响展示与排序，不写 `threads.status='dormant'`、不自动归档。 |
| D4 | 列表的提及次数、首次/最近提及日、最近三次提及日与详情时间线全部从 `thread_mentions`（`deleted_at IS NULL`）派生；`threads.first_seen_date` / `last_seen_date` 继续写空串占位、不读不写（沿用 SPEC-003）。 |
| D5 | 详情按时间正序（`log_date ASC, rowid ASC`）列出全部有效提及：日期、来源标签（任务 / 日记）、文本；点击日期跳回今天页该日期。 |
| D6 | 改名：`name` 去空白后 1..=40 字；拒绝与其他活跃主题同名（排除自身）；真正改名时旧名写入 `thread_aliases`（同名不写）。活跃、休眠、已归档主题均可改名。 |
| D7 | 合并：目标与来源都必须存在、未删除且为活跃主题；一次可合并一个或多个其他活跃主题。来源主题的提及（含软删除行）与任务 `thread_id` 全部迁到目标，来源主题写 `deleted_at` 软删除，来源名称写入目标别名，并写一条 `merge_logs` 记录。来源自身已有的别名留在来源行，撤销后随之恢复。 |
| D8 | 撤销合并：目标详情顶部显示最近一笔未撤销的合并「已合并 N 个主题（名称）· 撤销」。撤销把提及与任务归属按原来源迁回、恢复来源主题（清 `deleted_at`）、移除本次新增的别名、标记 `undone_at`。不单独做合并历史列表；目标再次合并时显示最新一笔，撤销后若还有更早的未撤销记录则继续显示。 |
| D9 | 归档：仅事件线（`kind='event'`）可归档，问题线只休眠不归档；提供取消归档。归档后 `status='archived'`，不能作为任务归属或原文挂载目标（沿用现有写入校验），不能再被合并；仍可查看与改名。 |
| D10 | 归档与休眠不抹掉历史：`get_week` 不再按 `status='active'` 过滤主题，只排除已删除主题与已删除提及；周内出现过的归档/休眠主题照常出现在周复盘（含历史周）。此为对 SPEC-003 旧约定的修改。 |
| D11 | 本轮不做：AI 合并提议、月度/年度复盘、删除主题、在主题页新建主题（新建仍在周复盘的任务主题下拉里）、自由编辑提及、别名界面展示。 |

## 2. 数据模型

复用 `0001_init.sql` 的 `threads` / `thread_aliases` / `thread_mentions` / `tasks` / `entries`。

- `threads.status` 只使用 `active` / `archived`；休眠为读取时派生值。
- 新增迁移 `0003_merge_logs.sql`：

```sql
CREATE TABLE IF NOT EXISTS merge_logs (
  id               TEXT PRIMARY KEY,
  target_thread_id TEXT NOT NULL REFERENCES threads(id),
  payload          TEXT NOT NULL,              -- JSON，见下
  created_at       TEXT NOT NULL,
  undone_at        TEXT
);

CREATE INDEX IF NOT EXISTS idx_merge_target
  ON merge_logs(target_thread_id) WHERE undone_at IS NULL;
```

- `payload` JSON（camelCase，Rust 内部结构）：

```json
{
  "sources": [{ "id": "source-thread-id", "name": "旧主题名" }],
  "mentions": [{ "id": "mention-id", "from": "source-thread-id" }],
  "tasks": [{ "id": "task-id", "from": "source-thread-id" }],
  "addedAliases": ["旧主题名"]
}
```

- 合并事务内：收集来源主题的全部提及 id 与任务 id → 写 `merge_logs` → 迁移 `thread_mentions.thread_id` / `tasks.thread_id` → `INSERT OR IGNORE` 来源名到目标 `thread_aliases`（仅记录本次真正新增的别名）→ 软删除来源主题（写 `deleted_at`）→ 触碰目标版本字段。
- 撤销合并事务内：更新 `merge_logs.undone_at` → 按 payload 把提及与任务归属迁回原来源 → 恢复来源主题 `deleted_at = NULL` → 删除本次新增别名 → 触碰目标版本字段。
- 被改动的提及、任务、主题行按既有约定更新 `version_id` / `base_version_id` / `updated_at` / `origin_device` / `seq`。
- 合并与撤销允许嵌套（先合并 B→A，再合并 C→A；或 B 曾合并 C 后再把 B 合并到 A）：每笔记录独立保存自己的 `from` 映射，按目标详情展示的最新一笔依次撤销即可。

## 3. 命令契约

沿用 `AppError { code, message }`；参数与返回 camelCase。

```ts
type ThreadCard = {
  id: string;
  name: string;
  kind: "event" | "issue";
  status: "active" | "archived";
  dormant: boolean;
  mentionCount: number;
  firstDate: string | null;
  lastDate: string | null;
  recentDates: string[];   // 去重、倒序、最多 3 个
};

type ThreadDetail = {
  id: string;
  name: string;
  kind: "event" | "issue";
  status: "active" | "archived";
  dormant: boolean;
  mentionCount: number;
  firstDate: string | null;
  lastDate: string | null;
  mentions: ThreadMention[];
  merge?: { mergeLogId: string; sourceNames: string[] };
};
```

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `list_threads` | `filter: 'active' \| 'all' \| 'archived'` | `ThreadCard[]` | 扩展返回字段；排序：活跃非休眠 → 活跃休眠 → 已归档，组内最近提及日倒序（无提及排后），同值保持创建顺序。`active` 筛选包含休眠主题。 |
| `get_thread` | `id` | `ThreadDetail` | 主题不存在或已删除 → `NOT_FOUND`；提及按 `log_date ASC, rowid ASC`；`merge` 取目标最近一笔 `undone_at IS NULL` 的合并记录。 |
| `rename_thread` | `id, name` | `ThreadCard` | 校验同 D6；旧名进 `thread_aliases`；同名不产生别名；返回更新后的卡片。 |
| `merge_threads` | `targetId, sourceIds[]` | `ThreadCard` | `sourceIds` 非空、去重、不含目标；所有主题须活跃未删除；否则 `VALIDATION_FAILED` / `NOT_FOUND`。 |
| `undo_merge` | `mergeLogId` | `ThreadCard` | 记录不存在 → `NOT_FOUND`；已撤销 → `VALIDATION_FAILED`；返回恢复后的目标卡片。 |
| `archive_thread` | `id` | `ThreadCard` | 仅 `kind='event'` 可归档；重复归档幂等返回卡片。 |
| `unarchive_thread` | `id` | `ThreadCard` | 仅 `kind='event'` 可取消归档；已活跃幂等返回卡片。 |

沿用 `create_thread` / `assign_task_thread` / `add_mention` 的写入校验；对其报错文案去掉「线」，统一改为「主题」。`assign_task_thread` / `add_mention` 对归档主题的拒绝保持不变。

`get_week` 变更：主题查询去掉 `th.status = 'active'` 条件，保留 `th.deleted_at IS NULL`、提及与日记删除过滤、周范围过滤（见 SPEC-003）。

## 4. 页面与交互

- 侧栏「主题」启用，渲染 `src/components/ThreadsView.vue`；沿用 Lumen 单列卡片（页面最大宽 `--page-max`，卡片圆角 16、`--shadow-card`、蓝色唯一强调色）。
- 页头：`h1`「主题」+ 当前筛选数量提示。
- 筛选：活跃 / 已归档 / 全部 三段按钮（`aria-pressed` 或分段控件），切换时回到列表并重拉 `list_threads(filter)`。
- 列表：每行是可点击的卡片按钮，内容按 D2；标签：类型（事件 / 问题）、休眠（仅活跃且休眠）、已归档；空态按筛选区分（活跃空态给「去本周页」按钮，已归档空态只说明）。
- 详情：
  - 顶部返回按钮「返回主题列表」；卡片头：名称 + 类型/状态标签 + 元信息（提及次数、首次、最近）。
  - 合并提示条（有 `merge` 时）：文案「已合并 N 个主题（名称）」+「撤销」按钮；失败原地显示可读错误。
  - 操作按钮：改名、合并（仅活跃且存在其他活跃主题）、归档 / 取消归档（仅事件线；活跃显示归档，已归档显示取消归档）。问题线不显示归档按钮。
  - 改名以内联表单展开（输入框 `maxlength=40`、保存 / 取消），失败保留输入并显示错误。
  - 合并以内联表单展开：勾选一个或多个其他活跃主题，至少选 1 个才能提交；提交中禁用；失败保留勾选并显示错误。
  - 时间线卡片：按 D5 显示；无提及显示引导文案（去本周页给任务选主题或挂片段）。
- 操作成功后刷新详情与列表；列表读取失败、详情读取失败均提供重试入口；操作失败不清空已有内容。
- 1000×600 最小窗口无横向溢出；明暗主题只用 `tokens.css` 变量；不新增依赖、不做图表/统计指标。

## 5. 测试

**Rust（`check:rs`）**
- `list_threads`：提及计数/首末日期/最近三次日期派生；筛选 `active`/`archived`/`all`；休眠边界（30 天不休眠、31 天休眠；无提及不休眠）与排序；错误 filter 校验。
- `get_thread`：时间线正序（同日按写入顺序）；缺失/已删除返回 `NOT_FOUND`；归档主题可读；合并提示仅返回最新未撤销记录。
- `rename_thread`：去空白/长度/重复活跃名校验；旧名进别名；同名重命名不加别名；改名后计数与周复盘引用不丢。
- `merge_threads` / `undo_merge`：提及与任务归属迁移；来源主题从列表消失、目标计数增加；来源名进别名；`get_thread(target).merge` 返回来源名；撤销后提及/任务/来源主题/别名/计数全部还原，重复撤销报错；连续两笔合并可按最新逐笔撤销。
- `archive_thread` / `unarchive_thread`：仅事件线可归档；问题线拒绝；归档后 `assign_task_thread` / `add_mention` 拒绝；取消归档恢复活跃；幂等。
- `get_week`：归档/休眠主题的当周提及仍出现；已删除主题、已删除提及、已删除日记仍排除。
- `0003_merge_logs.sql` 迁移可重复执行；schemaVersion 升到 3。

**前端（`check:web`）**
- `src/api/threads.test.ts` 覆盖新增命令名与入参（`get_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread`）。
- 浏览器 `/tests/threads-page.html`：侧栏进入主题页；活跃/已归档/全部筛选与空态；休眠标签与排序；详情时间线顺序、日期跳转今天页；改名成功与失败；合并（多选、至少一项、错误保留）、合并提示条与撤销；事件线归档/取消归档、问题线无归档按钮；1000×600 无横向溢出；明暗主题关键变量。
- `/tests/frontend-polish.html` 与 `/tests/ai-flows.html` 仍 PASS。

**真实窗口 / 人工验收**
- 桌面窗口使用隔离测试库验证上述主路径；安装版验收仍留后续统一做。

## 6. 实施顺序

1. 新增 `SPEC-007` 并同步 SPEC-001（§3.2/§4.3）、SPEC-003（归档/休眠不排除）、PRD、AGENTS、PROGRESS。
2. 迁移 `0003_merge_logs.sql` + `db/mod.rs` 版本 3；`db/threads.rs` 派生字段、排序、改名校验、合并/撤销、归档/取消归档；`commands/threads.rs` 注册新命令；`db/week.rs` 去掉 active 过滤；Rust 单测。
3. `src/api/threads.ts` 类型与封装；`src/components/ThreadsView.vue`；`App.vue` 侧栏启用与路由。
4. 前端 API 单测与 `/tests/threads-page.html`；`check:rs` / `check:web`；浏览器 1000×600 明暗实测。

**实现状态（2026-12-25）**：需求已对齐（归档仅事件线且可取消、历史周复盘保留归档/休眠提及、合并撤销入口在目标详情顶部、本轮只做主题页）。已完成：迁移 `0003_merge_logs.sql`、`db/threads.rs` 派生字段/排序/改名/合并撤销/归档取消归档、新命令注册、`get_week` 去掉状态过滤、`src/api/threads.ts`、`components/ThreadsView.vue`、侧栏启用；`check:rs` 78、`check:web` 45 通过；浏览器 `/tests/threads-page.html` PASS，`/tests/frontend-polish.html` 与 `/tests/ai-flows.html` 仍 PASS；1000×600 明暗截图核对无溢出。未做真实 Tauri 窗口与人工验收。回写 PRD v0.19、SPEC-001 v0.23、SPEC-003 v0.4、AGENTS 与 PROGRESS 已做。
