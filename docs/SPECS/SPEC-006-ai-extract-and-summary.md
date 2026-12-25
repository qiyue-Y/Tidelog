# SPEC-006 M4 AI 功能：任务提取与周摘要

| 项 | 值 |
|---|---|
| 状态 | 已确认（2026-12-21 实现完成） |
| 版本 | 0.4 |
| 日期 | 2026-12-25 |
| 关联 | `PRD.html` v0.21（FR-02 / FR-04）、`SPEC-001` v0.23 §4.2 / §4.4 / §6、`SPEC-003` v0.5、`SPEC-005` v0.2 |
| 平台 | Windows 桌面端（Tauri 2 + Rust + Vue 3） |

本文定义 M4 两个用户可见 AI 功能：**今天页任务提取**与**周页周摘要**，以及它们的降级与可溯源约束。密钥、配置、客户端、黑名单由 `SPEC-005` 提供；本文不重复定义。PRD 仍是唯一事实源。

## 1. 决定

| # | 决定 |
|---|---|
| D1 | 提取**只在点「提取任务」按钮时**调 AI；保存正文不触发任何 AI 调用。 |
| D2 | 候选必须是正文**连续子串**；定位不到整条丢弃；同文多次出现取第一处；偏移为 UTF-16 码元（与 JS `.slice` 一致）。 |
| D3 | 候选期间正文进入**只读预览 + 高亮**态；每个候选配「收下 / 忽略」；未点击不产生条目；「取消提取」恢复可编辑。 |
| D4 | 收下复用已有 `accept_task`（服务端切片、取首次出现）；手动输入始终可用；AI 不可用按钮置灰 + 提示「暂时无法自动提取，可手动填写」。 |
| D5 | 周摘要用**显式按钮**生成，不自动生成。 |
| D6 | `edited=1` 的摘要重新生成**不覆盖**，只并列新建一版；未编辑版重生成更新同版。 |
| D7 | 手动填写不依赖 AI：`save_manual_summary` 创建 `edited=1`、`generated_at=null` 的版本。 |
| D8 | 周中生成只统计到逻辑今天；沿用「本周尚未结束」徽标（2026-12-25 起摘要区不再另注「统计截至逻辑今天」小字）。 |
| D9 | 生成过程不阻塞：可回今天页继续写；返回周页重读显示结果。 |
| D10 | `did` 最多 5 条、每条一句话；每条须能在素材里找到依据（basis），找不到丢弃；黑名单命中整条丢弃（SPEC-005 §4.3）。 |
| D11 | `basis` 不展示，只本地保留，用于回答「这句是编的还是有出处」。 |
| D12 | 空周不显示摘要区（沿用 SPEC-003 §6.1 空周只显空状态 + 「去写今天」）。 |

## 2. 数据模型（不新增迁移）

复用 `0001_init.sql` 的 `summaries` 表与 `UNIQUE(kind, period_start, version)`。

- `body` 存 JSON，形状固定（SPEC-001 §6.3）：

```json
{
  "did": ["推进了毕设第三章，文献综述改完。"],
  "threadNotes": [{ "id": "th_...", "note": "本周推进 3 次" }],
  "basis": [{ "claim": 0, "entryDates": ["2026-12-14"], "taskIds": ["tk_..."] }]
}
```

- **版本语义**：取该 `(kind='week', period_start)` 的最大 `version` 为当前版。
  - `generate_week`：当前版 `edited=1` → 插入 `version+1` 新行；否则更新当前版 `body` / `generated_at`（`edited` 保持 0）。
  - `save_manual_summary`：插入 `version = max+1`（无则 1），`edited=1`、`generated_at=null`。
  - `update_summary`：置 `edited=1`，`body.did` 为用户编辑后的行列表，`threadNotes` 保留原值，`basis` 置 `[]`（编辑后的句子不再保证 AI 出处）。
- 软删除、`seq` / `version_id` / `base_version_id` 等沿用既有同步字段约定，本期不写同步逻辑。

## 3. 命令契约

沿用 `AppError { code, message }`；camelCase。错误码：`AI_UNAVAILABLE`（未配置/网络/解析）、`VALIDATION_FAILED`（入参或子串校验）。

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `extract_tasks` | `date: string` | `Candidate[]` | 调 AI；结果已过子串校验与黑名单；正文 trim 空 → `VALIDATION_FAILED`；未配置 → `AI_UNAVAILABLE` |
| `accept_task` | `entryId, start, end` | `Task` | 已有（M2），服务端切片取首次出现，不接受前端传 text |
| `generate_week` | `weekStart: string` | `SummaryView` | 显式生成；版本语义见 §2；素材见 §6 |
| `update_summary` | `summaryId, body: string` | `SummaryView` | 手动编辑已有版；`body` 为换行分隔的 `did` 文本；置 `edited=1` |
| `save_manual_summary` | `weekStart, body: string` | `SummaryView` | 无 AI 手动填写；新建 `edited=1` 版 |
| `get_summary` | `summaryId: string` | `SummaryView` | 读任一版本正文（版本切换用；实现时补充） |
| `list_summaries` | `kind, limit` | `SummaryBrief[]` | 历史摘要列表，按 `period_start` 降序、`version` 降序 |
| `get_week` | `weekStart` | `WeekView`（扩展） | 增加 `ai` 块，见 §3.2；本地块不变 |

