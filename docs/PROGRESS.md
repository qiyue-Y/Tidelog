# 进度

给下一轮接手的人看：现在在哪、下一步做什么、哪些是已知缺口。
每次收尾改这个文件，比在对话里留交代可靠。

## 当前阶段

2026-12-25（M7 局域网同步，SPEC-008）：设置页「AI」卡后新增「局域网同步」卡（设备名、查找附近设备/本机地址/发现列表、手输 IP:端口、发起方 6 位配对码与倒计时、被动方输入码确认/拒绝、对端立即同步与大传输确认、冲突副本查看/设为当前/忽略）；新增迁移 `0004_sync.sql` + `db/schema_v4.rs`：`entries` 改确定性 id `e-<日期>`（同步改 tasks/thread_mentions 引用）、`summaries` 改 `s-<kind>-<start>-v<version>`、`thread_aliases` 重建为 id 主键+同步列+软删除、`merge_logs` 补同步列、新增 `sync_peers`；`Settings` 增加 `deviceName`（缺省「我的电脑」）；新增 `sync/` 模块（`merge` 行合并/冲突副本/差量游标、`crypto` Argon2id + XChaCha20-Poly1305、`keys` 配对密钥文件 DPAPI+AES-GCM、`runtime` 临时 axum 服务/mDNS/空闲 3 分钟关闭、`server` `/sync/*` 端点、`session` 客户端与配对轮询）与 11 个命令；新增依赖 `axum`、`tokio`、`mdns-sd`、`argon2`、`chacha20poly1305`、`if-addrs`（用户 2026-12-25 批准）。`check:rs` 94 项、`check:web` 49 项全绿；浏览器 `/tests/sync-card.html` PASS（含 1000×600 明暗无溢出），既有 `/tests/frontend-polish.html`、`/tests/ai-flows.html`、`/tests/threads-page.html` 均 PASS；Rust 覆盖迁移 0004、合并分支/冲突副本/游标/200 行分批/配对校验 5 次/HTTP 集成（回环起监听、配对、双向同步、并发冲突与切回）。未做真实双机/真窗口人工验收（Windows 防火墙与 mDNS 实际表现待测）。

2026-12-25（周页再调）：周复盘去掉「本周做了什么」整块（前端移除周摘要 UI 与相关状态，`generate_week` 等 Rust 命令、API、`get_week.ai` 保留）；「本周任务」文案改为「本周事项」，每条事项前显示所属日期（MM-DD，如 12-22，数据来自 `task.date`）；`check:web`、三套浏览器回归 PASS，1000×600/1280×880 截图核对无溢出。未做真实 Tauri 窗口与人工验收。

2026-12-25（周页界面微调）：周复盘「心情概览」移到「本周做了什么」上方并去掉分割线；删除摘要区「统计截至逻辑今天」小字；页面区块间距 20→28px、每日记录卡片间距 12→16px、摘要卡内间距 10→12px；每日记录只保留正文与心情（仅任务日不再生成每日记录卡，任务与 stale 提示只在「本周任务」显示）；新增 `src/components/SelectMenu.vue` 自绘下拉，替换周页全部原生 `<select>`（任务「添加主题」、周摘要版本、新建主题类型），使用 `--card` / `--line` / `--accent` / 新增 `--shadow-pop` token，支持方向键、Home/End、Enter、Esc、点击外部关闭；`check:web`、`/tests/frontend-polish.html`、`/tests/ai-flows.html`、`/tests/threads-page.html` PASS；1280×880、1000×600 明暗截图核对无横向溢出。同日审查员复核摘要卡后补：`.summary-body` / `.summary-empty` / `.summary-editor` 改纵向 flex、间距 12px（修复列表紧贴按钮）；`.summary-tag` / `.summary-note` 13px→15px 基线；多版本时不再重复显示「已编辑」徽标；摘要操作按钮统一 100×36 并在卡片内右对齐。浏览器实测单版本摘要卡列表与按钮间距 12px、三套回归 PASS。PRD v0.20、SPEC-003 v0.5、SPEC-006 v0.3 已同步。未做真实 Tauri 窗口与人工验收；该补丁未重新编译 exe。

2026-12-25：**M5 第一部分「主题」页已完成（SPEC-007），待人工验收与真实窗口验证。** 侧栏「主题」启用；活跃/已归档/全部筛选；列表展示类型、提及次数、首次/最近提及日与最近三次日期，超 30 天无提及（逻辑日）标「休眠」置底（派生值，不写 `status='dormant'`）；详情按时间正序列全部提及、点日期跳回当天；改名（旧名进 `thread_aliases`）；合并（仅活跃主题：提及与任务归属迁移、来源软删除、来源名进别名）与撤销（目标详情顶部提示，完整还原）；仅事件线可归档/取消归档；`get_week` 不再按主题状态过滤，归档/休眠主题的当周提及保留；新增迁移 `0003_merge_logs.sql` 与命令 `get_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread`，报错文案统一「主题」。`check:rs` 78 项、`check:web` 45 项全绿；浏览器 `/tests/threads-page.html`、`/tests/frontend-polish.html`、`/tests/ai-flows.html` 均 PASS；1000×600 明暗截图核对主题列表与详情无溢出。未做真实 Tauri 窗口与人工验收。同日另改：周摘要单版本时隐藏版本号与版本选择器（多版本才出现选择器，选项显示「第 n 版」）；周复盘页全部 `<select>` 补主题化外观（`appearance:none` + `currentColor` 箭头 + `option` 主题色）。

