# AGENTS.md — Tidelog

给下一次接手这个仓库的 Agent 看的。只写「从代码里读不出来的东西」。

> 最后整理：2026-11-24（字体本地化、日期补写、自动保存快照后）。

## 这是什么

个人日记 + 周复盘桌面应用。单用户、无账号、数据只在本机。
Windows 桌面端（Tauri 2 + Rust + Vue 3 + TypeScript）。**Android 与多端同步已推迟，本期不写。**
当前阶段：第 2 轮 2b 及补写/字体收尾完成（单实例、主题入库、list/delete、日期导航与过去日期补写、自动保存快照、字体本地化；`check:rs` 12 个、`check:web` 16 个测试全绿；WebView2 CDP 验过主题持久化、补写不串日、字体加载与 900×600 布局）。M1 的连续三天验收还没做。下一步 M2：任务条目（手动新增、子串校验、stale）；任务提取仍在后续轮次。每轮开工第一件事读 `docs/PROGRESS.md`。

## 文档地图（读哪个）

| 文件 | 是什么 | 什么时候读 |
|---|---|---|
| `PRD.html` v0.5 | 产品定义，**唯一事实源**。含明确不做的事 | 任何需求判断有疑问时 |
| `docs/SPECS/SPEC-001-tidelog-core.md` v0.8 | 技术设计：选型、表结构、命令契约、不变量、AI 规则 | 动手写代码前必读 |
| `docs/research/ai-iteration-workflow.md` | 迭代节奏调研（外部资料） | 调整工作流程时参考 |
| `docs/PROGRESS.md` | 当前阶段、下一步、已知缺口 | **每轮开工第一件事读它**，收尾时改它 |
| `ui/README.md` | 方向 D 定稿、明暗主题、token 清单与落地方式 | 改界面前读 |
| `ui/direction-{a..f}.html` | 六个界面方向静态稿；D 已选，其余参考；A/D/E/F 可切明暗 | 确认视觉细节时打开 |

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
10. 界面方向定为 D「Lumen」：macOS 式圆角窗口、228px 左侧栏、卡片分区，蓝色为唯一强调色。明暗两套主题**只换配色**，不换字号、行高、栏宽与布局；首启按系统偏好，之后记住选择。
11. 主题偏好：骨架轮存 `localStorage['tidelog-theme']`；M1 建库后写入 `meta.theme`，走 `get_settings` / `set_settings`。
12. 不做：自定义配色、主题编辑器、按内容或时段自动换色。
13. 今天页允许通过日期导航补写过去日期，未来日期不可选；切换日期前以快照保存当前记录，保存失败就留在当前日期。
14. UI 字体：西文/数字默认系统 `Segoe UI`；品牌名用 Urbanist，日期数字与中文统一用 `OPPO Sans 4.0`（官方可变字体，原样打包 TTF 22.7MB；OPPO 许可要求软件内署名、禁止修改字体文件、禁止单独分发字体），等宽数字用 DM Mono。Urbanist / DM Mono 以本地 WOFF2 打包，不再从 Google Fonts 在线加载；桌面小字最小 12px。

## 解释与汇报的规矩（用户反馈，硬要求）

用户是基础 Web 程序员，正在学 Tauri/Vue。以下不是建议，是验收标准：

1. **术语第一次出现要拆开**：中文名 + 英文全称 + 一句人话 + 一个他熟悉的类比。Tauri 专有词（IPC、ACL、WebView2、capabilities、mock IPC）必须解释，禁止只甩缩写或自造词。
2. **先回答问题，再讲代码**：先说「问题是什么、怎么解决」，再说目录、函数、架构。不要把实现细节放在问题前面。
3. **汇报按「我做了什么」组织**：过程 → 卡在哪 → 怎么解决 → 证据。知识点挂在过程里，不单列零碎「学习点」。
4. **工具失败先查再报**：先查原因，把事实和候选方案告诉用户，再决定是否换路。不把「工具异常」当成「工具不存在」，不静默换路。
5. **用户说「先回答」「不用执行修改」「先汇报」时，只答不动手。**
6. **未实测的不写「已验证」**。截图只能证明结构（无溢出、有高度），不能替用户判断好不好看；边界要说清。
7. **证据给原始输出**：命令 + 原始输出；文档改动给 `git diff --stat`。

## 工具与环境

