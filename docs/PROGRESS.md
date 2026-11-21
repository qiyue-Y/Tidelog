# 进度

给下一轮接手的人看：现在在哪、下一步做什么、哪些是已知缺口。
每次收尾改这个文件，比在对话里留交代可靠。

## 当前阶段

第 0 轮已完成：文档对齐、仓库、约定、界面方向。**尚未建工程，没有一行应用代码。**

## 已完成

- 2026-11-21　PRD v0.2 / SPEC v0.2：8 项决定落地，Android 与同步移出本期。
- 2026-11-21　git 仓库建立（`main`），四个初始提交。
- 2026-11-21　`AGENTS.md`：文档地图、9 条已定决定、目录约定、门禁命令、禁止事项。
- 2026-11-21　`ui/direction-{a,b,c}.html`：三个界面方向静态稿（同内容、只换视觉语言）。

## 下一步（第 1 轮，未开始）

等一件事：**界面方向选定**（A/B/C 或混合）。

选定后第 1 轮的范围（一圈可验证的闭环）：

1. `npm create tauri-app` 起骨架（Vue + TS），Windows 目标，包管理用 npm（pnpm 的全局 shim 当前是坏的）。
2. Rust 侧：`lib.rs` 装配 + 一条 `ping` 命令，`capabilities/default.json` 只开 `core:default`。
3. 前端：`src/api/` 的类型化 `invoke` 封装 + 今天页骨架（能发一次 ping 并显示返回）。
4. 门禁脚本：`npm run check:rs` / `check:web` / `smoke` 三条，写进 `package.json`。
5. token 落地：`src/styles/tokens.css` 按选定方向写变量。
6. 验证：`cargo clippy -D warnings`、`vue-tsc`、`vite build` 全绿；`tauri dev` 起窗口由人点一次。

通过判据：窗口能起、ping 往返一次、三条门禁全绿、`git diff --stat` ≤500 行。

## 已知缺口（按会痛的程度排）

| 缺口 | 说明 |
|---|---|
| 无 mock IPC 测试 | 第 1 轮只验证「起得来」；`mockIPC` 测试随第 2 轮的 entries 命令一起建 |
| 打包未验证 | MSI/NSIS 生成、WebView2 依赖检测都还没跑过，排在第 5 轮 |
| 密钥读写未验证 | `keyring` 在 Windows 凭据管理器里的写入/读取、以及无凭据时的降级路径 |
| 快照策略未定实现 | 触发时机（启动时判断）、7 份轮转、写失败是否阻塞启动 |
| pnpm 坏了 | `corepack prepare pnpm@latest --activate` 可修；当前用 npm，不影响 |