```ts
Candidate = { start: number; end: number; text: string }   // UTF-16 半开区间

SummaryBody = {
  did: string[];
  threadNotes: { id: string; note: string }[];
  basis: { claim: number; entryDates: string[]; taskIds: string[] }[];
}
SummaryView = {
  id: string; kind: 'week'; periodStart: string; periodEnd: string;
  version: number; edited: boolean; generatedAt: string | null;
  body: SummaryBody;
}
SummaryBrief = { id, periodStart, periodEnd, version, edited, generatedAt }
```

### 3.1 `extract_tasks` 本地校验

- 模型只回 `{"candidates":[{"text":"..."}]}`；**下标一概本地重算**（模型侧索引不可靠）。
- 逐个在当天正文定位：找不到 → 整条丢弃；多次出现 → 第一处；返回 UTF-16 `start/end`。
- 黑名单命中的候选整条丢弃（SPEC-005）。
- 全部丢弃时返回 `[]`，前端显示「未能提取」，不提示技术细节。

### 3.2 `get_week` 扩展

在 SPEC-003 `WeekView` 基础上增加：

```ts
ai: {
  summary: SummaryView | null;   // 该周当前最大 version；无则 null
  error?: string;                // 仅读取摘要失败时；不影响本地块
}
```

本地块（days/threads/repeatedWords）始终可返回；AI 不可用不影响它们。

## 4. 今天页：任务提取 UI

- 入口：任务区添加行右侧新增「提取任务」按钮。可用条件 = 当天正文 trim 非空 && AI 已配置（SPEC-005 §3）；否则置灰。
- 点击 → `extract_tasks(date)`：
  - 成功且有候选 → 进入**候选态**：正文切为只读预览，候选片段用 `<mark>` 高亮（强调色软背景）；正文下方列候选清单，每项显示片段文本 + 「收下」「忽略」；顶部「取消提取」。
  - 成功但 `[]` → 按钮旁提示「未能提取」。
  - `AI_UNAVAILABLE` → 按钮置灰 + 提示「暂时无法自动提取，可手动填写」。
- 「收下」→ `accept_task(entryId, start, end)` → 刷新任务列表、移除该候选与对应高亮；失败保留该候选可重试。
- 「忽略」→ 移除该候选与高亮，不写库。
- 候选全部处理完或点「取消提取」→ 恢复可编辑正文，清空候选态。
- 候选态期间：手动添加输入仍可用；切日 / 切页先 `flushSave()`，候选态丢弃（不写库）；保存正文不触发提取。
- `stale` 重校验、手动条目、删除条目沿用 M2 行为，不变。
- 高亮不改变正文 `innerText`（`<mark>` 不影响文本），保存读取不受影响。

## 5. 周页：周摘要 UI

**2026-12-25 用户决定：周复盘页去掉「本周做了什么」整块，界面暂不展示周摘要；`generate_week` / `update_summary` / `save_manual_summary` / `get_summary` / `list_summaries` 命令与 `get_week.ai` 字段保留。以下 UI 约定暂停生效。**

- 位置：周导航下、心情概览之后，作为「本周做了什么」卡片。**仅非空周显示**（D12）。
- 无摘要态：说明「AI 只压缩本周记录，不评价、不建议。」+ 主按钮「生成摘要」+ 次入口「手动填写」。
- 有摘要态：
  - `did` 列表（≤5 条）；`threadNotes` 以「线名 · note」行显示；`basis` 不展示。
  - 单版本不显示版本号或选择器；单版本且 `edited` 时显示「已编辑」徽标（多版本的 `edited` 只在选项文字里标注，不再重复显示徽标）。摘要卡内标题、正文列表、主题备注、版本行与按钮行统一 12px 纵向间距（空态与编辑态同）；操作按钮统一 100×36 并靠右对齐。
  - 多版本时提供版本选择器（`list_summaries('week')` 过滤本周，自绘主题化下拉菜单），选项显示「第 {n} 版」，`edited` 加「 · 已编辑」，并列切换、不覆盖。