- Windows 10/11，命令用 Git Bash 或 PowerShell 语法。
- **浏览器任务优先用 ego lite**（用户 2026-11-21 决定）：打开页面、点按钮、抓 DOM、截图都用它。2026-11-21 修好：`C:\Users\qiyue\.local\share\ego\active_version_dir` 从 0.6.3.14 重指到 0.6.3.17；`ego-browser` 已在 PATH，`ego-browser --version` 通过。
- **ego lite 不可用时，用 Chrome DevTools MCP 兜底**（Chrome，同为 Chromium）。无头 Edge 在当前执行环境会静默退出（加 `--no-sandbox` 也一样），不再作为默认；失败要报告，不静默换。
- Tauri 窗口在 Windows 上跑 WebView2，内核是 Edge/Chromium；这是背景知识，不再决定截图工具。
- 在 DSH 沙箱内启动 Chromium 可能报 `mojo platform_channel: 拒绝访问`（要建命名管道）；需要申请沙箱外执行。
- 在当前 Qoder 执行环境启动 Tauri：默认 WebView2 数据目录（`%LOCALAPPDATA%`）会被拒（os error 5）；先设 `WEBVIEW2_USER_DATA_FOLDER` 到项目内 `.tmp/webview2-run`（Git Bash：`WEBVIEW2_USER_DATA_FOLDER="$PWD/.tmp/webview2-run" npm run smoke`）。正常桌面终端先试原命令。
- 本地库用 **rusqlite `bundled`**（编译内置 SQLite），不再依赖 Windows 自带 `winsqlite3`。2026-11-22 用户从 DSH 删掉 Tidelog 工作区后，用 `icacls "…" /reset` 清掉根目录的 DSH capability ACE 与 `Everyone` deny，再用 `icacls "…" /setintegritylevel "(CI)(OI)Medium"` 设根标签；Windows 把变化传给继承子项，抽查 `.git`、`node_modules`、`target`、build-script 均为 Medium。旧 target 已 `cargo clean`。Git Bash 下 `icacls` 的参数前要加 `MSYS_NO_PATHCONV=1`。
- 本机 VS18 BuildTools 的 `vcvars64.bat` 仍会报错，且当前 agent shell 不自动加载 VS 环境。跑 `cargo` / `npm run smoke` 前先从 x64 Native Tools 命令提示符启动，或手动设 `PATH` / `INCLUDE` / `LIB`（MSVC `14.51.36231`、Windows SDK `10.0.26100.0`）。已验证该环境能编 `bundled`，`check:rs` 8 个测试通过；`check:rs` / `smoke` 不再设 `SQLITE3_*`。
- Tauri 构建两层：`vite build` 出静态文件 → `cargo build` 嵌入二进制。便宜的前端检查先跑，贵的 Rust 编译后跑。
- Tauri 2 的 ACL（Access Control List，访问控制列表）写在 `src-tauri/capabilities/*.json`；没写是运行时拒绝，不是编译错误。mock IPC 通过 ≠ 真机能跑。

## 目录约定

```
src-tauri/src/{commands,domain,db,ai,export,sync}/    Rust 侧，一个模块一类对象
src-tauri/migrations/NNNN_*.sql                       迁移，已发布的文件禁止改
src/assets/fonts/                                     Urbanist / DM Mono WOFF2 + OFL
src/{api,stores,views,styles}/                       前端
ui/                                                  界面静态稿，不是产品代码
.tmp/ .screenshots/                                  一次性脚本与截图，被 git 忽略
```

- `domain/` 只放纯函数（逻辑日、子串校验、UTF-16 偏移换算），**不碰 DB、不碰 Tauri API**，能脱离应用单测。
- 前端只通过 `src/api/` 里的类型化封装调 `invoke`，不散落裸 invoke。
- 颜色只走 `src/styles/tokens.css` 的语义变量（`--bg --surface --ink --muted --accent --card --line` 等），组件不写死色值；暗色由 `html[data-theme="dark"]` 覆盖同一组变量。

## 门禁（已写进 `package.json`；跑不过不许说「做完了」）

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
- 不把明暗主题做成自定义配色或主题编辑器。

## 汇报

每轮结束按 `docs/research/ai-iteration-workflow.md` 第 7 节的模板：做了什么 / 改了哪些文件（`git diff --stat` 原文）/ 验证证据（命令 + 原始输出）/ 偏离计划的地方 / 需要人决策的点。

组织顺序按「我做了什么」，不要写成零碎学习点。没验证过的不要写「已验证」。Tauri 特有验证见 SPEC §10：编译、mock 是 Agent 自证；窗口、打包、真机交互必须人点。