2026-12-21：**M4 AI 已实现（SPEC-005 v0.3 / SPEC-006 v0.2），待人工验收与真实密钥联调。** 密钥改为 A2 本机加密文件（用户决定不走 Windows 凭据管理器）：随机 master key 用 Windows DPAPI 包裹写 `ai_key.key`，API key 用 AES-256-GCM 加密写 `ai_key.dat`（`aes-gcm` / `getrandom` / `windows-sys` 替换 `keyring`）。新增 `extract_tasks` / `generate_week` / `update_summary` / `save_manual_summary` / `get_summary` / `list_summaries` 与 `set_ai_key` / `get_ai_key_status` / `test_ai_connection` / `list_ai_models`，`get_week` 增 `ai` 块；今天页「提取任务」候选高亮+收下/忽略/取消，周页「本周做了什么」区含生成/编辑/手动填写/版本切换/降级；设置页新增「AI」卡，地址/模型/密钥填入即保存（无保存/清除按钮与保存行），卡头「测试」按钮（成功绿色胶囊），模型右侧白底下载图标按钮拉取 `/models` 下拉；侧栏顶部加 logo + TideLog 品牌名。`check:rs` 72 项、`check:web` 40 项通过；浏览器 `/tests/frontend-polish.html` 与 `/tests/ai-flows.html` 均 PASS，1000×600 浅色截图核对周摘要与设置 AI 卡、暗色 DOM 核对无溢出。未做真实 AI 调用（无密钥）、桌面真窗口。2026-12-22：周复盘页周日期标题 h1 对齐今天页大日期规格（34px/1.1/-0.03em → 38px/1.08/-0.035em + nowrap）；浏览器 1000×600 实测两页日期计算样式一致、本周与上一周标题一行不溢出。

2026-12-20：**用户人工验收 M3 周复盘界面（阅读优先改版，SPEC-003 v0.3 / PRD v0.18）通过。**安装版验收（MSI/NSIS、`--hidden` 自启动）改为**功能彻底稳定之后再统一做**。下一步进入 M4 AI（任务提取、周摘要、手动填摘要、密钥加密存本地、黑名单词整条丢弃）。

2026-12-19：[SPEC-003 v0.3](SPECS/SPEC-003-week-review.md) / PRD v0.18。周主题详情分组展示任务和带日期的只读日记片段，纯片段也能展开。统计与引用共用所查周截至逻辑今天的有效提及，排除软删除与非活跃主题；无迁移或新增写命令。保存后刷新失败保留摘要，只重试读取。`npm run check:rs` 60 项、`npm run check:web` 36 项通过。ego lite 1000×600 `/tests/frontend-polish.html` PASS（含连续刷新失败与重试、选区挂主题）。Tauri 调试窗口隔离库 `.tmp/data-week-v03` 实测浅色/暗色混合与纯片段主题展开，1000×600 主题行可用/滚动宽均为 637px。人工视觉验收于 2026-12-20 通过；安装版验收移至功能彻底稳定之后。

2026-12-19：已按 [SPEC-004](SPECS/SPEC-004-frontend-polish.md) 完成三批前端修复；按 [SPEC-003 v0.2](SPECS/SPEC-003-week-review.md) 与 PRD v0.17 将周页改为阅读优先，删除 AI 摘要占位，按实际记录显隐，加入周心情导航、任务行内主题选择/即时归属、真实主题统计、高频词标签与逐日正文展开。`npm run check:web` 通过（36 项）；1000×600 浏览器 mock 覆盖空周、仅心情、仅任务、正文展开、主题归属失败保留和选区挂主题。Tauri 调试窗口在隔离测试库中启动；WebView2 CDP 核对主题创建与任务归属写入、周内日期跳转、空周「去写今天」、正文展开、1000×600 与明暗配色；可见内容区无横向溢出。Windows 桌面 UI 自动化的快照接口因执行器报告工作区 DACL 私有权限拒绝而未使用。下一步人工复查真实视觉与边界，再进入 M4。

第 3 轮今天页改版完成（2026-11-28）：今日计划改为待办（迁移 0002；勾选完成、次日只继承未完成项、新增/继承分色）；日期选择改为手写月历；小字下限 12→15px、导航 15、计划 16；日期箭头/日历改无底衬图标按钮；删除任务区、提取入口与「数据只在本机」卡；明暗中性色、中文 OPPO Sans 4.0（原样 TTF，不再署名）。同日补丁：移除应用内顶栏、明暗入设置页、侧栏可折叠 64px、最小窗口 1000×600、心情改单色表情、正文下划线/标题聚焦、计划回车连续录入。2026-11-29 补：心情换 Tabler 图标、正文卡分隔线移到标题下、主题改为跟随系统/浅色/暗色三态。2026-11-30 新增 FR-11 任务便签：设置页一个开关，只在主窗口最小化/隐藏到托盘/不可见时显示置顶标签（启动与主窗口打开时不显示），主窗口恢复即关闭标签；支持左/右/上三边吸附（下边不参与）；左右为 28×96 竖条、顶部为 96×28 横条，标签只显示 TideLog，悬停展开为 320×400 卡片；靠近支持边时移开 650ms 自动收起，拖到中间保持展开；头部只有打开主窗口按钮，不提供收起/关闭，关闭走设置页开关；卡片与标签没有投影。只显示逻辑今天计划，可勾选并与主窗口双向同步；位置记忆、再次最小化恢复吸附边与位置；关主窗口隐藏到托盘、应用不退出，托盘菜单可显示主窗口或退出。2026-12-03 新增 FR-12：常驻托盘、关闭隐藏到托盘、设置页开机自启动（写当前用户 Run 键 + `--hidden` 启动）。`check:rs` 34、`check:web` 29 测试全绿；WebView2 实测悬停/收起、置顶、Win+D 后仍可见、勾选双向同步、拖动记忆、关主窗口退出；三边吸附实测右/左/上、顶部横条、下边不触发、重启恢复。2026-12-03 修计划跨未记录日继承：新增 `meta.lastPlanDay`，未打开的日子不建计划行，未完成项从最近一次实际打开的计划日继续带入；存量 12 月 1 日 2 条已补入 12 月 3 日。2026-12-15 用户人工验收现有功能全部通过（第 3 轮、任务便签、托盘/自启动与关闭行为、计划继承）。同日完成 M2 任务条目与今天页布局调整：任务卡在正文下方、计划卡下移，两卡铺满整行；取消常驻「已保存」，心情五档移入正文卡头部右上角；任务支持手动输入、正文选区建任务、软删除与 AI 条目 stale 提示（「原文已修改」不删除）；计划条目加 7px 间隔、分隔线居中不贴盒子并补 6px 纵向内边距；顺带修心情/休息开关未标脏导致不落库。`check:rs` 43、`check:web` 32 测试全绿；WebView2 实测布局、选区建任务（含 emoji）、仅任务日、stale、删除、心情与休息入库、1000×600 无横向溢出。同日再改：取消任务卡「将选中文字建为任务」按钮与选区监听（前端移除 `acceptTask` 封装，Rust `accept_task` 留给 M4）；取消「工作日 / 休息日」Switch，`save_entry` 不再接收 `isRest`，`isRest` 改为后端按「正文 trim 为空且无未删除任务条目」派生（旧 `entries.is_rest` 列保留不读不写）；`check:rs` 44、`check:web` 31 测试全绿；WebView2 实测入口与开关消失、正文→非休息、清空正文→休息、仅任务→非休息、删任务→休息，`list_entries` 同值。同日再调布局：心情五档移到日期行右侧（与日期同行）并取消底衬背景；取消独立任务卡，任务列表与添加输入合并进正文卡、正文下方用 1px 分割线隔开（无任务时添加行无额外上边线）。`check:web` 31 测试与构建通过；WebView2 实测心情与日期同行靠右、背景透明，任务顺序为正文→分割线→任务列表→添加行，1000×600 今天与补写日无重叠、无横向溢出。同日完成 `npm run tauri build` 完整 release 编译（exe + MSI + NSIS）并验证 desktop 快捷方式指向的 release exe 上新布局生效。**2026-12-15 用户人工验收本轮 M2 界面通过。**同日完成 M3 周复盘本地块（详见 `docs/SPECS/SPEC-003-week-review.md`）：侧栏「本周」启用，周页可翻任意历史周（未来周不可进入，当前周标「本周尚未结束」）；① 本周做了什么留空态；② 本周动过的线 + 任务归线（两步点选/不归类/新建线）；③ 反复出现的词（本地 `jieba-rs` 0.12，`n*`/`v*` 词性 + 停用词，≥3 次/≥2 字/前 5）；④ 原文默认折叠、展开到每天显示正文+任务+心情，可选中正文片段挂到线。新增命令 `get_week` / `list_threads` / `create_thread` / `assign_task_thread` / `add_mention`；归线/挂线落 `thread_mentions`，删任务同步软删提及，线的次数与最近日期从提及派生。`Cargo.toml` 新增已批准的 `jieba-rs = "0.12"`；`check:rs` 58、`check:web` 36 测试全绿；WebView2 CDP 实测建线/归线/改线/不归类/原文挂线/翻周/仅任务与休息日徽标/空周隐藏词频/刷新持久化/1000×600 无溢出/明暗截图。下一步：M3 人工验收 → M4 AI（任务提取、周摘要、手动填摘要）；底部不加独立模块，记忆与 AI 内容并入后续需求实现；安装版验收等功能差不多后再做。

