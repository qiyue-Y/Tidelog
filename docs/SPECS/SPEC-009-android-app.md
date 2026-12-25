# SPEC-009 Android 端（M8）

| 项 | 值 |
|---|---|
| 状态 | 草案 v0.1（2026-12-25；F1、F2 已拍板，F3 待确认） |
| 版本 | 0.2 |
| 日期 | 2026-12-25 |
| 关联 | `PRD.html` v0.21（Android 推迟项、FR-08）、`SPEC-001` v0.23 §1.2 / §5.1、`SPEC-008` |
| 平台 | Android（Tauri 2 mobile + Vue 3 + Rust） |

本文定义 Windows 桌面端之外的 Android 客户端。与桌面共用同一仓库的 Vue 3 前端与 Rust 后端（同一套 SQLite 结构、逻辑日与 SPEC-008 的同步合并模块），不做 Kotlin 原生重写。移动端只做「短输入」：今天页写正文与心情；「看本周」：只读周复盘；不调用 AI、不编辑任务/计划/主题。PRD 是产品行为的唯一事实源；本文与 PRD 冲突以 PRD 为准并回改本文。同步协议与合并规则以 `SPEC-008` 为准，本文只写移动端的差异与实现。

## 1. 范围与决定

| # | 决定 |
|---|---|
| D1 | 技术路线：Tauri 2 Android（同仓 Tauri 2 + Vue 3 + Rust），不选 Kotlin 原生重写；表结构、合并逻辑、同步客户端只有一份（Rust）。 |
| D2 | 移动端底部导航 3 个页面：**今天**（逻辑今天正文 + 心情五档 + 自动保存）、**本周**（`get_week` 只读展示）、**设置**（外观三态、设备名、局域网同步发起方流程）。详细见 §4。 |
| D3 | 移动端不调用 AI：不注册任何 AI/密钥命令，设置不渲染 AI 卡；AI 密钥与 DPAPI 代码在移动端不编译（`#[cfg(windows)]` / `#[cfg(desktop)]`）。 |
| D4 | 移动端只写 `entries`（正文、心情）：保存沿用 `save_entry(date, body, mood, plan)`，`plan` 传 `get_entry` 读到的原值（避免覆盖旧 `entries.plan` 字段）；不调用任务/计划/主题/摘要写命令。**计划继承只在桌面执行**（SPEC-008 D8）：移动端从不调用 `get_plan`，不建 `plan_days`、不复制计划项；同步收到桌面的 `plan_items` 只读保存、不在界面展示。 |
| D5 | 移动端在同步中只做**发起方**（SPEC-008 §4.2 的 A）：不启动监听 HTTP 服务、不注册 mDNS、不做自动发现；用户在设置页输入电脑的 `主机:端口`（预填上次成功地址）连接正在监听的桌面端；6 位配对码显示在手机、在电脑端输入。协议本身对称，后续需要再给手机加监听/发现。 |
| D6 | 移动端存储：数据目录用 Tauri `app_local_data_dir()`（Android 应用私有目录，系统沙箱隔离）；配对密钥文件同目录 `sync_keys/<对端 deviceId>.key`，首版用应用私有目录 + AES-256-GCM 加密（无 DPAPI/Android Keystore）；不存 AI 密钥。应用卸载会清空数据（需同步或备份）。 |
| D7 | 移动端主题沿用 Lumen 明暗 token 与三态设置（只换配色不换布局）；中文使用 Android 系统默认字体，不打包 22.7 MB OPPO Sans TTF；Urbanist（品牌）与 DM Mono（等宽数字）保留本地 WOFF2。字体取舍待确认（§8 F1）。 |
| D8 | 构建与分发：`src-tauri/gen/android/` 纳入仓库（含 AndroidManifest 修改）；产出可侧载 APK（debug 或自签 release）；签名密钥/keystore 不入库；不上架应用商店。 |
| D9 | 移动端不做：AI、任务/计划/主题/摘要编辑、自动发现/监听、后台同步/后台服务、桌面托盘/便签/自启动/关窗行为、iOS。 |
| D10 | 不新增 Rust/npm 依赖（同步复用 SPEC-008 的依赖；Android SDK/NDK 是外部工具链，不进仓库）。 |

