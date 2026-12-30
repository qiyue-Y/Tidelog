# SPEC-009 Android 端（M8）

| 项 | 值 |
|---|---|
| 状态 | 已实现（2026-12-29 新增 Android 应用内更新（SPEC-011），API 37 模拟器本地更新闭环通过；2026-12-28 自动发现改为 UDP 手动扫描，移除手输地址；2026-12-26 真机验证过同步；Android 17 本地网络权限已补；F1/F2/F3 按建议默认；同步角色固定：桌面只接收、手机只发起） |
| 版本 | 0.9 |
| 日期 | 2026-12-29 |
| 关联 | `PRD.html` v0.24（Android 推迟项、FR-08、FR-13）、`SPEC-001` v0.23 §1.2 / §5.1、`SPEC-008` v0.4、`SPEC-010` v0.2、`SPEC-011` v0.3 |
| 平台 | Android（Tauri 2 mobile + Vue 3 + Rust） |

本文定义 Windows 桌面端之外的 Android 客户端。与桌面共用同一仓库的 Vue 3 前端与 Rust 后端（同一套 SQLite 结构、逻辑日与 SPEC-008 的同步合并模块），不做 Kotlin 原生重写。移动端只做「短输入」：今天页写正文与心情；「看本周」：只读周复盘；不调用 AI、不编辑任务/计划/主题。PRD 是产品行为的唯一事实源；本文与 PRD 冲突以 PRD 为准并回改本文。同步协议与合并规则以 `SPEC-008` 为准，本文只写移动端的差异与实现。

## 1. 范围与决定

| # | 决定 |
|---|---|
| D1 | 技术路线：Tauri 2 Android（同仓 Tauri 2 + Vue 3 + Rust），不选 Kotlin 原生重写；表结构、合并逻辑、同步客户端只有一份（Rust）。 |
| D2 | 移动端底部导航 3 个页面：**今天**（逻辑今天正文 + 心情五档 + 自动保存）、**本周**（`get_week` 只读展示）、**设置**（外观三态、设备名、局域网同步发起方流程）。详细见 §4。 |
| D3 | 移动端不调用 AI：不注册任何 AI/密钥命令，设置不渲染 AI 卡；AI 密钥与 DPAPI 代码在移动端不编译（`#[cfg(windows)]` / `#[cfg(desktop)]`）。 |
| D4 | 移动端只写 `entries`（正文、心情）：保存沿用 `save_entry(date, body, mood, plan)`，`plan` 传 `get_entry` 读到的原值（避免覆盖旧 `entries.plan` 字段）；不调用任务/计划/主题/摘要写命令。**计划继承只在桌面执行**（SPEC-008 D8）：移动端从不调用 `get_plan`，不建 `plan_days`、不复制计划项；同步收到桌面的 `plan_items` 只读保存、不在界面展示。 |
| D5 | **同步角色固定不可颠倒：手机端只做发起方（SPEC-008 §4.2 的 A），桌面端只做接收方（B）。** 手机不启动监听 HTTP 服务、不注册 mDNS；设置页同步卡需用户手动点「扫描附近电脑」才申请本地网络权限并做 UDP 三层探测（SPEC-010，组播/广播/子网单播扫描），**不提供手动输入地址与端口**；6 位配对码显示在手机、在电脑端输入。桌面端只响应扫描并接收同步。 |
| D6 | 移动端存储：数据目录用 Tauri `app_local_data_dir()`（Android 应用私有目录，系统沙箱隔离）；配对密钥文件同目录 `sync_keys/<对端 deviceId>.key`，首版用应用私有目录 + AES-256-GCM 加密（无 DPAPI/Android Keystore）；不存 AI 密钥。应用卸载会清空数据（需同步或备份）。 |
| D7 | 移动端主题沿用 Lumen 明暗 token 与三态设置（只换配色不换布局）；中文使用 Android 系统默认字体，不打包 22.7 MB OPPO Sans TTF（2026-12-25 已确认）；Urbanist（品牌）与 DM Mono（等宽数字）保留本地 WOFF2。OPPO Sans `@font-face` 移到 `src/styles/desktop-fonts.css`，仅桌面入口 `src/main.ts` 引入；Android 入口不引入，实测 `build:android` 产物不含 OPPO TTF。 |
| D8 | 构建与分发：`src-tauri/gen/android/` 纳入仓库（含 AndroidManifest 修改）；产出可侧载 APK（debug 或自签 release）；签名密钥/keystore 不入库；不上架应用商店。 |
| D9 | 移动端不做：AI、任务/计划/主题/摘要编辑、本地监听服务/后台同步/后台服务、桌面托盘/便签/自启动/关窗行为、iOS。 |
| D10 | 不新增 Rust/npm 依赖（同步复用 SPEC-008 的依赖；Android SDK/NDK 是外部工具链，不进仓库）。 |
| D11 | **应用内更新（2026-12-29，仅 Android，见 SPEC-011）**：设置页「版本与更新」启动静默检查 + 手动检查 + 底部导航圆点；从 GitHub Releases 的 `latest-android.json` 比较 `versionCode`、流式下载 arm64 APK、Kotlin 插件校验大小/SHA-256 后经 FileProvider 调系统安装器；不能静默安装，需用户允许「安装未知应用」并确认；版本 0.2.0 起提供，首次从 debug 切 release 签名需卸载一次。PC 端更新挂起。 |

