# 进度

给下一轮接手的人看：现在在哪、下一步做什么、哪些是已知缺口。
每次收尾改这个文件，比在对话里留交代可靠。

## 当前阶段

第 2 轮 2a 完成（2026-11-22）：SQLite（`rusqlite bundled`）+ 迁移 0001、逻辑日、`get_logical_date` / `get_entry` / `save_entry`、今天页自动保存。真实窗口已用 CDP 写入正文和心情，刷新后从 SQLite 恢复；`check:rs` 8 个测试、`check:web` 6 个测试全绿。2026-11-22 已清掉 DSH 留在工作区的 ACL/Low 标签，SQLite 从 `winsqlite3` 回退到 `bundled`。下一步 2b：单实例、主题偏好迁 `meta`、list/delete entries。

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

## 下一步（第 2 轮 2b：M1 收尾）

1. 单实例：加 `tauri-plugin-single-instance`（S-4 已定），后启动的进程唤醒前一个。
2. 主题偏好从 `localStorage['tidelog-theme']` 迁到 `meta.theme`，走 `get_settings` / `set_settings`；首次启动把已有 localStorage 值搬过去。
3. `list_entries(from,to)` 与 `delete_entry(date)`：周视图要用，删除走软删除 `deleted_at`。
4. 测试：设置读写、软删除、单实例（可人工）；`check:rs` / `check:web` 保持绿。
5. M1 收尾判据：连续记三天，关掉重开都在；03:59/04:00 边界不串日。

之后是 M2：任务条目（手动新增、子串校验、stale）。任务提取/AI、周复盘、导出仍不做。

当前环境重启用（Git Bash）：
```
WEBVIEW2_USER_DATA_FOLDER="$PWD/.tmp/webview2-run" TIDELOG_DATA_DIR="$PWD/.tmp/data" npm run smoke
```
正常桌面终端可以先直接 `npm run smoke`；默认 AppData 数据目录被拒时再加 `WEBVIEW2_USER_DATA_FOLDER`。测试库用 `TIDELOG_DATA_DIR`，不要指向真实数据。Rust 侧现在用 `bundled`，当前 agent shell 不会自动加载 VS18；跑 `smoke` / `check:rs` 前先按 `AGENTS.md`「工具与环境」手动设 MSVC `PATH/INCLUDE/LIB`，或从 x64 Native Tools 命令提示符运行。

## 已知缺口（按会痛的程度排）

| 缺口 | 说明 |
|---|---|
| WebView2 数据目录 | 当前执行环境默认 `%LOCALAPPDATA%` 路径被拒（os error 5）；启动时设 `WEBVIEW2_USER_DATA_FOLDER` 到项目内 `.tmp/webview2-run` |
| VS 开发者环境 | 本机 VS18 BuildTools 的 `vcvars64.bat` 仍有报错；当前 agent shell 不自动加载 VS 环境。跑 `cargo` / `check:rs` / `smoke` 前需手动设 MSVC `PATH/INCLUDE/LIB`（MSVC `14.51.36231` + Windows SDK `10.0.26100.0`），或从 x64 Native Tools 命令提示符运行。`bundled` 已在该环境编过，8 个 Rust 测试通过 |
| 单实例未接 | S-4 已定，2b 加 `tauri-plugin-single-instance` |
| D 的红黄绿标题栏未做 | 第 1 轮保留 Tauri 原生标题栏 + 应用内顶栏；自绘标题栏需要额外窗口权限，后续再评估 |
| 主题偏好暂存位置 | 现在存 `localStorage['tidelog-theme']`；2b 迁到 `meta.theme`，走 `get_settings` / `set_settings` |
| 本周/线/设置未做 | 三个导航项暂时禁用；周复盘与线/设置按后续轮次 |
| 任务条目未接 | `tasks` 表已建，命令与 UI 未做；M2 先做手动任务与子串校验，AI 提取 M4 |
| 字体未本地打包 | `index.html` 引 Google Fonts；离线回退系统字体，后续可打包 Urbanist / DM Mono |
| mock 测试范围 | 前端用 `vi.mock` 测 `src/api/entries.ts` 的命令名与 camelCase 参数；完整 Tauri `mockIPC` 未加；真实 IPC 已用 WebView2 CDP 端到端验 |
| 打包未验证 | MSI/NSIS 生成、WebView2 依赖检测都还没跑过，排在第 5 轮 |
| 密钥读写未验证 | `keyring` 在 Windows 凭据管理器里的写入/读取、以及无凭据时的降级路径 |
| 快照策略未定实现 | 触发时机（启动时判断）、7 份轮转、写失败是否阻塞启动 |
| pnpm 坏了 | `corepack prepare pnpm@latest --activate` 可修；当前用 npm，不影响 |

行数不作为验收判据（用户 2026-11-22 明确）；优先逻辑正确与教学性。
