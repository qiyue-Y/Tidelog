# 进度

给下一轮接手的人看：现在在哪、下一步做什么、哪些是已知缺口。
每次收尾改这个文件，比在对话里留交代可靠。

## 当前阶段

第 2 轮 2b 及补写/字体收尾完成（2026-11-24）：单实例、主题入 `meta.theme`、`list_entries` / `delete_entry` 软删除；今天页支持补写过去日期；自动保存改为日期快照；UI 字体本地化、小字最小 12px。`check:rs` 12 个测试、`check:web` 16 个测试全绿。WebView2 CDP 验过主题持久化、补写不串日、字体加载和 900×600 无横向溢出；2026-11-26 补关窗保存与凌晨提示：正常关窗先保存，失败不关窗；0:00–4:00 页面保持逻辑日并提示写入昨天，04:00 只刷新今天锚点、不自动切当前日期；真实窗口用 WM_CLOSE 验证过最新输入在退出前落库、重开恢复。M1 的“连续三天/03:59–04:00”验收还没做。2026-11-28 配色去暖改中性（明暗两套）；中文已定稿 OPPO Sans 4.0（官方可变字体，原样 TTF 打包，左栏署名），西文/数字保持 Segoe UI / Urbanist / DM Mono。下一步 M2：任务条目（手动新增、子串校验、stale）。下一步 M2：任务条目（手动新增、子串校验、stale）。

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

## 下一步（M1 人工验收 → M2 任务条目）

1. M1 收尾判据：连续记三天，关掉重开都在；03:59/04:00 边界不串日。
2. 真实窗口可再目视确认：补写日期、字体配色、单实例聚焦。
3. M2：任务条目（手动新增、子串校验、stale）。任务提取/AI、周复盘、导出仍不做。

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
| 本周/线/设置未做 | 三个导航项暂时禁用；周复盘与线/设置按后续轮次 |
| 任务条目未接 | `tasks` 表已建，命令与 UI 未做；M2 先做手动任务与子串校验，AI 提取 M4 |
| mock 测试范围 | 前端用 `vi.mock` 测 `src/api/entries.ts` 与 `settings.ts` 的命令名和参数；完整 Tauri `mockIPC` 未加；entries 与 settings 已在 WebView2 CDP 端到端验，`list_entries` / `delete_entry` 仍只有单测 |
| 打包未验证 | MSI/NSIS 生成、WebView2 依赖检测都还没跑过，排在第 5 轮 |
| 密钥读写未验证 | `keyring` 在 Windows 凭据管理器里的写入/读取、以及无凭据时的降级路径 |
| 快照策略未定实现 | 触发时机（启动时判断）、7 份轮转、写失败是否阻塞启动 |
| pnpm 坏了 | `corepack prepare pnpm@latest --activate` 可修；当前用 npm，不影响 |

行数不作为验收判据（用户 2026-11-22 明确）；优先逻辑正确与教学性。
