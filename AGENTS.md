# AGENTS.md — Tidelog

给下一次接手这个仓库的 Agent 看的。只写「从代码里读不出来的东西」。

## 这是什么

个人日记 + 周复盘桌面应用。单用户、无账号、数据只在本机。
Windows 桌面端（Tauri 2 + Rust + Vue 3 + TS），**Android 与多端同步已推迟，本期不写**。
当前阶段：界面定调中，尚未建工程。

## 文档地图（读哪个）

| 文件 | 是什么 | 什么时候读 |
|---|---|---|
| `PRD.html` v0.2 | 产品定义，**唯一事实源**。含明确不做的事 | 任何需求判断有疑问时 |
| `docs/SPECS/SPEC-001-tidelog-core.md` v0.2 | 技术设计：选型、表结构、命令契约、不变量、AI 规则 | 动手写代码前必读 |
| `docs/research/ai-iteration-workflow.md` | 迭代节奏调研（外部资料） | 调整工作流程时参考 |
| `docs/PROGRESS.md` | 当前阶段、下一步、已知缺口 | **每轮开工第一件事读它**，收尾时改它 |
| `ui/direction-*.html` | 三个界面方向静态稿 | 确认视觉方向后，token 搬进 `src/styles/` |

PRD 说做什么，SPEC 说怎么落地。两者冲突时以 PRD 为准，并回来改 SPEC。

## 已定的决定（不要再按旧版本做）

1. 任务提取**只在点按钮时**调 AI；保存正文不触发任何 AI 调用。
2. `source='ai'` 的任务必须是正文连续子串；`source='manual'` 允许脱离正文（对应「仅任务」日）。
3. 「反复出现的词」用本地分词（jieba-rs）算，不依赖 AI。
4. 「思考」不单独设栏，入口在周复盘原文块里「选中片段 → 挂到线」。
5. 密钥存 Windows 凭据管理器（`keyring`），不读环境变量、不落明文。
6. 周摘要用显式按钮生成，不自动生成。
7. 每日自动快照，`backups/` 保留 7 份。
8. 不做：完成率、连续天数、AI 评分/建议/情绪分析、云端、社交、推送提醒。
9. 黑名单词命中即整条丢弃，不静默放行、不自动重试。

## 目录约定

```
src-tauri/src/{commands,domain,db,ai,export,sync}/    Rust 侧，一个模块一类对象
src-tauri/migrations/NNNN_*.sql                       迁移，已发布的文件禁止改
src/{api,stores,views,styles}/                       前端
```

- `domain/` 只放纯函数（逻辑日、子串校验、UTF-16 偏移换算），**不碰 DB、不碰 Tauri API**，这样能脱离应用单测。
- 前端只通过 `src/api/` 里的类型化封装调 `invoke`，不散落裸 invoke。

## 门禁（脚手架建立后可用；跑不过不许说「做完了」）

```
npm run check:rs    # cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
npm run check:web   # vue-tsc --noEmit && vitest run && vite build
npm run smoke       # tauri dev 起窗口，点一遍关键路径（需人看）
```

## 禁止事项

- 不擅自加依赖：`Cargo.toml` / `package.json` 的改动必须逐条说明理由并等人批准。
- 不改已发布的 `migrations/*.sql`，要改就加新文件。
- 不把密钥写进文件、日志、commit、测试夹具。
- 不加组件库（PRD 与 SPEC 都定了，界面自己写）。
- 不自动提交、不自动 push。
- 不新增「未完成 / 逾期 / 待办」语义，不出现完成率类统计。

## 汇报

每轮结束按 `docs/research/ai-iteration-workflow.md` 第 7 节的模板：做了什么 / 改了哪些文件（`git diff --stat` 原文）/ 验证证据（命令 + 原始输出）/ 偏离计划的地方 / 需要人决策的点。
没验证过的不要写「已验证」。Tauri 特有验证见 SPEC §10：编译、mock 是 Agent 自证；窗口、打包、真机交互必须人点。
