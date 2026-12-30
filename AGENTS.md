# AGENTS.md — Tidelog

给下一次接手这个仓库的 Agent 看的。只写「从代码里读不出来的东西」。

> 最后整理：2026-12-30（Android v0.2.0 公开发布后）。

## 这是什么

个人日记 + 周复盘桌面应用。单用户、无账号、数据只在本机。
Windows 桌面端（Tauri 2 + Rust + Vue 3 + TypeScript）+ 局域网同步；Android 端见 SPEC-009（已实现，模拟器与真机同步已验证）。
当前阶段：2026-12-30 已公开发布 Android `v0.2.0`（tag 指向 `9b91c90`，GitHub `qiyue-Y/Tidelog`）：启动延迟 3 秒静默检查 + 设置页手动检查 + 底部导航圆点；`latest-android.json` 来自公开 Release，流式下载 arm64 APK 后由 Kotlin `UpdatePlugin` 校验大小/SHA-256 并经 FileProvider 调系统安装器；`scripts/release.mjs` 负责校验/构建/签名/清单/草稿→发布（`--dry-run` 只构建）；PC 更新挂起 TODO。此前 2026-12-28 UDP 手动扫描与点扫描申请权限已实现；API 37 模拟器已验证 0.1.0→0.2.0 本地更新闭环（下载/权限引导/系统安装器/数据保留），release 构建与公开 Release 资产哈希已核验；`check:rs` 101 + 1 ignored、`check:web` 51 全绿；真机自动更新待验证（需先用 release APK 覆盖旧 debug 安装），Windows 仍需放行 UDP 47831 入站并复测真机手动扫描。下一步：真机安装 v0.2.0 release APK 并发布下一版本验收自动更新、M5 月度/年度复盘、M6 导出与快照；每轮开工第一件事读 `docs/PROGRESS.md`。

## 文档地图（读哪个）