## 2. 工程结构改动

### 2.1 前端

```
src/
├─ main.ts                  VITE_PLATFORM === 'android' 时挂 MobileApp，否则挂 App
├─ App.vue                  桌面外壳（不变）
├─ mobile/
│  ├─ MobileApp.vue         底部导航 3 项、主题初始化、切页前 flushSave
│  ├─ MobileToday.vue
│  ├─ MobileWeek.vue
│  └─ MobileSettings.vue    外观 / 设备名 / 局域网同步（发起方）
├─ api/                     复用 entries/settings/week/sync 封装；新增 sync.ts（§3）
└─ styles/tokens.css        共用 token；移动端只加布局/安全区/触控样式，不另起色板
```

- 构建期选平台（不引入平台检测插件）：新增 `.env.android`，内容 `VITE_PLATFORM=android`；`package.json` 加：
  - `"dev:android": "vite --mode android"`
  - `"build:android": "vue-tsc --noEmit && vite build --mode android"`
  - 新增 `src-tauri/tauri.android.conf.json`：
    ```json
    {
      "build": {
        "beforeDevCommand": "npm run dev:android",
        "beforeBuildCommand": "npm run build:android"
      }
    }
    ```
    Tauri 平台配置与主配置按 JSON Merge Patch 合并；该文件只改 `build`，不碰 `app.windows` 数组，桌面构建与 `check:web` 不变。
- 样式：移动端单列满宽卡片；底部导航固定，容器 `padding-top: env(safe-area-inset-top)`、`padding-bottom: env(safe-area-inset-bottom)`；触控目标 ≥44px；沿用明暗 token 与 2px 焦点环；`index.html` 的 viewport 补 `viewport-fit=cover`（或按平台条件注入）。桌面端最小 1000×600 布局不受影响。
- 自动保存：复用今天页的防抖（800ms）/失焦/快照/失败不离页逻辑；并监听 `visibilitychange` 与 `pagehide` 立即 `flushSave()`（Android 切后台可能被系统暂停或回收）。保存失败在卡内显示可读错误并保留输入。
- 移动端不引入桌面组件：`DatePicker` / `SelectMenu` / `ThreadsView` / `WeekView` 桌面版不直接挂载；`MoodFace` 复用；周页只读结构可抽共享格式化函数，不强行复用桌面交互。

### 2.2 Rust 后端与平台隔离

- 桌面专属能力用 `#[cfg(desktop)]` / `#[cfg(windows)]` 隔离，移动端不编译/不注册：
  - 托盘、主窗口事件、单实例插件、`commands::sticky`、`commands::autostart`、`commands::app`、`commands::ai`、`secrets.rs`（DPAPI）、任务便签窗口。
  - `Cargo.toml`：`windows-sys`、`tauri-plugin-single-instance` 改为 target 依赖（仅桌面/Windows）；`tray-icon` feature 只在桌面构建启用（实施时验证 Android 构建；若 feature 必须统一启用再调整并记录）。
  - `lib.rs` 已有 `#[cfg_attr(mobile, tauri::mobile_entry_point)] pub fn run()`，直接复用；`setup` 的桌面分支（托盘/窗口显示/隐藏）与移动分支拆开；移动端 `invoke_handler` 只注册 §3 白名单命令（桌面/移动各一份列表，用 `#[cfg]` 选择）。