## 2. 工程结构改动

### 2.1 前端

```
src/
├─ main.ts                  桌面入口（App.vue + desktop-fonts.css）；测试页仍直接引它
├─ mobile-main.ts           Android 入口（MobileApp.vue + mobile.css，不引 OPPO 字体）
├─ App.vue                  桌面外壳（不变）
├─ mobile/
│  ├─ MobileApp.vue         底部导航 3 项、主题初始化、切页前 flushSave
│  ├─ MobileToday.vue
│  ├─ MobileWeek.vue
│  └─ MobileSettings.vue    外观 / 设备名 / 局域网同步（发起方）
├─ api/                     复用 entries/settings/week/sync 封装；新增 sync.ts（§3）
└─ styles/tokens.css        共用 token；移动端只加布局/安全区/触控样式，不另起色板
```

- 构建期选平台（不引入平台检测插件）：`vite.config.ts` 按 `--mode android` 在 `transformIndexHtml`（`order: "pre"`）把 `index.html` 的 `/src/main.ts` 换成 `/src/mobile-main.ts`；`package.json` 加：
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
  - `Cargo.toml`：`windows-sys` 移到 `[target.'cfg(windows)'.dependencies]`；`tauri-plugin-single-instance` 与 `tauri` 的 `tray-icon` feature 移到 `[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]`（桌面启用；桌面 `cargo check` 已验证）。
  - `lib.rs` 已有 `#[cfg_attr(mobile, tauri::mobile_entry_point)] pub fn run()`，直接复用；`setup` 的桌面分支（托盘/窗口显示/隐藏）与移动分支拆开；移动端 `invoke_handler` 只注册 §3 白名单命令（桌面/移动各一份列表，用 `#[cfg]` 选择）。
- 移动端保留并编译：`db/*`、`domain/*`、`commands::entries`（注册 `get_logical_date` / `get_entry` / `save_entry`）、`commands::week`（`get_week`）、`commands::settings`（`get_settings` / `set_settings`，只读写 `theme` / `deviceName`；`aiBaseUrl` / `aiModel` 字段保留兼容但移动端不展示，未传时保持原值）、同步客户端与合并模块（`sync/`）。
  - 移动端**不注册**：`get_plan` / `add_plan_item` / `set_plan_item_done` / `delete_plan_item`、`delete_entry`、`accept_task` / `create_manual_task` / `delete_task`、`list_threads` / `get_thread` / `create_thread` / `rename_thread` / `merge_threads` / `undo_merge` / `archive_thread` / `unarchive_thread` / `assign_task_thread` / `add_mention`、全部 AI 与密钥命令、桌面应用命令、`start_sync_listen` / `stop_sync_listen` / `submit_pair_code` / `reject_pair`。
  - 移动端只注册同步客户端命令：`get_sync_state`、`scan_sync_peers`、`request_pair`、`cancel_pair`、`preview_sync`、`run_sync`、`list_conflict_copies`、`resolve_conflict_copy`（语义与类型完全沿用 SPEC-008 §5；`scan_sync_peers` 见 SPEC-010）。
  - 反向隔离：桌面端 `invoke_handler` 不注册 `request_pair` / `cancel_pair` / `preview_sync` / `run_sync`，对应命令函数用 `#[cfg(mobile)]` 仅移动端编译；桌面端只注册接收方命令 `start_sync_listen` / `stop_sync_listen` / `get_sync_state` / `submit_pair_code` / `reject_pair` / `list_conflict_copies` / `resolve_conflict_copy`。
