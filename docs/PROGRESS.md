# 进度

给下一轮接手的人看：现在在哪、下一步做什么、哪些是已知缺口。
每次收尾改这个文件，比在对话里留交代可靠。

## 当前阶段

第 1 轮已通过（2026-11-22）：Tauri 窗口、`ping=pong`、主题/休息/心情都已确认；三条门禁全绿。数据尚未落盘。下一步是第 2 轮：逻辑日 + entries 读写。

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

## 下一步（第 2 轮：逻辑日 + entries 读写）

范围（M1 前半，只做今天页能真实保存）：

1. `rusqlite`（bundled）+ `src-tauri/migrations/0001_init.sql`：`meta` + `entries`；迁移版本存 `meta`。
2. `domain/` 逻辑日：04:00 边界、周起点周一，纯函数 + `cargo test`。
3. 命令：`get_entry(date)` / `save_entry(entry)`；`src/api/entries.ts` 类型化封装。
4. 今天页接库：正文/心情/计划/休息读写；正文失焦 800ms 自动保存；启动按逻辑日加载。
5. 主题偏好从 `localStorage` 迁到 `meta.theme`（`get_settings` / `set_settings`）。
6. 测试：逻辑日边界、entries 读写；门禁 + 人工 smoke（关掉重开内容还在）。

不做：任务提取、周复盘、AI、导出。单实例（`tauri-plugin-single-instance`）可以放到 2b，避免这一轮再超 diff。

要新增 `rusqlite` 和 `chrono`（SPEC 已选型）；按约定，等你点头再动 `Cargo.toml`。第 2 轮目标 ≤500 行（SQL 与测试算在内），超了拆 2a/2b。

当前环境重启用（Git Bash）：
```
WEBVIEW2_USER_DATA_FOLDER="$PWD/.tmp/webview2-run" npm run smoke
```
正常桌面终端可以先直接 `npm run smoke`；默认 AppData 数据目录被拒时再加这个变量。

## 已知缺口（按会痛的程度排）

| 缺口 | 说明 |
|---|---|
| WebView2 数据目录 | 当前执行环境默认 `%LOCALAPPDATA%` 路径被拒（os error 5）；启动时设 `WEBVIEW2_USER_DATA_FOLDER` 到项目内 `.tmp/webview2-run` |
| D 的红黄绿标题栏未做 | 第 1 轮保留 Tauri 原生标题栏 + 应用内顶栏；自绘标题栏需要额外窗口权限，后续再评估 |
| 数据尚未落盘 | 第 1 轮只有外壳；正文、心情、计划、任务刷新即丢，第 2 轮接 SQLite |
| 逻辑日未接 | 当前日期用系统日历日；04:00 边界的逻辑日随第 2 轮 M1 做 |
| 本周/线/设置未做 | 三个导航项暂时禁用；周复盘与线/设置按后续轮次 |
| AI 提取未接 | 「提取任务」按钮禁用；第 2 轮做条目，AI 在第 4 轮 |
| 字体未本地打包 | `index.html` 引 Google Fonts；离线回退系统字体，后续可打包 Urbanist / DM Mono |
| 无 mock IPC 测试 | 第 1 轮只验证「起得来」；`mockIPC` 测试随第 2 轮的 entries 命令一起建 |
| 打包未验证 | MSI/NSIS 生成、WebView2 依赖检测都还没跑过，排在第 5 轮 |
| 密钥读写未验证 | `keyring` 在 Windows 凭据管理器里的写入/读取、以及无凭据时的降级路径 |
| 快照策略未定实现 | 触发时机（启动时判断）、7 份轮转、写失败是否阻塞启动 |
| 主题偏好暂存位置 | 骨架轮存 `localStorage`；M1 建库后迁到 `meta.theme`，走 `get_settings` / `set_settings` |
| 第 1 轮 diff 超预算 | 新增源码/配置 1127 行（`App.vue` 770 + `tokens.css` 89 + 其余 268），另文档 +224；不含 lockfile 6424 行与图标。2026-11-22 用户确认结果正确，按接受处理；后续要压可单独做 |
| pnpm 坏了 | `corepack prepare pnpm@latest --activate` 可修；当前用 npm，不影响 |