| 文件 | 是什么 | 什么时候读 |
|---|---|---|
| `PRD.html` v0.24 | 产品定义，**唯一事实源**。含明确不做的事 | 任何需求判断有疑问时 |
| `docs/SPECS/SPEC-001-tidelog-core.md` v0.23 | 技术设计：选型、表结构、命令契约、不变量、AI 规则 | 动手写代码前必读 |
| `docs/SPECS/SPEC-007-threads-page.md` v0.1 | M5 第一部分主题页设计（列表/详情/改名/合并撤销/归档） | 改主题页前读 |
| `docs/SPECS/SPEC-008-lan-sync.md` v0.5 | M7 局域网同步设计（协议/配对/合并/命令/UI；桌面只接收、手机只发起、自动发现见 SPEC-010） | 改同步或排查同步问题时读 |
| `docs/SPECS/SPEC-009-android-app.md` v0.9 | M8 Android 端设计（Tauri 2 mobile + 只读周摘要 + 只做发起方同步 + UDP 手动扫描 + Android 17 本地网络权限 + 应用内更新） | 做 Android 前读 |
| `docs/SPECS/SPEC-010-lan-auto-discovery.md` v0.2 | 局域网同步自动发现设计（UDP 47831 三层探测、手机手动扫描/桌面应答、点扫描申请权限、移除手输地址与 mDNS） | 改自动发现/同步入口前读 |
| `docs/SPECS/SPEC-011-auto-update.md` v0.3 | Android 应用内更新设计（GitHub Releases `latest-android.json` + arm64 APK；`scripts/release.mjs`；PC 更新挂起 TODO） | 做应用更新/发版前读 |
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
5. 密钥存本机应用数据目录的加密文件（A2，2026-12-21 决定）：随机 master key 用 Windows DPAPI 包裹写 `ai_key.key`，API key 用 AES-256-GCM 加密写 `ai_key.dat`；不写 Windows 凭据管理器、不读环境变量、不落明文。
6. 周摘要用显式按钮生成，不自动生成。
7. 每日自动快照，`backups/` 保留 7 份。
8. 不做：完成率、连续天数、AI 评分/建议/情绪分析、云端、社交、推送提醒。
9. 黑名单词命中即整条丢弃，不静默放行、不自动重试。
10. 界面方向定为 D「Lumen」：macOS 式圆角窗口、228px 左侧栏、卡片分区，蓝色为唯一强调色。明暗两套主题**只换配色**，不换字号、行高、栏宽与布局；主题三态：默认跟随系统，选浅色/暗色后固定。
11. 主题偏好：`meta.theme` 存 `system` / `light` / `dark`，走 `get_settings` / `set_settings`；`system` 时监听 `prefers-color-scheme` 实时跟随。旧 `localStorage['tidelog-theme']` 只作首次迁移。
12. 不做：自定义配色、主题编辑器、按内容或时段自动换色。
13. 今天页允许通过日期导航补写过去日期，未来日期不可选；切换日期前以快照保存当前记录，保存失败就留在当前日期。
14. UI 字体：西文/数字默认系统 `Segoe UI`；品牌名用 Urbanist，日期数字与中文统一用 `OPPO Sans 4.0`（官方可变字体，原样打包 TTF 22.7MB；按用户 2026-11-28 确认不再署名；仍禁止修改字体文件、禁止单独分发字体），等宽数字用 DM Mono。Urbanist / DM Mono 以本地 WOFF2 打包，不再从 Google Fonts 在线加载；桌面小字下限 15px（第 3 轮由 12px +3）。
15. 外壳与窗口：无应用内顶栏（品牌只在系统标题栏）；主题入口在设置页「外观」，用跟随系统 / 浅色 / 暗色三态分段控件；侧栏可折叠为 64px 图标栏并记住（`localStorage`）；最小窗口 1000×600，不再有窄屏字号缩小/堆叠断点。
16. 心情五档用本地内嵌的 Tabler Icons 单色表情（`mood-sad-2` / `mood-sad` / `mood-empty` / `mood-smile` / `mood-happy`，MIT，许可证在 `src/assets/icons/`；`aria-label` / `title` 保留文字档位）；「补写」徽标在正文卡头部；「回今天」为图标按钮。
17. 「今天」正文卡的分隔线在标题下方（整宽），输入区本身不再画下划线；正文/计划标题点击聚焦对应输入；计划回车后保持焦点连续录入，提示文案不含「回车确认」。
18. 今日计划 = 今日待办：可空、可勾选完成；未完成项在下次实际打开计划时带入（完成项不继承）。没打开的日子算「未记录日」，不建 `plan_days`、不建计划行；继承从 `meta.lastPlanDay`（最近一次在当天实际打开的计划日）继续，跨过这些未记录日。某天实际打开但计划为空/被删空，则次日从它继承 0 条，不再往前找；过去日期补看不会更新 `lastPlanDay`。新增项当天用强调色、继承项中性色，次日全部同色。每天只初始化一次（`plan_days` 标记）；旧 `entries.plan` 文本首次读取时按行迁移为继承项。没有完成率、逾期或累计统计。
19. 日期选择用自绘月历（`src/components/DatePicker.vue`），不加第三方日期库；未来日期禁用，键盘可用；日期箭头/日历按钮为无底衬图标按钮，悬停/按下用强调色软背景。
20. 今天页不提供 AI「提取任务」入口（未接 AI，M4 再做）；任务区已按 M2 恢复：任务条目区合并在正文卡内、正文下方，只支持手动输入、删除与 stale 提示（不再有「将选中文字建为任务」入口）；`entries.plan` 字段保留。
21. 任务便签是独立的置顶浮窗（label `sticky`，`always_on_top`、`skip_taskbar`、无边框透明），不是桌面壁纸层：不做 WorkerW、不做 `always_on_bottom`；托盘常驻见第 22 条。支持左/右/上三条边吸附，下边缘不参与；左右竖条 28×96，顶部横条 96×28，标签只显示 Urbanist 13px 的「TideLog」，不带图标或拖点；展开统一 320×400 卡片；默认右侧距顶 96px。悬停展开；靠近支持边时移开 650ms 自动收起，拖到屏幕中间则保持展开；便签头部不放收起/关闭按钮，关闭只走设置页开关。只显示逻辑今天的计划，可勾选并与主窗口双向同步；设置页只有一个开关。卡片和标签不画投影。只在主窗口最小化、隐藏到托盘或不可见时显示：主窗口 `Resized` / `Focused` 触发 `sync_visibility`，打开/恢复即销毁标签，开关保持开启；启动时主窗口可见，不显示标签。窗口创建/移动/显示命令必须 `async fn`（Tauri 同步命令跑主线程会自锁）。关主窗口按第 22 条：默认隐藏到托盘、应用不退出，可设置改为退出；从托盘菜单退出时便签一起关闭。
22. 托盘与开机自启动：应用运行期间常驻托盘（`tauri` 的 `tray-icon` feature），左键/菜单「显示 Tidelog」恢复主窗口，菜单「退出 Tidelog」先发 `tray-exit-requested` 让前端 `flushSave()`，成功后 `quit_app` 退出。关闭主窗口按 `meta.closeAction` 分支：`tray`（默认）调 `hide_main_window` 隐藏、不销毁；`exit` 调 `quit_app` 退出。托盘菜单「退出」始终退出。设置页「启动与托盘」把开机自启动开关和「关闭主窗口时」二选一分段控件拆开。设置页「开机自启动」写当前用户 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `Tidelog` 值，内容为 `"<exe>" --hidden`；关闭时删除，不写系统级、不要管理员权限。启动参数 `--hidden` 时主窗口隐藏到托盘；主窗口配置 `visible:false`，`setup` 里异步 `show` 或保持隐藏，避免正常启动闪窗。
23. 今天页布局（2026-12-15）：日期行右侧（与日期同一行）是心情五档、无底衬背景；正文卡头部左侧「今天 / 补写」，不常驻显示「已保存 / 保存中」，仅保存失败时在正文卡内提示；心情点击后标脏并立即保存。任务条目区合并在正文卡内、正文下方，用 1px 分割线隔开（无独立任务卡），任务列表与添加输入都在正文卡内；其下是今日计划（待办）卡，铺满整行。计划条目与任务条目之间留 7px 间隙，分隔线画在条目盒之间的空隙而非贴在盒上；计划条目上下内边距 6px。手动任务仅通过输入框直接输入，均为 `source='manual'`、可脱离正文；AI 条目由 `accept_task` 按 UTF-16 偏移切片并取首次出现位置（前端暂不暴露该命令，留给 M4）；`save_entry` 事务内重校验 AI 条目，失配置 `stale=1` 并显示「原文已修改」，不删除。
24. 休息日不再手动开关（2026-12-15）：取消「工作日 / 休息日」Switch 与 `save_entry.isRest` 入参；当天正文（`trim`）与任务条目都为空即自动视为休息日，`EntryWithTasks.isRest` / `EntryBrief.isRest` 由后端按内容派生；旧 `entries.is_rest` 列保留不读不写；不再单列「未记录」状态。
25. 底部不再加独立模块（2026-12-15 用户决定）：不在今天页下方新增「记忆 / AI 建议」模块，记忆与 AI 的内容放到后续需求实现里（如 M4 AI 任务提取与周摘要等）。安装版验收（MSI/NSIS、`--hidden` 自启动）等功能彻底稳定之后再统一做（2026-12-20 用户决定）。
26. 周复盘 M3（2026-12-15，详见 `docs/SPECS/SPEC-003-week-review.md`）：侧栏「本周」启用；默认本周，可翻任意历史周，未来周不可进入；当前周标「本周尚未结束」，只统计到逻辑今天（之后日期 `future` 不算休息日）。四块固定顺序：① 本周做了什么（AI 未接前空态占位）→ ② 本周动过的线（含任务归线）→ ③ 反复出现的词（无重复时整块不显示）→ ④ 原文（默认折叠，展开到每天显示正文+任务+心情，可选中正文片段挂到线）。任务归线两步点选（点任务→点线；「不归类」清除），在归线面板可新建线（名称 1..=40 字 + 类型事件/问题，同名活跃线拒绝）；改名/合并/归档/独立线页留 M5。归线与原文挂线都落 `thread_mentions`（任务归线的 quote=任务文本；换线/不归类/删任务软删除旧提及；原文挂线按 `thread_id+entry_id+quote` 幂等），线的提及次数与最近日期均从 `thread_mentions` 派生。词频本地 `jieba-rs` 0.12：素材为本周非 future 日的正文 + 未 stale 任务文本；保留 `n*` 与 `v*` 词性（实测 jieba-rs 把「拖延/熬夜/开会」标成 v、「实验」标成 vn，只留 `n*` 会漏 PRD 例子）+ 停用词 + 长度≥2 + 次数≥3 + 按次数降序取前 5，dates 去重升序。`get_week` 返回 `weekStart/weekEnd/days(含 state: rest|tasks_only|recorded|future, entryId, mood, body, tasks)/restCount/threads/repeatedWords`。
27. 主题页 M5 第一部分（2026-12-25，详见 `docs/SPECS/SPEC-007-threads-page.md`）：侧栏「主题」启用；用户可见文案统一「主题」。活跃列表与休眠主题组内按最近提及日倒序，超过 30 天无提及（逻辑日）标「休眠」置底，不写 `status='dormant'`、不自动归档；提及次数/首末日期/最近三次日期从 `thread_mentions` 派生，不维护 `threads.first_seen_date`/`last_seen_date`。改名旧名进 `thread_aliases`。合并只允许活跃主题，提及与任务归属迁移到目标、来源软删除、来源名进目标别名，记录存 `merge_logs`（迁移 `0003`），可在目标详情顶部撤销并完整还原。仅事件线可归档/取消归档（问题线只休眠）；归档后不能再归任务或挂片段。`get_week` 不再按主题状态过滤，归档/休眠主题的当周提及仍在周复盘显示。本轮不做 AI 合并提议、删除主题、主题页新建与月度/年度复盘。
28. 局域网同步 M7（2026-12-25，详见 `docs/SPECS/SPEC-008-lan-sync.md`）：`entries`/`summaries` 用确定性 id（`e-<log_date>`、`s-<kind>-<period_start>-v<version>`，迁移 `0004` 重写旧行与子表引用），`thread_aliases` 重建为 id 主键 + 同步列 + 软删除，`merge_logs` 补同步列，`plan_days` 不同步、计划继承只在桌面端执行；`sync_peers` 记录唯一对端与 `recv_seq`；配对用 6 位码 + Argon2id + XChaCha20-Poly1305 信封，临时监听 47821–47830（3 分钟空闲关闭）与 UDP 47831 自动发现应答；手机进入设置页不自动扫描，点「扫描附近电脑」时才经 `LocalNetworkPlugin` 申请本地网络权限并手动触发扫描（组播 224.0.0.167 + 广播 + 子网单播扫描，非阻塞收发，SPEC-010），不保留手输地址；mDNS 与 mdns-sd 已移除；数据走 `/sync/hello|summary|push|pull`，按 `origin_device = 本机 AND seq > 游标` 增量、200 行/1 MiB 分批，并发较晚胜出、落败进 `conflict_copies`（可设为当前/忽略）；桌面只注册接收方同步命令、手机只注册发起方同步命令（角色固定不可颠倒，桌面不发现/不输对端地址/不发起同步，手机不监听）；**Android 17（API 37）本地网络保护：`AndroidManifest.xml` 声明 `ACCESS_LOCAL_NETWORK`，`LocalNetworkPlugin.kt` + `sync/local_network.rs` 在点扫描时检查/申请权限（拒绝返回可读错误；`MainActivity` 不再启动时申请），否则局域网请求 30 秒超时（模拟器 API 35 不触发；API 37 镜像已实测弹窗/发现/配对/同步）；**设置页加同步卡；新依赖 `axum`/`tokio`/`argon2`/`chacha20poly1305`/`if-addrs` 已于 2026-12-25 批准（`mdns-sd` 同日批准、2026-12-28 按 SPEC-010 移除）。
29. Android 应用内更新（2026-12-29，详见 `docs/SPECS/SPEC-011-auto-update.md`）：版本升到 0.2.0；设置页「版本与更新」+ 底部导航圆点；启动延迟 3 秒静默检查 + 手动检查；`latest-android.json`（GitHub `qiyue-Y/Tidelog` 公开 Release）比较 `versionCode`、流式下载 arm64 APK 到 `cache/updates`、`UpdatePlugin.kt` 校验大小/SHA-256 后经 FileProvider 调系统安装器（`REQUEST_INSTALL_PACKAGES`，需用户允许未知应用并确认，不能静默安装）；`tokio` 增 `fs`/`io-util` feature（已批准，无新 crate）；`scripts/release.mjs` 本地构建 release 签名 APK + 生成清单 + `gh` 草稿→发布；release keystore 在仓库外 `~/.android/tidelog-release.jks`，`src-tauri/gen/android/keystore.properties` 已忽略；PC 端自动更新挂起 TODO（不用安装包、只保留 exe 手动使用）。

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
src/assets/fonts/                                     Urbanist / DM Mono WOFF2 + OPPO Sans TTF + 许可
src/{api,stores,views,styles}/                       前端
src/components/                                      前端组件（DatePicker 等）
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