- 移动端保留并编译：`db/*`、`domain/*`、`commands::entries`（注册 `get_logical_date` / `get_entry` / `save_entry`）、`commands::week`（`get_week`）、`commands::settings`（`get_settings` / `set_settings`，只读写 `theme` / `deviceName`；`aiBaseUrl` / `aiModel` 字段保留兼容但移动端不展示，未传时保持原值）、同步客户端与合并模块（`sync/`）。
  - 移动端**不注册**：`get_plan` / `add_plan_item` / `set_plan_item_done` / `delete_plan_item`、`delete_entry`、`accept_task` / `create_manual_task` / `delete_task`、`list_threads` / `get_thread` / `create_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread` / `assign_task_thread` / `add_mention`、全部 AI 与密钥命令、桌面应用命令、`start_sync_listen` / `stop_sync_listen` / `submit_pair_code` / `reject_pair`。
  - 移动端只注册同步客户端命令：`get_sync_state`、`request_pair`、`cancel_pair`、`preview_sync`、`run_sync`、`list_conflict_copies`、`resolve_conflict_copy`（语义与类型完全沿用 SPEC-008 §5）。
- 数据目录：`app.path().app_local_data_dir()`（Android 应用私有）；`TIDELOG_DATA_DIR` 仅桌面调试有效。逻辑日、`save_entry`、确定性 id（`e-<log_date>`）、合并规则全部复用桌面实现（SPEC-008 §2、§3）。
- AndroidManifest（`src-tauri/gen/android/app/src/main/AndroidManifest.xml`）：
  - `<uses-permission android:name="android.permission.INTERNET"/>`（连接电脑监听端口）。
  - `<application android:usesCleartextTraffic="true" ...>`：同步走局域网 `http://`，内容由 XChaCha20-Poly1305 加密；Android 9+ 默认禁止明文 HTTP。
  - 不加存储、定位、通知、组播/多播权限（移动端不监听、不做 mDNS）。
- 桌面端行为不变：现有命令、托盘、便签、AI、周复盘、主题页保持原样，`check:rs` / `check:web` 继续通过。

## 3. 移动端可用命令

| 能力 | 移动端命令 | 说明 |
|---|---|---|
| 逻辑日 | `get_logical_date` | 沿用 04:00 本地边界与周起点 |
| 今天读写 | `get_entry` / `save_entry` | 只传正文、心情、原 `plan`；保存后按现有规则写 `entries` 同步字段；`id` 由后端确定性生成 `e-<date>`（SPEC-008 §2） |
| 本周只读 | `get_week` | 复用现有返回结构，移动端只读渲染（§4.2） |
| 设置 | `get_settings` / `set_settings` | 只读写 `theme` / `deviceName`；未传的 `aiBaseUrl` / `aiModel` 为 `None` 时不改原值 |
| 同步（发起方） | `get_sync_state` / `request_pair` / `cancel_pair` / `preview_sync` / `run_sync` / `list_conflict_copies` / `resolve_conflict_copy` | 返回类型与错误码沿用 SPEC-008 §5 |

同步流程（手机 = A）：设置页输入电脑地址（预填 `last_addr`）→ `request_pair(addr)` 显示 6 位码（后台每 1 秒 `pair/verify`，前端每 1 秒轮询 `get_sync_state`）→ 用户在电脑同步卡输入码并确认 → 手机显示配对成功 → 点「立即同步」：`preview_sync` → 若 `needsConfirm` 显示「约 X 条 / X KB，继续？」→ `run_sync(confirmed)` → 显示「已合并 N 条，冲突 M 条」；冲突副本区同桌面（查看、设为当前、忽略）。不可达/电脑未监听/配对码错误均原地显示可读错误，不崩、不丢本地未保存内容、不自动重试。

## 4. 移动端页面规格

### 4.1 今天页