- 数据目录：`app.path().app_local_data_dir()`（Android 应用私有）；`TIDELOG_DATA_DIR` 仅桌面调试有效。逻辑日、`save_entry`、确定性 id（`e-<log_date>`）、合并规则全部复用桌面实现（SPEC-008 §2、§3）。
- 配对密钥文件（`sync/keys.rs`）：Windows 桌面用 DPAPI 包裹 master；非 Windows（Android）用 `sync_keys/master.key`（随机 32 字节，Unix 权限 0600）+ AES-256-GCM 加密 `sync_keys/<对端 deviceId>.key`。
- AndroidManifest（`src-tauri/gen/android/app/src/main/AndroidManifest.xml`，已由 `tauri android init` 生成）：
  - `<uses-permission android:name="android.permission.INTERNET"/>`（连接电脑监听端口）。
  - `<uses-permission android:name="android.permission.ACCESS_LOCAL_NETWORK"/>`：Android 17（API 37）本地网络保护强制要求；`MainActivity.onCreate` 在 `Build.VERSION.SDK_INT >= 37` 且未授权时调用 `requestPermissions(arrayOf(ACCESS_LOCAL_NETWORK))`，系统弹窗「允许此应用访问本地网络设备？」需用户选「始终允许」。真机实测缺此权限时 `appops ACCESS_LOCAL_NETWORK: ignore`，请求 30 秒超时；授权后配对同步成功。
  - `<application android:usesCleartextTraffic="true" ...>`：同步走局域网 `http://`，内容由 XChaCha20-Poly1305 加密；Android 9+ 默认禁止明文 HTTP。
  - 不加存储、定位、通知或组播锁权限（移动端不监听、不做 mDNS；UDP 发现只发送组播/广播并接收单播，`ACCESS_LOCAL_NETWORK` 已覆盖本地网络访问）。
- 桌面端原有功能（命令、托盘、便签、AI、周复盘、主题页）不变；同步侧只注册接收方命令并只显示接收卡（见 SPEC-008 §5/§6），不包含任何发起方入口；`check:rs` / `check:web` 继续通过。

## 3. 移动端可用命令

| 能力 | 移动端命令 | 说明 |
|---|---|---|
| 逻辑日 | `get_logical_date` | 沿用 04:00 本地边界与周起点 |
| 今天读写 | `get_entry` / `save_entry` | 只传正文、心情、原 `plan`；保存后按现有规则写 `entries` 同步字段；`id` 由后端确定性生成 `e-<date>`（SPEC-008 §2） |
| 本周只读 | `get_week` | 复用现有返回结构，移动端只读渲染（§4.2） |
| 设置 | `get_settings` / `set_settings` | 只读写 `theme` / `deviceName`；未传的 `aiBaseUrl` / `aiModel` 为 `None` 时不改原值 |
| 同步（唯一发起方） | `get_sync_state` / `ensure_local_network_permission` / `scan_sync_peers` / `request_pair` / `cancel_pair` / `preview_sync` / `run_sync` / `list_conflict_copies` / `resolve_conflict_copy` | 返回类型与错误码沿用 SPEC-008 §5；`ensure_local_network_permission` 与 `scan_sync_peers` 见 SPEC-010（Android 插件 `LocalNetworkPlugin` 点扫描时申请 `ACCESS_LOCAL_NETWORK`）；手机不注册任何监听/应答命令 |
| 应用内更新 | `get_app_version` / `check_app_update` / `download_android_update` / `get_update_progress` / `install_android_update` / `open_android_install_permission` | 仅 Android；见 SPEC-011；桌面不注册 |