- 「编辑」→ textarea 预填当前版 `did` 换行文本；「保存」走 `update_summary`（改当前版）；「取消」恢复只读。
- 「手动填写」→ textarea 预填当前版或空；「保存」走 `save_manual_summary`，总是新建 `edited=1` 版本。
- 「生成摘要」/「重新生成」→ `generate_week`；按钮 loading「生成中…」；期间可回今天页；返回周页重读 `get_week` 显示结果；失败就地显示原因 + 重试，保留旧摘要。
- AI 不可用：隐藏或置灰「生成摘要」/「重新生成」，提示「可手动填写」；「手动填写」始终可用。
- 周中：沿用「本周尚未结束」徽标；摘要区不显示「统计截至逻辑今天」小字。
- 只休息日的周：`generate_week` 返回一条如实描述（如「本周没有记录。」），不编造（D10 / §6）。
- 视觉沿用方向 D 与 token：卡片圆角 16、`--shadow-card`、蓝色唯一强调色、小字 15px（摘要徽标与提示也用 15px）；`<mark>` 用 `--accent-soft`；不新增依赖、不做词云/图表。

## 6. 摘要素材与可溯源校验

- 输入（`summarize_week` 提示任务）：本周 `state != 'future'` 各日 `body` + 未 `stale` 任务文本、周主题 delta（SPEC-003）、本地词频。
- 输出 `{"did":[...],"threadNotes":[{"id","note"}]}`；`did` ≤5、每条一句话。
- 本地逐条找依据：`did[i]` 须能指回至少一个 `entryDates` 或 `taskIds`；找不到 → 丢弃该条。`basis` 记录对应关系。实现为词元重叠判定：`did[i]` 与该日正文 / 未 `stale` 任务共享 ≥2 个内容词元（`jieba` 分词、≥2 字、去停用词）。
- 黑名单过滤（SPEC-005 §4.3）后再落库。
- 素材全空（只休息日）→ `did = ["本周没有记录。"]`，`basis = []`，不编造。

## 7. 测试

**Rust（`check:rs`）**
- `extract_tasks`：子串定位、首现、UTF-16 emoji 代理对、定位不到丢弃、空正文拒、未配置 `AI_UNAVAILABLE`、黑名单候选丢弃。
- `generate_week`：未编辑重生成更新同版；`edited` 重生成新建 `version+1` 不覆盖；只休息日如实一条；basis 缺失条丢弃。
- `save_manual_summary` / `update_summary`：`edited=1`、`generated_at` 语义、`basis` 置空。
- `list_summaries`：排序与 limit。
- `get_week.ai`：无摘要 null、读取失败只置 error 不清本地块。

**前端（`check:web`）**
- API mock 契约：`extract_tasks` / `generate_week` / `update_summary` / `save_manual_summary` / `list_summaries` 命令名与 camelCase。
- 浏览器 `/tests/frontend-polish.html` 与新增 `/tests/ai-flows.html`：配置密钥、提取候选收下/忽略/取消/恢复编辑、周摘要生成/编辑/重生成并列/手动/切版本/降级、空周隐藏。
- 类型检查与构建通过。

**CDP 真实窗口（测试库）**
1. 未配置密钥：提取按钮置灰 + 手动可用；周页只显「可手动填写」，本地块照常。
2. 配置后（需用户真实密钥，人工可选）：提取候选高亮、收下入库、忽略不入库、取消恢复编辑；改正文后旧 AI 条目标 stale。
3. 周摘要生成 → 编辑 → 重生成并列两版 → 手动填写；刷新后版本与 edited 保持；1000×600 无横向溢出、明暗可读。

**门禁**：`npm run check:rs`、`npm run check:web` 全绿。

## 8. 实施顺序

1. 依赖 SPEC-005 完成（密钥/配置/客户端/黑名单）。
2. `extract_tasks` 后端 + 今天页候选态 UI。
3. `generate_week` / `update_summary` / `save_manual_summary` / `get_summary` / `list_summaries` + `get_week.ai` + 周页摘要区。
4. 降级与测试；回写 SPEC-001 §4.2 / §4.4（增 `save_manual_summary` / `get_summary`、extract 状态）、SPEC-003（`WeekView.ai`）、PRD 与 PROGRESS。

**实现状态（2026-12-21）**：后端与前端已完成，`check:rs` 72、`check:web` 39 通过，浏览器回归 PASS。实现偏差：新增 `get_summary` 命令；`basis` 用词元重叠判定；`update_summary` 编辑后 `basis` 置空。真实 AI 调用、桌面真窗口待人工联调。回写 SPEC-001/PRD 尚未做。2026-12-25：单版本不显示版本号与版本选择器，多版本选择器选项改为「第 n 版」；浏览器 `/tests/ai-flows.html` 与 `/tests/frontend-polish.html` PASS。

## 9. 非目标

- `propose_links` / AI 线提议、线合并提议（留后续轮次）。
- 月 / 年摘要（M5）、导出与快照（M6）。
- 自动 / 后台 AI 调用、AI 评价 / 建议 / 评分 / 情绪分析。
- 词云、完成率、统计图表；候选态不做富文本编辑。