- 顶部：逻辑今天日期（`M 月 D 日 · 周X`，沿用日期 token 适配移动宽度）；0–4 点显示「写入昨天」提示（复用现有逻辑）。
- 正文：多行 `textarea` 占主导航上方主体，空态占位「今天想记点什么？」；防抖 800ms / 失焦自动保存；`visibilitychange` / `pagehide` 立即保存；保存失败卡内显示可读错误并保留输入。
- 心情：五档复用 `MoodFace`（本地 Tabler 图标），无底衬背景；点击标脏并立即保存；触控目标 ≥44px。
- 不显示：任务列表/添加、今日计划、AI 提取、日期导航/补写、任务便签/托盘/关窗相关任何元素。
- 无「保存」按钮；仅失败时提示保存状态（与桌面一致）。切到本周/设置前 `flushSave()`，失败留在当前页并提示。
- 该日期已有电脑同步来的记录（可能带任务）时，这里只读写正文与心情；任务不在此页显示（本周页只读可见）。

### 4.2 本周页

- 周导航：上一周/下一周（未来周禁用），标题「M 月 D 日 – M 月 D 日」；当前周显示「本周尚未结束」；`get_week` 按逻辑今天截断。
- 四块固定顺序，全部只读：
  1. 本周做了什么：`ai.summary` 最新版正文（只读）；无摘要显示空态「电脑端还没有生成本周摘要」；不显示生成/编辑/版本切换按钮。
  2. 本周动过的主题：名称、类型标签、提及次数、最近日期；无归线/新建/点击归属。
  3. 反复出现的词：只读标签（词、次数、日期）；无重复时整块不显示（沿用 SPEC-003）。
  4. 原文：逐日只读卡片（日期、心情、正文、任务文本；任务只显示文本与「原文已修改」stale 标记，不可勾选/删除）；默认折叠，展开单日。
- 无选区监听、无「挂到主题」按钮、无编辑入口。

### 4.3 设置页

- 外观：三态分段（跟随系统 / 浅色 / 暗色），写 `meta.theme`，复用桌面逻辑与 token。
- 设备名：输入框（1..=40 字，防抖/失焦保存），移动端默认「我的手机」。
- 局域网同步卡：
  - 未配对：电脑地址输入（预填 `last_addr`）+「连接」；发起后显示 6 位码 + 剩余时间 +「取消」；显示等待/成功/失败/过期文案；配对成功后刷新对端信息。
  - 已配对：设备名、上次同步时间、「立即同步」、结果/错误。
  - 冲突副本区（未解决时显示）：`ConflictCopyView` 卡片（`label`、`content`、时间）+「设为当前」/「忽略」。
  - 页面可见时每 1 秒轮询 `get_sync_state`，离开停止轮询（手机无监听，无需 stop）。
- 不显示 AI、启动与托盘、关闭行为、任务便签。

## 5. 构建与工具链

以下步骤来自 Tauri 2 官方移动端文档，实施时以本机实际为准；**本机当前未验证已安装 Android 工具链**（这是本 SPEC 最大外部前提）。

1. 安装 Android Studio，并在 SDK Manager 安装：Android SDK Platform（API Level 24 及以上）、Android SDK Platform-Tools、NDK (Side by side)、Android SDK Build-Tools、Android SDK Command-line Tools。
2. 设置环境变量：`JAVA_HOME`（Android Studio 自带 jbr 或独立 JDK）、`ANDROID_HOME`（SDK 目录）、`NDK_HOME`（`$ANDROID_HOME/ndk/<版本>`）。
3. 添加 Rust 目标：`rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`。
4. 首次初始化：`npx tauri android init`，生成 `src-tauri/gen/android/`（纳入 Git）；按 §2.2 修改 AndroidManifest；`tauri.conf.json` 的 `identifier` 沿用 `com.tidelog.app`。
5. 调试运行：`npx tauri android dev`（连接真机/模拟器）；打包：`npx tauri android build --apk`（产物在 `src-tauri/gen/android/app/build/outputs/apk/...`，以实际为准）。自签 release 与签名配置首次打包时补，keystore 不入库。
6. 交叉编译注意：`rusqlite`（`bundled`）经 NDK 编译；`reqwest`（rustls）与 SPEC-008 同步依赖沿用；桌面专属依赖已按 §2.2 隔离；`jieba-rs`（`get_week` 词频）在 Android 上保留，若编译/体积有问题实施时记录并评估。
7. `npm run check:rs` / `check:web` 门禁不变；Android 构建为人工验证命令（依赖外部 SDK）。可选把 `npm run build:android` 作为本地 web 侧检查。