## 已完成

- 2026-11-21　PRD v0.2 / SPEC v0.2：8 项决定落地，Android 与同步移出本期。
- 2026-11-21　PRD v0.3 / SPEC v0.3：方向 A「纸」定稿，新增明暗主题（FR-10）。
- 2026-11-21　git 仓库建立（`main`），五个初始提交。
- 2026-11-21　`AGENTS.md`：文档地图、已定决定、目录约定、门禁命令、禁止事项。
- 2026-11-21　`ui/direction-{a,b,c}.html`：三个界面方向静态稿；A 的明暗入口做成「暗色」开关（与「今天休息」并排）。
- 2026-11-21　ego lite 链接修复（`active_version_dir` → 0.6.3.17）。浏览器任务改为优先用 ego lite（打开、点击、抓 DOM、截图）；不可用时用 Chrome DevTools 兜底。无头 Edge 在当前执行环境会静默退出，不再作为默认。
- 2026-11-21　ego lite 实测：点「暗色」开关换色、写 localStorage、900px 窗口无横向溢出；「今天休息」开关不影响主题。
- 2026-11-21　明暗两版截图与测量产物在 `.screenshots/a-{light,dark}.png`。
- 2026-11-21　第二轮方向 D/E/F 静态稿完成：D「Lumen」macOS 圆润、E「Broadsheet」瑞士报刊、F「Acid Forest」酸绿新粗野；三版都有明暗主题与四项交互。截图在 `.screenshots/{d,e,f}-*.png`。
- 2026-11-21　**方向 D「Lumen」选定。** PRD/SPEC 升到 v0.4；`ui/README.md` 的 token 清单从 A 换成 D；E/F 留档。
- 2026-11-22　Tauri 2 + Vue 3 + TS 骨架（npm）；窗口 1280×880、最小 900×600；capabilities 只开 `core:default`；移除模板的 opener 插件。
- 2026-11-22　Rust `ping` + 单元测试；前端 `src/api/ping.ts` 类型化封装；应用内顶栏显示 `pong` / 未连接。
- 2026-11-22　D token 与外壳：`src/styles/tokens.css` 两套变量；`App.vue` 顶栏/侧栏/卡片；明暗偏好存 `localStorage['tidelog-theme']`。
- 2026-11-22　门禁全绿：`check:web`（vue-tsc + 3 个 Vitest + vite build）、`check:rs`（fmt + clippy -D warnings + 1 个 Rust 测试）。浏览器预览 1280/900/390 无横向溢出；主题/休息/心情通过。
- 2026-11-22　截图：`.screenshots/app-light.png`、`app-dark.png`、`app-900.png`。
- 2026-11-22　真实窗口启动：默认 WebView2 数据目录（`%LOCALAPPDATA%`）在当前执行环境被拒（os error 5）；`WEBVIEW2_USER_DATA_FOLDER` 指向项目内 `.tmp/webview2-run` 后窗口启动，顶栏显示 **pong**。截图 `.screenshots/app-tauri.png`。
- 2026-11-22　用户确认第 1 轮结果正确（窗口、顶栏 pong、主题/休息/心情）；第 1 轮收尾。
- 2026-11-22　2a 数据层：`rusqlite` + `chrono`；迁移 `0001_init.sql` 建 meta / threads / entries / tasks / 提及 / summaries / conflict_copies；schemaVersion 存 meta。
- 2026-11-22　2a 逻辑日：`domain/logical_date.rs` 纯函数（04:00 边界、周一起点）+ 4 个边界测试；`get_logical_date` 返回 `{date, weekStart}`。
- 2026-11-22　2a 命令与前端：`get_entry` / `save_entry`；`src/api/entries.ts` 类型化封装；今天页读写正文/心情/计划/休息，正文失焦 800ms 自动保存，保存状态显示「保存中/已保存」。
- 2026-11-22　2a 真实窗口：CDP 在 WebView2 里输入正文、点「一般」，SQLite 落行（mood=3, seq=2, version/base_version 链接）；`Page.reload()` 后正文和心情从库恢复。测试库 `.tmp/data-2a`，截图 `.screenshots/app-round2.png`。
- 2026-11-22　SQLite 暂改 Windows 自带 `winsqlite3`（3.50.4）：本机 VS18 的 `vcvars64.bat` 坏了，`bundled` 的 cc 编译在 agent 进程树里起不了 `c1.dll`；`package.json` 的 `check:rs` / `smoke` 曾设置 `SQLITE3_LIB_DIR` / `SQLITE3_INCLUDE_DIR` 指向 `src-tauri/vendor/sqlite3`。（已回退，见下条。）
- 2026-11-22　环境恢复：用户从 DSH 删掉 Tidelog 工作区；对根目录执行 `icacls /reset` 清掉 DSH 的 capability ACE 与 `Everyone` deny，再执行 `icacls /setintegritylevel "(CI)(OI)Medium"`；Windows 把变化传给继承子项，抽查 `.git`、`node_modules`、`target`、build-script 均为 Medium。`cargo clean` 删旧 target（5.1 GiB）；`rusqlite` 切回 `bundled`，移除 `SQLITE3_*`。`check:rs` 8 个 Rust 测试、`check:web` 6 个前端测试全绿。
- 2026-11-22　2b 单实例：加 `tauri-plugin-single-instance` v2.5.5；第二次启动时回调 `unminimize` / `show` / `set_focus` 已有窗口，不再开第二个进程。
- 2026-11-22　2b 设置与主题：新增 `get_settings` / `set_settings`，主题存 `meta.theme`；首次启动把 `localStorage['tidelog-theme']` 搬进库并删除旧键，之后切换走 IPC。新增 `src/api/settings.ts` 与 `resolveInitialTheme` 测试。
- 2026-11-22　2b list/delete：`list_entries(from,to)` 返回 `EntryBrief[]`（日期、休息、是否有正文、任务数）；`delete_entry(date)` 软删除，重复删除幂等；同一天再次 `save_entry` 复用原行并清空 `deleted_at`。测试覆盖软删除后重写与区间过滤。
- 2026-11-22　2b 真实窗口：CDP 连 WebView2；首次启动 `data-theme=dark`、`get_settings.theme=dark`、旧 localStorage 键为空；点主题后 light 且库值 light；`Page.reload()` 后仍 light。第二次启动前后都只有 1 个 `tidelog.exe` 和 1 个页面。测试库 `.tmp/data-2b`。
- 2026-11-24　字体本地化：下载 Urbanist 可变 WOFF2 与 DM Mono 400/500 WOFF2（OFL 许可），移除 Google Fonts 链接；UI 改为 `Segoe UI` + `Microsoft YaHei UI`，Urbanist 只用于显示层；`nav-label`/`save-state`/`label`/`foot-hint`/`side-note` 等小字统一 12px，小字字重降到 500，去掉中文小字字距与 Windows 上的强制 antialiased。
- 2026-11-24　日期导航与补写：日期行加前一天/后一天、原生日期选择、回今天；过去日期显示「补写」、正文不显示占位、休息文案「这天休息」；未来日期不可选。自动保存改为日期快照，切换日期先 `await` 保存，保存失败不切换。
- 2026-11-24　补写/字体真实窗口：CDP 切到 2026-11-23，正文写入「补写测试内容」后立刻切回今天，昨天落库正确、今天仍为空；切回昨天内容还在；点「回今天」回到 2026-11-24。`document.fonts.check` 返回 Urbanist/DM Mono 已加载；900×600 的今天状态与补写状态都无横向溢出。截图 `.screenshots/app-font-date.png`、`app-font-date-900.png`、`app-font-date-past-900.png`。
- 2026-11-24　文档：PRD 升到 v0.5（FR-01 日期导航/补写、字体与 12px 小字基线），SPEC 升到 v0.8（日期快照、本地字体、测试项）；`AGENTS.md` 与 `ui/README.md` 同步。
- 2026-11-26　关窗保存与凌晨提示：`onCloseRequested` 拦截关窗，先保存当前日期快照，失败留在窗口；补 `core:window:allow-destroy`。0:00–4:00 页面保持逻辑日并提示“写入昨天”；04:00 只刷新 `todayKey`，不自动切当前 `dateKey`，后一天/回今天变为可用。真实窗口 WM_CLOSE 验证：输入后立即关窗，226ms 内落库，重开内容恢复；`check:web` 16 个测试与构建通过。
- 2026-11-28　配色去暖：浅色主题由暖米白改为中性纯白（`--content` / `--card` = `#ffffff`，标题栏 `#f5f5f7`，正文 `#1d1d1f`，边线改中性黑透明度）；暗色同步改中性灰黑（`#18181c` 系），`ui/README.md` token 表已同步。WebView2 CDP 实测两套色值、1280×880 无横向溢出、两主题布局盒一致；截图 `.screenshots/ui-neutral-{light,dark}.png`。`check:web` 16 个测试与构建通过。
- 2026-11-28　中文字体候选：下载 Noto Sans SC / HarmonyOS Sans SC / MiSans / OPPO Sans（许可文件在 `.tmp/font-compare/fonts/licenses/`），本地对比页 `.tmp/font-compare/index.html`（明暗切换，17px 正文 / 13.5px 界面 / 12px 小字 / 38px 标题四种规格）；Chrome 实测四套字体均加载并渲染出差异。**待用户选定后**再打包 WOFF2 进 `src/assets/fonts/` 并改 `--font-ui` / `--font-display` 回退栈。
- 2026-11-28　UI 审查（子代理，只读，未改代码）：无 P0。P1 四项——禁用「提取任务」按钮 50% 透明后白字对比约 2.29:1；休息日正文 `opacity 0.55` 浅色下对比约 3.79:1；900×600 时心情/计划因 1080px 视口断点塌成单栏；计划卡键盘焦点提示弱。P2 两项——保存失败原因只在悬停 title；原型阶段说明文案待收。是否实施待用户决定。
- 2026-11-28　审查修复（P1×4 + P2×2，已实施）：禁用按钮改中性底 + `--muted` 文字（不再整体 50% 透明，对比约 2.29→4.3:1）；休息日正文改 `--muted` 文字色（去掉 opacity 0.55）；心情/计划断点 1080→850px，900×600 实测双栏且任务卡顶边在首屏内；计划卡补与正文卡一致的 2px 焦点环；保存失败原因改为卡内常驻文案（顺带修 `errorMessage` 对 Rust `AppError {code,message}` 的解包，原先显示 `[object Object]`）；删掉页脚原型说明、任务空文案与按钮旁提示。真实窗口用「测试库目录临时禁写」触发保存失败→显示可读报错→恢复权限后再编辑自动重试成功。截图 `.screenshots/ui-fixes-{light,dark}.png`、`ui-900-after.png`、`ui-save-error.png`；`check:web` 16 个测试与构建通过。这批改动未提交，等确认。
- 2026-11-28　中文字体定稿：对比 10 款后选定 OPPO Sans 4.0（官方可变字体，wght 100–700）。按 OPPO 许可**原样打包** `.ttf`（22.7MB，未转格式、未修改），`src/assets/fonts/` 附 `OPPOSans4-LICENSE.txt`；左栏加署名「界面字体：OPPO Sans 4.0（OPPO）」（许可要求软件内署名）。字体栈：`Segoe UI → OPPO Sans 4.0 → 雅黑`，显示层 `Urbanist → OPPO Sans 4.0`，等宽 `DM Mono → OPPO Sans 4.0`；英文/数字不变。CDP 实测：`document.fonts.check` 通过；`CSS.getPlatformFontsForNode` 证明中文由 OPPO 渲染、拉丁仍为 Segoe UI / Urbanist / DM Mono；明暗截图与布局盒不变。文档同步：AGENTS 决定 14、`ui/README.md`、SPEC v0.9。改动未提交。
- 2026-11-28　日期数字改 OPPO：新增 `--font-date`（OPPO 优先），`.day h1` 不再用 Urbanist；CDP 实测「11 月 28 日」9 个字形全部为 `OPPO-Sans-4.0-SemiBold`，品牌名仍为 Urbanist。字重档位生效。另排查小字偏软：窗口 DPR=1（排除系统缩放）；OPPO Sans 4.0 无 TrueType 指令（无 `fpgm`/`cvt`/`hdmx`，仅 `prep`+`gasp`），微软雅黑有完整指令集——无 hinting 字体在 Windows 小字号下边缘偏软，属字体本身特性；可选缓解：WebView2 像素对齐参数、正文字重提至 450 左右、或接受现状（待定）。
- 2026-11-28　字体锐度实验与定稿：A 方案两项 WebView2 渲染参数（`--disable-font-subpixel-positioning`、`--font-render-hinting=full`）实测**无效**——2x 截图与基线逐字节相同（md5 一致）；B 方案全局默认字重 400→450 **有效并已采用**（`body { font-weight: 450 }`，标签 500、标题/按钮 600 不变）。对比图 `.screenshots/sharp/compare.html`（400 vs 450）。
- 2026-11-28　第 3 轮数据层：迁移 `0002_plan_items`（`plan_items` / `plan_days`）；`db/plan.rs` 实现每日初始化（旧 `entries.plan` 文本按行迁移；逻辑今天从昨天复制未完成项，`carried=1`；`plan_days` 只种一次）、增删改与校验（1..=140 字）；新增 4 个命令并注册；9 个单元测试（删光不重种、完成项不继承、过去日期不继承、旧文本迁移等）。SPEC-002 定稿（含字号补偿），SPEC-001 升 v0.10，PRD 升 v0.6（计划语义、R-2 改写、休息文案）。
- 2026-11-28　第 3 轮前端：`src/api/plan.ts` + 4 个 mock 测试；手写 `components/DatePicker.vue`（268px 月历、未来禁用、方向键 / PageUp / Esc、点外关闭、焦点归还）；App 重构（计划待办列表、工作日 / 休息日、`--font-date`、无底衬图标按钮、删除任务区 / 提取入口 / 数据卡并按许可把字体署名移到侧栏底部、计划 7 栏 + 心情 5 栏）；tokens 增加 15 / 16.5 字号与双层卡片投影；`body` 默认字重 450。保留用户自行移除的顶栏 Rust 通道 / 仅本机芯片。
- 2026-11-28　第 3 轮验收（WebView2 CDP）：新增（回车 / 加号）两条 → 强调色 16px；勾选 → muted 删除线并落库；删除 → 软删除；刷新后状态保持。准备「昨天两条、完成一条」后重启：今天只出现未完成项，`carried=true`、正文色；刷新不重复。月历：11 月标题、29/30 禁选、下月禁用、方向键移到 27、选中切到补写日并显示昨日 2 项、Esc 关闭且焦点回到触发器。900×600：计划 / 心情并排、无横向溢出；修掉心情按钮换行（`nowrap`）；计划行 hover 底色 3% ink。截图 `.screenshots/r3-{light,dark,inherited,900b}.png`。
- 2026-11-28　第 3 轮补丁（用户 10 项微调）：去掉 OPPO 署名（用户确认）；移除应用内顶栏，明暗入「设置 → 外观」（最小设置页）；侧栏折叠 64px 图标栏（localStorage）；最小窗口 1000×600、删除窄屏字号缩小/堆叠断点；心情改自绘单色表情（选中强调色）；补写徽标移到正文卡头、回今天改图标；正文整宽下划线并抬高；正文/计划标题点击聚焦；计划提示去掉「回车确认」、回车保持焦点连续录入（修了提交时禁用输入导致失焦）。CDP 实测：折叠宽度 64 且刷新保持、设置页切换主题并持久、表情 5 个且选中变蓝、标题点击聚焦成立、回车连加两条不失焦、补写徽标与返回图标正确、1000×600 双栏无溢出（心情药丸 40px）。截图 `.screenshots/r3-{collapsed,settings,dark2,light3,backfill,1000}.png`。
- 2026-11-29　心情图标换 Tabler：五档由手绘 SVG 改为本地内嵌的 Tabler Icons `mood-sad-2` / `mood-sad` / `mood-empty` / `mood-smile` / `mood-happy`（MIT，许可证 `src/assets/icons/tabler-icons-LICENSE.txt`），新增 `src/components/MoodFace.vue`；保持 26px / 1.6px、文字 `aria-label` / `title`，不新增 npm 依赖。`check:web` 20 个测试与构建通过；浏览器实测 5 个 SVG 均为 26×26、1.6px，前两档靠闭眼/睁眼区分。
- 2026-11-29　正文卡分隔线：从 `.entry-field` 底部移到 `.entry-head` 下方（整宽），输入区不再画线；浏览器实测卡头 `border-bottom` 在输入区上方、`.entry-field` 的 border 为 0，正文宽度与卡片高度未变。`check:web` 20 个测试与构建通过。
- 2026-11-29　主题三态：设置页由暗色开关改为「跟随系统 / 浅色 / 暗色」分段控件；默认 `system`，`prefers-color-scheme` 变化实时应用，选浅色/暗色后固定。`meta.theme` 增加 `system`（Rust 校验同步），旧 localStorage 仍按浅/暗迁移。浏览器实测：系统切浅色/暗色时 `data-theme` 跟随；选浅色后系统切暗色不跟随；切回跟随系统立即恢复。`check:rs` 21、`check:web` 20 测试通过。
- 2026-12-03　托盘与开机自启动：`tauri` 开启 `tray-icon` feature；托盘菜单「显示 Tidelog / 退出 Tidelog」，左键显示主窗口；关闭主窗口默认隐藏到托盘、不退出进程，也可在设置里改为退出；托盘退出发 `tray-exit-requested`，前端 `flushSave()` 成功后 `quit_app`。设置页「启动与托盘」拆成两个独立控件：开机自启动开关、关闭主窗口时二选一（隐藏到托盘 / 退出应用，存 `meta.closeAction`，默认 tray）。开机自启动写/删当前用户 `HKCU\...\Run` 的 `Tidelog` 值，内容为 `"exe" --hidden`；主窗口配置 `visible:false`，`--hidden` 启动时隐藏到托盘，正常启动异步显示。实测：tray 关闭进程存活、主窗口隐藏、便签出现；exit 关闭进程退出；UIA 找到托盘 Tidelog 图标；Run 键写删；托盘退出事件后进程退出。`check:rs` 34、`check:web` 29。未提交。
- 2026-12-03　计划跨未记录日继承：`meta.lastPlanDay` 记录最近一次在当天实际初始化的计划日；今天首次初始化从它复制未完成项，没打开应用的日子不建 `plan_days`、不建计划行，日状态保持「未记录」；某天实际打开但计划为空/删空则次日不再回溯；过去日期补看不更新。新增 3 个 Rust 测试（跨空日继承、删空阻断、补看不改继承源），`check:rs` 33 全绿。存量真实库先备份到 `tidelog.sqlite3.bak-20261203-plan-repair`，再把 12 月 1 日 2 条未完成项补入 12 月 3 日（`carried=1`，`source_date=2026-12-01`，`lastPlanDay=2026-12-03`），`PRAGMA integrity_check=ok`。未提交。
- 2026-11-30　任务便签 FR-11：新窗口 `sticky`（`always_on_top`、`skip_taskbar`、无边框透明），**只在主窗口最小化/不可见时创建**，主窗口 `Resized` / `Focused` 触发 `sync_visibility`，恢复即销毁标签、开关保持开启；启动时主窗口可见所以不显示；托盘入口未做。默认右侧距顶 96px；支持左/右/上三边吸附（下边不触发），左右竖条 28×96、顶部横条 96×28（只显示 Urbanist 13px 的 TideLog，无图标/拖点），展开 320×400 卡片；悬停展开，靠支持边移开 650ms 自动收起，拖到中间保持展开；头部只有打开主窗口按钮，无收起/关闭；设置页「任务便签」一个开关；`meta.stickyNote` / `meta.stickyEdge` / `meta.stickyTop` / `meta.stickyLeft`；新增 `capabilities/sticky.json`；窗口命令全 async，修掉同步命令在主窗口创建窗口的自锁。复用今日计划，勾选双向同步（`plan-updated`）；主题跟主窗口（`theme-changed`）；4:00 自动重载。WebView2 CDP + 真鼠标实测：启动不显示、最小化出现收起标签、恢复/从标签打开主窗口即销毁、右/左/上吸附、顶部横条、下边不自动收、Win+D 后标签可见、两向勾选、拖动记忆、再次最小化恢复位置、关主窗口进程退出。`check:rs` 30、`check:web` 25 全绿。未提交。
- 2026-12-15　M2 任务条目与今天页布局：新增 `domain/text.rs`（UTF-16 码元偏移切片、子串定位取首次出现、精确切片校验）、`db/tasks.rs`、`commands/tasks.rs`，注册 `accept_task` / `create_manual_task` / `delete_task`；`save_entry` 事务内重校验当天 `source='ai'` 条目，失配置 `stale=1` 保留不删，手动条目不过校验。前端 `src/api/tasks.ts` 与今天页任务卡：手动输入（回车保持焦点）、正文选区建任务（无选区禁用）、软删除、空记录日首次加任务自动建 entry（仅任务日）、stale 标「原文已修改」。布局：取消常驻「已保存」，心情五档移入正文卡头部右上；任务卡在正文卡下方、计划卡下移，两卡铺满整行；计划/任务条目 7px 间隔，分隔线在盒间空隙中央（上下各 3px），纵向内边距 6px；修 `pickMood` / `toggleRest` 未标脏导致不落库。`check:rs` 43、`check:web` 32 测试全绿；WebView2 实测布局同宽 962px、选区建任务含 emoji、手动任务回车、仅任务日、AI 条目 stale 标签、删除不改正文、心情/休息入库、1000×600 无横向溢出；截图 `.screenshots/m2-today-dark.png`。未提交。
- 2026-12-15　取消选区建任务与手动休息开关：前端删掉 `selectedBodyText` / `selectionchange` 监听 / 任务卡「将选中文字建为任务」按钮与样式 / `src/api/tasks.ts` 的 `acceptTask` 封装（Rust `accept_task` 命令与测试保留给 M4）；删掉日期行「工作日 / 休息日」Switch、`toggleRest`、`isRest` 状态与 `.body.rest` 样式。后端 `save_entry` 去掉 `isRest` 入参，`EntryWithTasks.isRest` 与 `EntryBrief.isRest` 改为派生：正文 trim 为空且无未删除任务条目即为休息日；`entries.is_rest` 旧列保留不读不写。`check:rs` 44、`check:web` 31 测试全绿；WebView2 CDP 实测：页面无 Switch / 选区按钮 / 相关文案，输入正文 `isRest=false`，清空正文 `isRest=true`，仅手动任务 `isRest=false`，删除任务 `isRest=true`，`list_entries` 同步，手动任务回车与焦点保持正常，无横向溢出；截图 `.screenshots/r5-today.png`。PRD v0.14、SPEC v0.20、AGENTS 决定 20/23/24 已同步。未提交。
- 2026-12-15　今天页布局再调：心情五档从正文卡头部移到日期行右侧（与日期同行）并去掉 `.mood` 的底衬背景与内边距（改名为 `.day-mood`）；删除独立任务卡（`.task-card`），任务列表、添加输入与错误提示并入 `.entry` 正文卡、正文下方用 `.entry-divider` 1px 分割线隔开；任务添加行仅在列表非空时画上边线（`.task-add.with-items`）；`.stack` 只剩计划卡。`check:web` 31 测试与构建通过；WebView2 CDP 实测：心情父节点为日期行、右边距 0、背景透明、与日期不重叠，任务顺序正文→分割线→任务列表→添加行，空任务时添加行上边线 0px，1000×600 今天与补写日无重叠无横向溢出；截图 `.screenshots/r6-{light,dark,1000,light-empty}.png`。PRD v0.15、SPEC v0.21、AGENTS 决定 23、PROGRESS 已同步。
- 2026-12-15　M3 周复盘本地块（SPEC-003）：新增 `docs/SPECS/SPEC-003-week-review.md`；`Cargo.toml` 加已批准的 `jieba-rs = "0.12"`；新增 `domain/word_freq.rs`、`db/threads.rs`、`db/week.rs`、`commands/threads.rs`、`commands/week.rs` 并注册 `get_week` / `list_threads` / `create_thread` / `assign_task_thread` / `add_mention`；`delete_task` 同步软删任务提及。词频实现偏差：实测 jieba-rs 把「拖延/熬夜/开会」标成动词 v、「实验」标成 vn，严格只取 `n*` 会漏 PRD 例子，故放宽为 `n*`/`v*` + 停用词，已回写 SPEC-001/003 与 AGENTS。前端新增 `src/api/week.ts`、`src/api/threads.ts` 与 mock 测试、`src/components/WeekView.vue`，`App.vue` 侧栏启用「本周」并在进入前 `flushSave()`。`check:rs` 58、`check:web` 36 测试全绿；WebView2 CDP 实测：当前周标题/「本周尚未结束」/①占位/②归线列 3 条任务、新建线（事件/问题）、归线→改线→不归类→再归两条（线统计实时变化）、原文展开 3 天（周一/周二/今天休息日）、选中「拖延」挂到线（线统计 +1 且幂等）、翻到 12/7 周（无徽标、7 天日状态含仅任务与休息日、反复词 文献 3 次）、再翻空周（无「反复出现的词」卡、7 天全休息）、刷新后归线/挂线/统计保持、1000×600 无横向溢出（归线两列 306px）；截图 `.screenshots/m3-week-{current-collapsed,current-expanded,current-mention,previous,previous-tasks-only,1000,dark}.png`。PRD v0.16、SPEC-001 v0.22、AGENTS 决定 26、PROGRESS 已同步。未提交。