同步流程（手机 = 唯一发起方 A，电脑 = 唯一接收方 B）：先在电脑设置页「局域网同步」点「开启接收」，手机进入设置页同步卡点「扫描附近电脑」→ 先经 `ensure_local_network_permission()` 申请权限（Android 17 首次弹系统框，拒绝显示可读错误）→ 再调 `scan_sync_peers()` 扫描附近电脑 → 点「配对」用扫描到的地址调 `request_pair(addr)` 显示 6 位码（后台每 1 秒 `pair/verify`，前端每 1 秒轮询 `get_sync_state`）→ 用户在电脑同步卡输入码并确认 → 手机显示配对成功 → 点「立即同步」：`preview_sync(addr)` → 若 `needsConfirm` 显示「约 X 条 / X KB，继续？」→ `run_sync(addr, confirmed)` → 显示「已合并 N 条，冲突 M 条」；冲突副本区同桌面（查看、设为当前、忽略）。未发现电脑/配对码错误均原地显示可读错误，不崩、不丢本地未保存内容、不自动重试；不保留手输地址。

## 4. 移动端页面规格

### 4.1 今天页

- 顶部：逻辑今天日期（`M 月 D 日 · 周X`，沿用日期 token 适配移动宽度）；0–4 点显示「写入昨天」提示（复用现有逻辑）。
- 正文：多行 `textarea` 占主导航上方主体，空态占位「今天想记点什么？」；防抖 800ms / 失焦自动保存；`visibilitychange` / `pagehide` 立即保存；保存失败卡内显示可读错误并保留输入。
- 心情：五档复用 `MoodFace`（本地 Tabler 图标），无底衬背景；点击标脏并立即保存；触控目标 ≥44px。
- 不显示：任务列表/添加、今日计划、AI 提取、日期导航/补写、任务便签/托盘/关窗相关任何元素。
- 无「保存」按钮；仅失败时提示保存状态（与桌面一致）。切到本周/设置前 `flushSave()`，失败留在当前页并提示。
- 该日期已有电脑同步来的记录（可能带任务）时，这里只读写正文与心情；任务不在此页显示（本周页只读可见）。

### 4.2 本周页

- 周导航：日期标题与年份左对齐（与今天页一致），上一周/下一周按钮并排在右侧同一行（对齐日期行）；日期单行不换行，字号随屏幕宽度收缩；当前周在年份行显示「本周尚未结束」；`get_week` 按逻辑今天截断。
- 四块固定顺序，全部只读：
  1. 本周做了什么：`ai.summary` 最新版正文（只读）；无摘要显示空态「电脑端还没有生成本周摘要」；不显示生成/编辑/版本切换按钮。
  2. 本周动过的主题：名称、类型标签、提及次数、最近日期；无归线/新建/点击归属。
  3. 反复出现的词：只读标签（词、次数、日期）；无重复时整块不显示（沿用 SPEC-003）。
  4. 原文：逐日只读卡片（日期、心情、正文、任务文本；任务只显示文本与「原文已修改」stale 标记，不可勾选/删除）；默认折叠，展开单日。折叠预览限两行并带省略号：内边距放在截断容器外层，避免文字从内边距区域露出卡片（2026-12-27 修复）。
- 无选区监听、无「挂到主题」按钮、无编辑入口。

### 4.3 设置页

- 外观：三态分段（跟随系统 / 浅色 / 暗色），写 `meta.theme`，复用桌面逻辑与 token。
- 设备名：输入框（1..=40 字，防抖/失焦保存），移动端默认「我的手机」。
- 版本与更新卡（见 SPEC-011）：显示当前 `vX.Y.Z（versionCode）`；启动后延迟 3 秒静默检查一次，也可手动「检查更新」；发现新版显示说明/大小与「下载更新」，下载显示进度，完成后「安装更新」调系统安装器；无权限时提示「请允许 Tidelog 安装未知应用」并可跳系统设置；错误原地显示，不自动安装/不自动重试。
- 局域网同步卡（手机只做发起方，角色固定不可颠倒）：
  - 手动扫描：进入页面不自动扫描，显示「尚未扫描。点『扫描附近电脑』…」与「扫描附近电脑」按钮；点击后先申请 Android 17 本地网络权限（拒绝显示可读错误并保持未扫描态），再调用 `scan_sync_peers()`；扫描中提示「正在扫描附近电脑…」；有结果列出设备卡片（设备名；未配对按钮「配对」，已配对按钮「立即同步」）且按钮变「重新扫描」；无结果显示未发现提示 +「重新扫描」；扫描失败显示可读错误并保留已有列表。
  - 配对：点未配对设备「配对」→ `request_pair(peer.addr)` → 显示 6 位码 + 剩余时间 +「取消」；显示等待/成功/失败/过期文案；配对成功后刷新对端信息。
  - 已配对：扫描到对应设备时行内显示设备名、上次同步时间与「立即同步」、结果/错误；未扫描到对端时显示未发现提示 + 重新扫描。
  - 不保留任何地址/端口输入框或手动连接按钮。
  - 冲突副本区（未解决时显示）：`ConflictCopyView` 卡片（`label`、`content`、时间）+「设为当前」/「忽略」。
  - 页面可见时每 1 秒轮询 `get_sync_state`，离开停止轮询（手机无监听，无需 stop）。