## 6. 验证与验收

### 自动 / 浏览器 mock（不替代真机）

- `npm run check:rs`、`npm run check:web` 全绿（桌面不受影响）。
- 新增移动端 mock 页（如 `/tests/mobile.html`，用 mock IPC 驱动状态机）：390×844 与 412×915 视口、明暗两套：
  - 今天页：正文输入/心情/防抖保存/页面隐藏立即保存/保存失败提示；
  - 本周页：四块只读、翻周、未来周禁进、空摘要空态、折叠展开；
  - 设置页：外观三态、设备名、同步各状态（地址输入、6 位码、等待/失败/成功、大传输确认、冲突副本列表与设为当前/忽略）；
  - 无横向溢出、触控目标 ≥44px、无桌面元素泄漏（无侧栏/托盘/AI/任务编辑）。
  - 浏览器 mock 只证明结构与状态机，不证明 Android WebView 渲染与原生权限。

### 真机 / 模拟器人工验收（必须）

1. 安装 APK，离线写一条正文 + 心情；杀进程重开数据仍在；切后台再回来不丢未保存内容（`visibilitychange`/`pagehide` 保存生效）。
2. 电脑打开设置页同步卡并监听；手机输入电脑地址 → 手机显示 6 位码 → 电脑输入 → 配对成功；点「立即同步」：手机新记录出现在电脑今天页。
3. 电脑改一条记录或生成/编辑周摘要 → 手机再同步，本周页只读可见；手机改某天正文 → 电脑再同步可见。
4. 冲突场景（两端同日改不同正文）：两端都能看到冲突副本，`设为当前`/`忽略` 后再次同步收敛；断网/电脑未监听时显示可读错误、本地内容不变、不自动重试。
5. 手机未生成本地计划继承项（同步后电脑端 `plan_items` 不重复）；桌面原有功能（托盘/便签/AI/周复盘/主题页）回归无异常。
6. 明暗主题、系统返回手势、安全区/输入法不遮挡正文（真机核对）。

## 7. 已知限制（首版）

- 手机只做发起方且手输地址：电脑未监听/不在同一局域网时不能同步（不后台常驻、不自动重试、手机无自动发现）。
- 手机只写正文与心情；任务、计划、主题、摘要在手机只读（摘要是电脑生成的）；手机改正文导致桌面 AI 任务 `stale` 的重新校验发生在电脑下次保存时。
- 同步会带全部同步表（当前数据量小，首轮传历史行）；未做按表选择性同步。
- 应用卸载清数据；无云端备份；备份依赖电脑端快照/导出与再次同步。
- 字体可能与桌面略有差异（§8 F1）；Android 工具链未在本机验证，首次搭建可能耗时。

## 8. 待拍板（实施前确认）

| 编号 | 问题 | 建议默认 | 备选/代价 |
|---|---|---|---|
| F1 | 移动端中文是否打包 OPPO Sans TTF | 不打包，用 Android 系统默认字体（APK 少 22.7 MB）**（2026-12-25 已确认）** | 打包则与桌面视觉一致，包体 +22.7 MB；字体许可禁止修改/单独分发，只能原样打包 |
| F2 | 手机端同步角色 | 首版仅发起方（手动地址，最省权限与代码）**（2026-12-25 已确认）** | 对称监听/自动发现：需 Android 入站监听、组播锁与额外权限，首版不做 |
| F3 | 今天页范围 | 只要正文 + 心情（按 PRD「短输入」） | 若想在手机看/勾计划或任务，需扩命令白名单与 UI，建议下一版 |
