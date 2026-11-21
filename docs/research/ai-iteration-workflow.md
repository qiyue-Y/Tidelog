# AI Agent 迭代节奏调研：从 PRD 到可交付（Tauri v2 + Rust + Vue 3）

**调研日期**：2026-11-21　**目标项目**：Tidelog（`PRD.html` v0.1 + `docs/SPECS/SPEC-001-tidelog-core.md` v0.1，尚未建 git）
**方法**：读 5 个仓库的 README / 模板原文（spec-kit、BMAD-METHOD、agent-os、OpenSpec、cc-spec-driven），Tauri v2 官方测试文档，Anthropic Claude Code 工程实践，Thoughtworks 技术雷达评价。

---

## 0. 结论先行

1. **规格不是文档，是「每轮的输入」**。所有成熟做法都要求每轮从一个新会话、一份短规格开始，而不是在长对话里继续加需求。
2. **任务粒度是唯一真正的杠杆**。BMAD 的尺寸定义最硬：一个 story = 一次 agent 会话 = 约 500 行改动 + 900~1600 token 的计划（[Why BMad Works](https://docs.bmad-method.org/start/why-bmad-works-this-way/)）。超过就拆，**拆得再小也不合并**。
3. **验收权必须留在人手上**。BMAD 的 build 只写到 `built`，永远不写 `done`；Spec Kit 要求 `specify/plan/tasks/implement` 每步之间人工 review 后再走下一步（[spec-kit README](https://github.com/github/spec-kit)）。
4. **门禁要分成「确定性」和「靠自觉」两类**：模型读的指令（AGENTS.md / 提示词）只是高概率执行，钩子/脚本才是每次必执行（[Anthropic](https://www.anthropic.com/engineering/claude-code-best-practices)）。编译、lint、单测放前者不可靠，必须做成命令。
5. **Tidelog 当前最大的风险不是流程选择，是没有版本控制**。目录不是 git 仓库，本轮任何 Agent 改动都无法 review、无法 rewind、无法回滚——先 `git init` 再谈流程。

---

## 1. 五种范式对比

| 范式 | 核心产物 | 真实优点 | 真实缺点 |
|---|---|---|---|
| **GitHub Spec Kit** | constitution（模板 `templates/constitution-template.md`，含 Core Principles / Governance / 版本号与修订日期）；`specs/00X-feature/` 下 `spec.md`、`plan.md`、`research.md`、`data-model.md`、`contracts/`、`quickstart.md`、`tasks.md` | 模板最完整：spec 强制「用户故事按 P1/P2/P3 排序且必须可独立测试」，需求带 `FR-001` 编号与 `[NEEDS CLARIFICATION]` 占位；plan 有 Constitution Check 门；tasks 带 `[P]`（可并行）与 `[US1]` 归属 + 分阶段 checkpoint | 重。OpenSpec 官方对比直指其「rigid phase gates、大量 Markdown、Python 环境」；思想雷达也指出「生成的长规格难以 review」。**且 `tasks-template.md` 明写 Tests are OPTIONAL**——不主动要求就没有测试任务，这是它最容易被用坏的地方 |
| **BMAD-METHOD** | 「ticket 就是 spec」：initiative / epic / story 三层，story 通常只是 `tickets.toml` 里一行；需要时才生成 story 文件。要求带稳定 id（`R1 (FR-1)`）、`Done when`、`Boundaries`、`References` | 唯一把「尺寸」写成量化规则的方法；有 `hitl`（人来做一部分）与 `after`（依赖箭头）标记；build 停 `built`、review 分 quick/thorough；研究阶段只报「代码事实 + commit 引用」，不许夹带建议 | 概念多、角色多（Sofia/John/Mary…），v7 还在 alpha，skills 安装路径与文档频繁变动；对小项目是仪式过重 |
| **Agent OS** | `agent-os/product/{mission,roadmap,tech-stack}.md`；`agent-os/standards/index.yml` + 分领域标准；`agent-os/specs/YYYY-MM-DD-HHMM-slug/{plan,shape,standards,references}.md` + `visuals/` | 唯一以「**发现并注入既有代码规范**」为中心的设计：先从代码库抽出 standards，再按任务相关度注入，而不是把所有约定塞进一个巨型文件；`shape-spec` 强制在 plan mode 跑，先问清范围/参考实现/产品对齐再写计划 | 规范靠“生成”而非“维护”，标准文件容易失真；轻量到几乎没有质量门禁定义；全部能力围绕 Claude Code/Cursor 的命令，跨工具一致性弱 |
| **OpenSpec / cc-spec-driven（轻量模板类）** | `openspec/changes/<id>/{proposal.md, specs/, design.md, tasks.md}`，做完 `archive/` 归档；cc-spec-driven 是 Claude Code 插件（30 star，成熟度未核实） | 目录即流程，无阶段门，随时改任一产物；README 明确「实施前清空上下文」；思想雷达 4 月 Assess → 本轮 **Trial**，理由是「spec delta 而非一次写全规格」，更适合既有系统 | 无门禁、无尺寸规则、无验收定义，全靠人自律；「轻」的另一面是**没有任何东西阻止 Agent 一次写太多**；规格 Markdown 会被 Agent 大量生产 |
| **朴素做法：一票任务 + 测试门禁** | 一个 issue/一票任务 + 一份能返回 pass/fail 的检查命令 | 成本最低，和 Anthropic 的建议完全一致：「给它一个能跑出 pass/fail 的检查，它就能自己闭环」 | 没有规格沉淀：需求只活在 issue 里，重构/迁移时无处可查；跨轮次容易漂移 |

> 注：任务里提到的「cc-spec-kit」我没有核实到同名仓库；能核实的是 `mkhrdev/cc-spec-driven`（Claude Code 插件）。引用时按后者标注。

**给 Tidelog 的取舍**：借 Spec Kit 的**文件形状**（constitution / spec / plan / tasks 四件套），借 BMAD 的**尺寸与验收规则**（一轮 ≤500 行、build 只到 `built`、人签 `done`），借 Agent OS 的**薄 AGENTS.md + 按需注入规范**。不要引入三套 CLI。

---

## 2. 一轮迭代的推荐步骤序列

每轮 = 一个 story = 一个分支 = 一个 commit（或一个 PR）。周期建议：熟练后 0.5~1 天/轮，**每天 1~2 轮**；每 3 轮插入一个「收敛轮」（只修门禁、补文档、不加功能）。

| # | 步骤 | 谁做 | 产出文件 | 通过标准 |
|---|---|---|---|---|
| 1 | **写规格** | 人主导，Agent 起草 | `specs/NNN-slug/spec.md`：用户故事按 P1/P2/P3、每条带 Given/When/Then 验收场景、`FR-xxx` 编号、边界情况 | 每条验收场景都能被某个命令或一次点击判定；无 `[NEEDS CLARIFICATION]` 残留 |
| 2 | **写计划** | Agent | `plan.md`（技术上下文 + 目录结构 + 契约变更清单）、必要时 `data-model.md`/`contracts/` | 列出本轮**会碰哪些文件**；新增依赖为 0 或逐条列明理由；对照 constitution 无违规 |
| 3 | **拆任务** | Agent，人复核 | `tasks.md`：10~20 条，每条含**精确文件路径**、`[P]` 并行标记、`[US1]` 归属 | 单条任务 ≤1 个文件 / ≤150 行；每条都能独立编译通过；第一条永远是「写/改测试」 |
| 4 | **实现** | Agent（新会话） | 代码 + 测试 | 只改 `plan.md` 列出的文件；越界即停并报告 |
| 5 | **自测门禁** | Agent | 命令输出粘回汇报 | 第 4 节全部命令 exit 0，且测试数量有净增 |
| 6 | **人工验收** | 人 | 验收记录（勾选 spec 里的场景） | 亲手跑一遍 `pnpm tauri dev` + 逐条点验收场景；打包冒烟一次 |
| 7 | **提交** | 人 | 一个 commit（Conventional Commits） | diff ≤500 行且人能 15 分钟内读完；提交信息写「为什么」 |
| 8 | **复盘/更新文档** | 人 + Agent | 更新 `spec.md` 状态、`AGENTS.md`（踩过的坑）、必要时 ADR | 三处一致：代码、spec、AGENTS.md 没有互相矛盾的说法 |

**任务多小算合适**（可直接套用的判据）：
- 一条任务产出的 diff 能在一次 review 里读完（≈≤150 行）；
- 一条任务失败时，回滚它不会牵连其他任务；
- 一条任务有一个「跑一下就绿」的命令；
- 一个 story 的计划文本 900~1600 token（BMAD 的实测区间），超过说明目标不唯一，拆。

---

## 3. 上下文工程

- **重开会话的三个触发点**：① 话题换了（规格→实现、修 A→修 B）；② 同一件事已经纠正两次还不对（第三次纠正只是把两次失败重新喂给模型）；③ 一轮结束要提交前。Anthropic 的原话是 `/clear` 在无关任务之间「不花钱」，而长会话每轮都把历史重读一遍。
- **用仓库文档代替对话**：`AGENTS.md` 只写「模型从代码里读不出来的东西」——准确的验证命令、会误导人的旧模式、团队决策、已经纠正过两次的事。Anthropic 建议控制在 200 行内；规范类内容按目录放（Agent OS 的 `standards/index.yml`、Claude Code 的 `.claude/rules/` 带 `paths:` 过滤）。Thoughtworks 观察到反面案例：**持续往指令里加项目上下文 → instruction bloat → context rot**，解法是把可复用流程抽成 skill，只在需要时加载。
- **进度与决策记录**：一份 `docs/PROGRESS.md`（本轮做了什么/下一轮做什么/已知缺口）+ ADR 目录。它们的作用是让「下一轮的新会话」不必读上一轮对话。
- **子 Agent / 并行**：适合三类活——并行独立任务、把长输出（全量测试日志、宽范围搜索）挡在主上下文之外、以及**没看过实现过程的评审者**。代价是 token 双份计费，且新 Agent 要重新收集上下文，可能比自己做更慢。反模式：① 用子 Agent 做需要主上下文判断的事；② 让评审 Agent 大而全（会「总能找出问题」，最后堆出一堆防御性代码和不可能发生的测试用例）——评审提示词里要写 `skip style`，只对 spec 找差距；③ 并行改同一批文件。
- **token 预算**：单轮上下文里只放「本轮 spec + plan + 相关文件的当前内容 + 门禁命令输出」，不要放全量 PRD。PRD 是给人看的，spec 才是给 Agent 的。

---

## 4. 质量门禁

**分三层，顺序不可颠倒（便宜的先跑）：**

1. **Rust**：`cargo fmt --check` → `cargo clippy --all-targets -- -D warnings` → `cargo test` → `cargo check`（release 配置单跑一次）。`-D warnings` 是关键：不加这个参数，clippy 的告警会被 Agent 当成通过。
2. **前端**：`vue-tsc --noEmit`（类型）→ `vitest run`（组件/纯函数，配合 Tauri 的 `mockIPC`/`mockWindows`）→ `vite build`（产物能出）。
3. **Tauri 端到端**：官方给了两条路——`mock runtime`（不加载真实 webview，跑 Rust 侧命令与 IPC 的单元/集成测试）和 WebDriver（`@wdio/tauri-service`，默认在应用内嵌 WebDriver server，Windows/Linux/macOS 都能跑；另有 **browser mode**：把前端跑在 Chrome + Vite 上并拦截 `invoke()`，用来快速验证渲染层）。**边界**：mock IPC 证明「前端调对了命令、处理对了返回值」；真实 IPC 冒烟证明「命令真的注册了、capabilities 真的允许、序列化没炸」。两者都要，不能互相替代。

| 验证项 | Agent 能自证 | 必须人做 |
|---|---|---|
| 编译 / clippy / fmt / 单测 / 类型 / 构建 | ✅ 必须要求它贴命令 + 原始输出 | — |
| 前端 e2e（browser mode / mockIPC） | ✅ | — |
| 真实 IPC 冒烟（`tauri dev` 点关键路径） | ⚠️ 能跑，但「看起来通」不等于通 | ✅ 人点一遍 |
| 打包产物启动、安装包、托盘/通知/文件关联 | ❌ | ✅ |
| 视觉与交互（布局、中文断行、空态） | ❌ 静态检查 ≠ 渲染正确 | ✅ 截图/录屏 |
| 数据迁移（`migrations/*.sql`） | ⚠️ 能跑，但不可逆 | ✅ 人审 SQL + 备份 |
| 新增依赖、capabilities 放开、密钥读取 | ❌ | ✅ 逐条批准 |

**把「必须」变成「不可能」**：能写成脚本/钩子的规则不要写成提示词。例如 `PreToolUse` 钩子挡 `migrations/` 的编辑、`Stop` 钩子要求 `vue-tsc` 通过才能结束回合。

---

## 5. 常见失败模式与规避

| 失败模式 | 症状 | 规避 |
|---|---|---|
| **越界改动** | diff 里出现计划外的文件、「顺手重构」 | `plan.md` 写明文件清单；提交前 `git diff --stat` 比对；越界即 revert |
| **测试造假/静默跳过** | 测试数没变、出现 `#[ignore]`、`it.skip`、断言被注释、mock 掉被测对象 | 门禁要求「测试数量净增」；`grep -r "skip\|ignore\|TODO"` 扫 diff；只信原始输出不信「测试通过」四个字 |
| **文档与代码漂移** | spec 说 A，代码是 B | 每轮收尾必须动 spec 状态字段；BMAD 的做法是「done/dropped 的 ticket 原样保留，不改写成新模板」 |
| **一次提交过大** | diff 上千行，review 退化成「看着没问题」 | ≤500 行硬顶；超了就在 tasks 层拆，而不是在 review 层硬看 |
| **幻觉 API** | 调用不存在的 Tauri 插件方法、错误的 crate 特性名 | 门禁里 `cargo check` 必过；涉及新 API 时要求 Agent 先引用文档链接/版本号再动手 |
| **依赖乱加** | 为一个小功能引入大 crate | `Cargo.toml` / `package.json` 的改动列入人工卡点，一行依赖一句理由 |

---

## 6. 单轮迭代 SOP（8 条）

```
[ ] 1. 本轮只认一个 story，spec 段落已写死验收场景（Given/When/Then），无待澄清项
[ ] 2. 新开会话；读 AGENTS.md + 本轮 spec + plan，不读全量 PRD、不读上轮对话
[ ] 3. plan 里列出本轮要碰的文件清单；新增依赖=0（否则先停下来问人）
[ ] 4. tasks 第一条是测试；每条任务 ≤1 文件/≤150 行，带精确路径
[ ] 5. 只改清单内文件；要越界先停手报告，不擅自扩范围
[ ] 6. 门禁全绿并贴原始输出：cargo fmt --check / clippy -D warnings / test / vue-tsc / vitest / vite build
[ ] 7. git diff --stat 复核：≤500 行、无 skip/ignore/TODO、无计划外文件
[ ] 8. 人跑一遍 tauri dev 逐条验收 → 人提交 → 更新 spec 状态 + AGENTS.md 踩坑 + PROGRESS.md
```

---

## 7. 每轮结束时向人类汇报的模板

```markdown
## 第 N 轮：<story 标题>
**状态**：built（待人工验收） / blocked（卡在 X）

### 做了什么
- <对应 tasks.md 的 T00X，一行一条>

### 改了哪些文件
`git diff --stat` 原样粘贴（含行数）

### 验证证据（必须是原始输出，不是结论）
- `cargo clippy --all-targets -- -D warnings` → exit 0，0 warning
- `cargo test` → 12 passed（上轮 9，净增 3）
- `vue-tsc --noEmit` / `vitest run` → 8 passed
- `vite build` → dist 产物 1.2 MB
- 未做：打包冒烟、真实 IPC 手点（需人做）

### 偏离计划的地方
- <越界/换方案/临时绕过，写明原因与影响>

### 需要人决策
1. <问题，附两个候选方案与代价>

### 下一轮建议
- <一句：下一个 story 是什么，为什么是它>
```

---

## 8. 对 Tidelog 的具体落地（现状差距）

| 项 | 现状 | 建议动作 |
|---|---|---|
| 版本控制 | **无 git**（`git status` 报 not a repository） | 立刻 `git init` + 首次提交 PRD 与 SPEC；所有回滚/rewind/review 都建立在这上面 |
| Agent 入口文档 | 无 `AGENTS.md` | 建一份 ≤100 行：三套门禁命令、目录约定（`src-tauri/src/{commands,domain,db,ai}`）、禁止事项（不改 `migrations/` 已发布文件、不加依赖不问） |
| 规格 | `docs/SPECS/SPEC-001-tidelog-core.md` 是 **spec + plan 合体**（645 行，含选型理由、目录结构、SQL 模式） | 保留它当 plan/ADR；另建 `specs/` 下按 story 切的短 spec（每条 1~2 页），从 SPEC-001 的 P0 里切出第一轮 |
| 任务 | 无 `tasks.md` | 先只切 1 个 story：「逻辑日 + 一条 entry 的增删查」，跑通全链路再谈第二轮 |
| 门禁 | 无脚本 | 加 `just`/`npm scripts`：`check:rs`、`check:web`、`smoke`；先让 Agent 只会跑这三个命令 |

建议的前 5 轮：① 骨架（Tauri 起窗口 + 一条 `ping` 命令 + mock IPC 测试）→ ② 逻辑日 + entries CRUD → ③ 周摘要只读页 → ④ 导出 → ⑤ 打包与冒烟。每轮一个人工验收点，第 3 轮后插入一个收敛轮。

---

## 9. 来源

1. github/spec-kit — README（`/speckit-constitution`→`specify`→`plan`→`tasks`→`implement`→`converge`，逐步骤人工 review）：https://github.com/github/spec-kit ；模板原文：`templates/spec-template.md`、`plan-template.md`、`tasks-template.md`、`constitution-template.md`（https://raw.githubusercontent.com/github/spec-kit/main/templates/tasks-template.md）
2. BMAD-METHOD — README：https://github.com/bmad-code-org/BMAD-METHOD ；尺寸/人签规则：https://docs.bmad-method.org/start/why-bmad-works-this-way/ ；ticket 即 spec：https://docs.bmad-method.org/start/how-bmad-works/ ；仓库自用 AGENTS.md：https://raw.githubusercontent.com/bmad-code-org/BMAD-METHOD/main/AGENTS.md
3. Agent OS — README：https://github.com/buildermethods/agent-os ；`shape-spec.md`（spec 目录与 product/standards 结构）：https://raw.githubusercontent.com/buildermethods/agent-os/main/commands/agent-os/shape-spec.md
4. OpenSpec — README（change 四件套、清空上下文、与 Spec Kit 的对比）：https://github.com/Fission-AI/OpenSpec ；雷达评价：https://www.thoughtworks.com/radar/tools/openspec ；cc-spec-driven：https://github.com/mkhrdev/cc-spec-driven
5. Thoughtworks 技术雷达 — SDD：https://www.thoughtworks.com/radar/techniques/spec-driven-development ；GitHub Spec Kit：https://www.thoughtworks.com/radar/languages-and-frameworks/github-spec-kit
6. Anthropic — Claude Code 工程实践（指令 vs 钩子、给它一个检查、要证据、`/clear`、子 Agent 成本、评审 Agent）：https://www.anthropic.com/engineering/claude-code-best-practices
7. AGENTS.md 开放格式：https://agents.md/
8. Tauri v2 测试 — 总览：https://v2.tauri.app/develop/tests/ ；mock IPC：https://v2.tauri.app/develop/tests/mocking/ ；WebDriver / browser mode：https://v2.tauri.app/develop/tests/webdriver/

> 未核实项：任务描述中的「cc-spec-kit」未能找到同名仓库；BMAD v7 仍在 alpha，其 `tickets.toml` 具体 schema 以仓库 `reference/ticket-tree` 文档为准，本报告只用其公开的尺寸与状态规则。