- 2026-12-19　SPEC-004：保留正文编辑区和补写日期，保存失败不离页；按日隔离计划草稿与延迟结果，整日读取成功才切换，失败可重试。周复盘长线名换行，原文挂线跟随选区；更新两处输入提示，恢复新建线键盘焦点。`npm run check:web` 36 项、`npm run check:rs` 58 项通过。另用 `npm run dev` 打开 `/tests/frontend-polish.html`，标题 `PASS` 表示记录失败路径回归通过（不计入上述 36 项）。ego lite 模拟数据检查 1000×600、1280×880 两列、明暗焦点、七天长文选区、取消与挂线失败重试，截图 `.screenshots/polish-*.png`。本轮未运行真实桌面窗口，未验证真实数据持久化。

## 下一步（M4 人工验收 → M5）

1. 现有功能（第 3 轮、任务便签、托盘与自启动、计划继承）与 M2 任务条目/今天页布局已于 2026-12-15 人工验收通过；M3 周复盘本地块（含阅读优先改版）已于 2026-12-20 人工验收通过。
2. 底部不加独立模块（用户 2026-12-15 决定）：记忆与 AI 内容放入后续需求实现里（如 M4 AI 任务提取与周摘要等）。
3. M4 已实现（2026-12-21，SPEC-005 v0.2 / SPEC-006 v0.2）：AI 任务提取（`extract_tasks` + 今天页「提取任务」候选/收下/忽略/取消/`accept_task`）、周摘要（`generate_week` / `update_summary` / `save_manual_summary` / `get_summary` / `list_summaries`，周页「本周做了什么」区含版本切换与手动填写）、AI 配置与密钥（A2：DPAPI 包 master key + AES-256-GCM 密文文件 `ai_key.key` / `ai_key.dat`，不走 Windows 凭据管理器）、黑名单词整条丢弃。待人工验收与真实密钥联调。
4. M5 第一部分「主题」页已实现（2026-12-25，SPEC-007 v0.1，用户对齐：仅事件线可归档且可取消、历史周复盘保留归档/休眠提及、撤销合并在目标详情顶部、本轮只做主题页）；待人工验收与真实窗口验证。下一轮：M5 剩余月度/年度复盘、M6 导出与每日快照。
5. 安装版验收（MSI/NSIS、`--hidden` 启动）等功能彻底稳定之后再统一做（用户 2026-12-20 决定）。
6. M7 局域网同步已实现（2026-12-25，SPEC-008 v0.2，用户已拍板 §10 与依赖）：待真实双机/真窗口人工验收（Windows 防火墙、mDNS 被拦时改手动地址）。Android 端见 SPEC-009（用户已确认移动端不打包 OPPO Sans、只做同步发起方；F3 今天页范围待确认），尚未开工。