- 不显示 AI、启动与托盘、关闭行为、任务便签。

## 5. 构建与工具链

以下步骤来自 Tauri 2 官方移动端文档；2026-12-25 本机已安装 Android SDK/NDK/JDK 并生成 `gen/android` 与 debug arm64 APK（详见 `docs/PROGRESS.md`），尚未连真机验证。

1. 安装 Android Studio，并在 SDK Manager 安装：Android SDK Platform（API Level 24 及以上）、Android SDK Platform-Tools、NDK (Side by side)、Android SDK Build-Tools、Android SDK Command-line Tools。
2. 设置环境变量：`JAVA_HOME`（Android Studio 自带 jbr 或独立 JDK）、`ANDROID_HOME`（SDK 目录）、`NDK_HOME`（`$ANDROID_HOME/ndk/<版本>`）。
3. 添加 Rust 目标：`rustup target add aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`。
4. 首次初始化：`npx tauri android init`，生成 `src-tauri/gen/android/`（`.gitignore` 已放行 `gen/android/`，纳入 Git；2026-12-25 已生成）。Tauri 模板的 `AndroidManifest.xml` 已包含 `INTERNET` 权限；明文 HTTP 由 `app/build.gradle.kts` 的 `manifestPlaceholders["usesCleartextTraffic"]` 控制，debug 默认 true，本仓库已把 release 也设为 true（局域网 HTTP 同步）。原要求片段：
   ```xml
   <uses-permission android:name="android.permission.INTERNET" />
   <application android:usesCleartextTraffic="true" ...>
   ```
   并保留 Tauri 生成的其余配置；`tauri.conf.json` 的 `identifier` 沿用 `com.tidelog.app`。
5. 调试运行：`npx tauri android dev`（连接真机/模拟器）；打包：`npx tauri android build --debug --apk --ci --target aarch64`（产物 `gen/android/app/build/outputs/apk/arm64/debug/app-arm64-debug.apk`；debug 签名可直接侧载，当前约 206MB）。**Windows 未启用开发者模式时**，Tauri CLI 在 jniLibs 符号链接步骤报 `Creation symbolic link is not allowed for this system`；绕过：先让上述命令把 Rust 库编完（失败在 symlink 即可），手动复制 `src-tauri/target/aarch64-linux-android/debug/libtidelog_lib.so` 到 `gen/android/app/src/main/jniLibs/arm64-v8a/`，再在 `gen/android` 下用 `gradlew.bat assembleArm64Debug -x rustBuildArm64Debug -x rustBuildUniversalDebug` 打包（Gradle 下载/Maven 依赖可走本机代理 7897；Gradle 9.6.1 + JDK 25 已验证可编）；或手动开启 Windows 开发者模式后直接用 Tauri CLI。release APK 与正式签名待后续配置。
6. 交叉编译注意：`rusqlite`（`bundled`）经 NDK 编译；`reqwest`（rustls）与 SPEC-008 同步依赖沿用；桌面专属依赖已按 §2.2 隔离；`jieba-rs`（`get_week` 词频）在 Android 上保留，若编译/体积有问题实施时记录并评估。
7. `npm run check:rs` / `check:web` 门禁不变；Android 构建为人工验证命令（依赖外部 SDK）。可选把 `npm run build:android` 作为本地 web 侧检查。

## 6. 验证与验收

### 自动 / 浏览器 mock（不替代真机）

- `npm run check:rs`、`npm run check:web` 全绿（桌面不受影响）。
- 新增移动端 mock 页 `/tests/mobile.html`（mock IPC 驱动状态机）：390×844 与 412×915 视口、明暗两套（已实现，2026-12-25 实测两视口 PASS、无横向溢出）：
  - 今天页：正文输入/心情/防抖保存/页面隐藏立即保存/保存失败提示；
  - 本周页：四块只读、翻周、未来周禁进、空摘要空态、折叠展开；
  - 设置页：外观三态、设备名、同步各状态（进入不自动扫描、点扫描先权限后列表/空态、权限被拒错误态、配对码、等待/失败/成功、大传输确认、冲突副本列表与设为当前/忽略），断言无手输地址输入框/手动连接按钮；
  - 无横向溢出、触控目标 ≥44px、无桌面元素泄漏（无侧栏/托盘/AI/任务编辑）。
  - 浏览器 mock 只证明结构与状态机，不证明 Android WebView 渲染与原生权限。原生权限与真实 UDP 发现已在 API 37 模拟器人工实测（见 SPEC-010 §7）。

### 真机 / 模拟器人工验收（必须）

1. 安装 APK，离线写一条正文 + 心情；杀进程重开数据仍在；切后台再回来不丢未保存内容（`visibilitychange`/`pagehide` 保存生效）。
2. 电脑打开设置页同步卡点「开启接收」；手机点「扫描附近电脑」出现电脑 → 点「配对」显示 6 位码 → 电脑输入 → 配对成功；手机点「立即同步」：手机新记录出现在电脑今天页，电脑界面不出现任何发起同步入口。
3. 电脑改一条记录或生成/编辑周摘要 → 手机再点「立即同步」，本周页只读可见；手机改某天正文 → 手机再同步，返回电脑今天页可见。
4. 冲突场景（两端同日改不同正文）：两端都能看到冲突副本，`设为当前`/`忽略` 后再次同步收敛；断网/电脑未开启接收时手机显示可读错误、本地内容不变、不自动重试。
5. 手机未生成本地计划继承项（同步后电脑端 `plan_items` 不重复）；桌面原有功能（托盘/便签/AI/周复盘/主题页）回归无异常。
6. 明暗主题、系统返回手势、安全区/输入法不遮挡正文（真机核对）。

## 7. 已知限制（首版）

- 角色固定：桌面只接收同步请求、手机只发起同步，不可颠倒；手机手动点「扫描附近电脑」发现桌面（SPEC-010），电脑未开启接收/不在同一局域网时显示未发现空态（不后台常驻、不自动重试、无手输地址兜底）；AP 隔离/访客网络下无法发现。
- 手机只写正文与心情；任务、计划、主题、摘要在手机只读（摘要是电脑生成的）；手机改正文导致桌面 AI 任务 `stale` 的重新校验发生在电脑下次保存时。
- 同步会带全部同步表（当前数据量小，首轮传历史行）；未做按表选择性同步。
- 应用卸载清数据；无云端备份；备份依赖电脑端快照/导出与再次同步。
- 字体可能与桌面略有差异（§8 F1）；已用 API 35/37 模拟器与 Redmi 真机验证：API 35 模拟器配对同步成功；API 37 模拟器验证点扫描弹 `ACCESS_LOCAL_NETWORK` 系统框（拒绝显示可读错误、允许后可发现宿主机桌面端并完成配对/同步）；API 37 模拟器验证本机更新源 0.1.0→0.2.0 下载/校验/权限引导/系统安装器/数据保留；Redmi 真机授权后配对并同步成功（已合并 86 条，冲突 0 条），真机 UDP 手动扫描与 0.2.0 公网自动更新待复测。AOSP 三键导航下 `.mobile-nav` 会被系统导航栏遮挡，待修（真机手势导航未见）。

## 8. 待拍板（实施前确认）

| 编号 | 问题 | 建议默认 | 备选/代价 |
|---|---|---|---|
| F1 | 移动端中文是否打包 OPPO Sans TTF | 不打包，用 Android 系统默认字体（APK 少 22.7 MB）**（2026-12-25 已确认）** | 打包则与桌面视觉一致，包体 +22.7 MB；字体许可禁止修改/单独分发，只能原样打包 |
| F2 | 手机端同步角色 | 固定为唯一发起方（手动地址，最省权限与代码）；桌面端固定为唯一接收方，二者不可颠倒 **（2026-12-25 已确认）** | 桌面发起/手机监听或双向入口：与角色固定决定冲突，不做 |
| F3 | 今天页范围 | 只要正文 + 心情（按 PRD「短输入」）**（2026-12-25 按建议默认实施）** | 若想在手机看/勾计划或任务，需扩命令白名单与 UI，建议下一版 |