当前环境重启用（Git Bash）：
```
WEBVIEW2_USER_DATA_FOLDER="$PWD/.tmp/webview2-run" TIDELOG_DATA_DIR="$PWD/.tmp/data" npm run smoke
```
正常桌面终端可以先直接 `npm run smoke`；默认 AppData 数据目录被拒时再加 `WEBVIEW2_USER_DATA_FOLDER`。测试库用 `TIDELOG_DATA_DIR`，不要指向真实数据。Rust 侧现在用 `bundled`，当前 agent shell 不会自动加载 VS18；跑 `smoke` / `check:rs` 前先按 `AGENTS.md`「工具与环境」手动设 MSVC `PATH/INCLUDE/LIB`，或从 x64 Native Tools 命令提示符运行。

## 已知缺口（按会痛的程度排）

| 缺口 | 说明 |
|---|---|
| WebView2 数据目录 | 当前执行环境默认 `%LOCALAPPDATA%` 路径被拒（os error 5）；启动时设 `WEBVIEW2_USER_DATA_FOLDER` 到项目内 `.tmp/webview2-run` |
| VS 开发者环境 | 本机 VS18 BuildTools 的 `vcvars64.bat` 仍有报错；当前 agent shell 不自动加载 VS 环境。跑 `cargo` / `check:rs` / `smoke` 前需手动设 MSVC `PATH/INCLUDE/LIB`（MSVC `14.51.36231` + Windows SDK `10.0.26100.0`），或从 x64 Native Tools 命令提示符运行。`bundled` 已在该环境编过，12 个 Rust 测试通过 |
| 2b 未覆盖项 | 主题只验证 `data-theme` 与库值，未目视配色；单实例只验证进程/页面数，未目视“窗口被唤到前台”；`list_entries` / `delete_entry` 没有 UI，只有 Rust 与 API 单测 |
| 补写未覆盖项 | 日期导航已 CDP 验证；原生日期选择器的弹出层没有点开过，只验证了 input 的 `max` 和前后一天 |
| 凌晨提示未实测 | 0:00–4:00 的提示没有改系统时钟做真实时间验证；代码里按本地小时 `< 4` 显示。关窗保存失败路径也未模拟（需要故意让数据库写入失败） |
| D 的红黄绿标题栏未做 | 第 1 轮保留 Tauri 原生标题栏 + 应用内顶栏；自绘标题栏需要额外窗口权限，后续再评估 |
| 线/设置页未做 | 侧栏「主题」已于 2026-12-25 启用（主题页）；设置页外观/启动与托盘/AI 地址模型密钥已做，日边界与设备名留后续。月度/年度复盘仍待后续轮次 |
| 主题页未真机验收 | M5 主题页只做了浏览器 mock、1000×600 明暗截图与 `check:rs` / `check:web`；未在 Tauri 真实窗口/隔离库验收，人工视觉验收待做 |
| 周复盘 AI 真实调用未联调 | M4 已实现周摘要全链路与手动填写；`propose_links` / 线合并提议未做；真实 AI 调用需用户提供 `baseUrl` / `model` / 密钥后人工联调 |
| 任务条目 AI 真实调用未联调 | M4 已实现 `extract_tasks` 与今天页「提取任务」候选态（收下/忽略/取消）；真实 AI 调用未联调；`stale` 在测试中验证 |
| mock 测试范围 | 前端用 `vi.mock` 测 `src/api/entries.ts` 与 `settings.ts` 的命令名和参数；完整 Tauri `mockIPC` 未加；entries 与 settings 已在 WebView2 CDP 端到端验，`list_entries` / `delete_entry` 仍只有单测 |
| 打包未验证 | MSI/NSIS 生成、WebView2 依赖检测都还没跑过；按用户 2026-12-20 决定，等功能彻底稳定之后再统一验证 |
| 密钥读写未验证 | A2 加密文件单测覆盖 DPAPI + AES-256-GCM 往返/无明文/轮换/损坏；尚未在真实设置页填密钥并重启验证，也未做跨用户解密失败路径实测 |
| 快照策略未定实现 | 触发时机（启动时判断）、7 份轮转、写失败是否阻塞启动 |
| 任务便签未覆盖项 | 4:00 自动重载只写了定时器，未改系统时钟实测；多显示器/DPI 未测；透明窗口圆角只按 100% 缩放看过。便签明确不做贴桌面层/托盘常驻，也不画投影；托盘入口未做，当前只在最小化/主窗口不可见时显示。 |
| 未记录日尚无界面 | 计划继承已跨过未记录日，但周视图未做；「未记录日」目前只是没有 `entries` / `plan_days` 行的数据状态，还没有界面标记或统计。 |
| 托盘/自启动未覆盖项 | 托盘菜单的「显示/退出」只通过等价事件与托盘图标存在性验证，没有逐项用鼠标点菜单；开机自启动写的是当前用户 Run 键，安装包升级后的路径变更未测；`--hidden` 启动要在新 release 包上再验一次。 |
| pnpm 坏了 | `corepack prepare pnpm@latest --activate` 可修；当前用 npm，不影响 |

行数不作为验收判据（用户 2026-11-22 明确）；优先逻辑正确与教学性。
