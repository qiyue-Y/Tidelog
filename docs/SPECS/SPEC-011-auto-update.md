# SPEC-011 应用内自动更新（PC + Android，GitHub Releases）

| 项 | 值 |
|---|---|
| 状态 | 草案（待确认后实施；PC 与 Android 一起做） |
| 版本 | 0.1 |
| 日期 | 2026-12-29 |
| 关联 | `PRD.html`（待增补 FR）、`SPEC-001` v0.23、`SPEC-009` v0.8、`SPEC-010` v0.2；GitHub 仓库 `qiyue-Y/Tidelog`（public） |
| 平台 | Windows 桌面端（Tauri updater）+ Android 端（自建 APK 更新） |

本文定义 Tidelog 的应用内更新：应用能检查 GitHub Releases 上的新版本，下载并安装。PC 与 Android 都通过同一个公开仓库 `https://github.com/qiyue-Y/Tidelog` 的 Release 分发，不搭建额外更新服务器、不在客户端内置 GitHub token。

## 1. 目标与边界

- 桌面端：启动后静默检查一次更新，设置页可手动检查；发现更新后展示版本说明，用户点「下载并安装」；下载完成后先保存当前编辑内容，再调用 Tauri updater 安装并重启。
- Android 端：Tauri 官方 updater 插件**不支持 Android**（官方支持矩阵为 Windows/macOS/Linux）。Android 走自建更新流程：拉取 `latest-android.json` 比较 `versionCode` → 流式下载 arm64 APK 到应用缓存 → 校验大小与 SHA-256 → 调 Android 系统安装器由用户确认安装。**不能静默安装**。
- 不做：强制更新、自动后台静默安装、增量/差分更新、自动降级、多更新通道（beta/stable）、iOS、应用商店内更新、自动上传用户数据。
- 更新只替换程序文件，不改数据目录；SQLite 迁移仍由现有启动流程执行。桌面更新前必须先完成保存（日记/计划/主题等），保存失败不得继续安装。

## 2. 已确认决定

| # | 决定 |
|---|---|
| D1 | **公开 GitHub 仓库分发**（2026-12-29 用户确认）：仓库 `qiyue-Y/Tidelog` 为 public，Release 资源公开可下载；客户端只访问 `https://github.com/qiyue-Y/Tidelog/releases/latest/download/...` 静态地址，**不调用需要认证的 GitHub API，不内置 token**。 |
| D2 | **PC 用 Tauri 官方 updater**：新增 Rust 依赖 `tauri-plugin-updater`（仅桌面 target）；使用其 Rust API（`app.updater()?.check()`、`download_and_install`），**不新增 npm 插件包**；清单为 Tauri 标准 `latest.json`，安装包用 minisign 私钥签名，公钥写入 `tauri.conf.json`。 |
| D3 | **Android 自建 APK 更新**：Tauri 插件不支持 Android；新增 Kotlin Tauri 插件 `UpdatePlugin.kt` + Rust 包装命令，负责读取当前 `versionCode`、校验 APK 大小/SHA-256、检查「安装未知应用」权限、通过现有 FileProvider 调起系统安装器。 |
| D4 | **检查时机**：应用启动（进入前台）后延迟数秒静默检查一次，不阻塞、不弹窗；设置页提供手动「检查更新」。发现更新时在设置页更新卡展示，并在导航「设置」显示强调色小圆点（`aria-label` 标明有可用更新）；不自动下载、不自动安装，由用户点击确认。不做定时轮询/后台服务。 |
| D5 | **版本号规则**：`package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 三处版本必须一致（`MAJOR.MINOR.PATCH`），发布 tag 为 `v<version>`；Android `versionName`/`versionCode` 由 Tauri CLI 按版本生成（`0.1.0 → 1000`、`0.2.0 → 2000`），发布脚本校验三处一致且版本号高于已发布版本，版本号下降/相同拒绝发布。只发布稳定版，不发布 prerelease 到 `latest`。 |
| D6 | **Release 资产与清单**：一个 Release 同时放桌面安装包、Android APK 和两份静态清单 `latest.json`、`latest-android.json`；先建 draft 上传全部资产，再取消 draft 发布，保证 `releases/latest/download/...` 只在资产齐全时生效。 |
| D7 | **更新包完整性**：桌面由 Tauri updater 校验 minisign 签名；Android 校验 `latest-android.json` 中的 `size` 与 `sha256`，并对下载文件做 SHA-256；安装时 Android 系统还会校验 APK 签名与已安装应用一致。`latest-android.json`/`latest.json` 通过 GitHub HTTPS 获取。 |
| D8 | **数据安全**：桌面安装更新前调用现有 `flushSave()`，返回失败则中止更新并显示错误；Android 更新保留应用数据（同 `applicationId` + 同 release 签名 + 更高 `versionCode`）；下载缓存仅存 `cache/updates/`，启动时清理旧版本 APK。 |
| D9 | **首版发布方式**：用本地发布脚本（Node ESM + `gh` CLI）构建、签名、生成清单并发布；签名私钥与 Android keystore 只留在本机/环境变量，不进仓库；暂不接 GitHub Actions（后续可迁移到 Secrets）。 |
| D10 | **Android 签名切换**：当前手机/模拟器上的 debug APK 与将来的 release APK 签名不同，无法覆盖安装；首次切换到 release 签名需先同步数据、卸载旧 debug 版再安装新的 release 版，之后才能正常自动更新。 |

## 3. 清单、地址与版本

### 3.1 静态入口

- 桌面：`https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest.json`
- Android：`https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest-android.json`

`latest` 指向 GitHub 上最新一个已发布（非 draft、非 prerelease）的 Release；清单内的下载 URL 指向同 Release 的 tag 资源，避免跨 Release 竞态。

### 3.2 桌面 `latest.json`（Tauri 标准格式）

```json
{
  "version": "0.2.0",
  "notes": "新增应用内自动更新。",
  "pub_date": "2026-12-29T12:00:00Z",
  "platforms": {
    "windows-x86_64-msi": {
      "signature": "<.msi.sig 内容>",
      "url": "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/Tidelog_0.2.0_x64_en-US.msi"
    },
    "windows-x86_64-nsis": {
      "signature": "<setup.exe.sig 内容>",
      "url": "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/Tidelog_0.2.0_x64-setup.exe"
    },
    "windows-x86_64": {
      "signature": "<setup.exe.sig 内容>",
      "url": "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/Tidelog_0.2.0_x64-setup.exe"
    }
  }
}
```

- 保留 MSI 与 NSIS 两种安装包：Tauri updater 会先查 `{os}-{arch}-{installer}`（`windows-x86_64-msi` / `windows-x86_64-nsis`），再回退 `windows-x86_64`（指向 NSIS）。Tauri 的 NSIS 安装器能检测并迁移旧的 WiX/MSI 安装。
- `signature` 与 `notes` 必须存在；`notes` 纯文本展示（不解析 Markdown/HTML）。
- `bundle.createUpdaterArtifacts = true` 后 `tauri build` 在安装包旁生成 `.sig`；发布脚本读取 `.sig` 填入清单。

### 3.3 Android `latest-android.json`

```json
{
  "versionName": "0.2.0",
  "versionCode": 2000,
  "notes": "新增应用内自动更新。",
  "pubDate": "2026-12-29T12:00:00Z",
  "apkUrl": "https://github.com/qiyue-Y/Tidelog/releases/download/v0.2.0/Tidelog_0.2.0_arm64.apk",
  "sha256": "<64 位小写十六进制>",
  "size": 123456789
}
```

- 字段全部必填；`versionCode` 为正整数，`versionName` 为 `MAJOR.MINOR.PATCH`，`sha256` 64 位十六进制，`size` 为正整数。
- 比较规则：**仅比较 `versionCode`**（Android 系统覆盖安装也要求 code 更大）；`remote.versionCode > currentVersionCode` 才提示更新。`versionName` 只用于展示。
- APK 只构建 `arm64-v8a` 一个 ABI；release 构建开启优化/去除调试符号以减小体积，实际大小以构建实测为准。

### 3.4 版本比较与发行清单

- 桌面：Tauri updater 内置 semver 比较（`remote.version > current_version` 才更新）；远端清单格式错误/版本不合法 → 视为检查失败，不提示更新。
- Android：解析 `latest-android.json`，校验字段与类型；`versionCode` 不大于当前值 → 「已是最新版本」；解析失败/网络失败 → 可读错误，不下载。
- 发布脚本必须在创建 Release 前校验：三处版本一致；`versionCode` 随版本单调递增；`latest-android.json` 的 `sha256`/`size` 与 APK 实际值一致。

## 4. 客户端行为

### 4.1 桌面端（Windows）

**依赖与配置**

- `src-tauri/Cargo.toml`：在桌面依赖块增加 `tauri-plugin-updater = "2"`（需批准）；`src-tauri/src/lib.rs` 仅桌面注册 `tauri_plugin_updater::Builder::new().build()`。
- `src-tauri/tauri.conf.json`：

```json
{
  "bundle": {
    "targets": "all",
    "createUpdaterArtifacts": true
  },
  "plugins": {
    "updater": {
      "pubkey": "<minisign 公钥内容，不是路径>",
      "endpoints": [
        "https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest.json"
      ],
      "windows": {
        "installMode": "passive"
      }
    }
  }
}
```

- 不新增 `@tauri-apps/plugin-updater` / `@tauri-apps/plugin-process` npm 包；统一由 `src-tauri/src/commands/update.rs` 暴露应用命令，前端只走 `src/api/update.ts`。桌面重启用 `app.restart()`。
- 不新增桌面 capability 权限（Rust 侧直接调用 updater API，不经过 JS 插件命令）。

**命令与事件**

```ts
type AppUpdateInfo = {
  version: string;
  notes: string;
  date?: string;
  size?: number;
  versionCode?: number;
};

getAppVersion(): Promise<string>;
checkAppUpdate(): Promise<AppUpdateInfo | null>; // 手动/自动共用；失败 reject 可读错误
startDesktopUpdate(): Promise<void>;             // 仅桌面；下载→保存→安装→重启
// 事件 app-update-progress: { downloaded: number, total?: number, stage: "downloading" | "installing" }
```

**交互**

- 设置页底部（「启动与托盘」之后）新增「版本与更新」卡：
  - 顶部显示「当前版本 vX.Y.Z」与「检查更新」按钮；
  - 空闲/检查中/已是最新/发现新版/下载中/安装中/失败；
  - 发现新版显示 `vX.Y.Z`、纯文本更新说明、下载按钮「下载并安装」；下载中显示进度条与已下载字节；失败显示可读错误 + 可重试。
- 启动流程：主窗口显示后延迟 5 秒调用 `checkAppUpdate()`；无更新或失败静默（不写错误、不弹窗）；有更新时在内存中标记「有更新」，设置卡显示新版本、侧栏「设置」旁显示小圆点（强调色，`aria-label="有可用更新"`）。
- 安装流程：
  1. 用户点「下载并安装」；
  2. 前端先 `await flushSave()`（复用现有保存逻辑）；失败则显示「保存失败，已取消更新」并停止；
  3. 调用 `startDesktopUpdate()`：先 `update.download(progress)` 再 `update.install()`（或插件等价两步 API），通过 `app-update-progress` 事件更新进度；选择带有 `on_before_exit` 的 updater 构建，Windows 安装器以 `passive` 模式展示进度并退出应用；
  4. 安装完成后 `app.restart()` 重启；重启后「版本与更新」显示新版本；
  5. 下载/签名校验失败：显示可读错误，应用继续运行，不自动重试。
- 不提供取消下载/断点续传；应用退出即停止下载。

### 4.2 Android 端

**依赖与配置**

- `src-tauri/gen/android/app/src/main/AndroidManifest.xml`：新增 `<uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />`。
- `file_paths.xml`：增加 `<cache-path name="updates" path="updates/" />`；通过 `${applicationId}.fileprovider` 生成 content URI。
- 新增 `src-tauri/gen/android/app/src/main/java/com/tidelog/app/UpdatePlugin.kt`（`@TauriPlugin`，由 `sync/local_network.rs` 同模式的 Rust 插件桥注册，仅 `target_os = "android"` 编译）：
  - `appVersion` → `{ versionName, versionCode }`（`longVersionCode` 优先）；
  - `installApk(path, sha256, size)` → 校验文件位于 `cacheDir/updates/`、大小与 SHA-256 一致；检查 `canRequestPackageInstalls()`（API < 26 视为允许）；未授权返回 `{ status: "permission_required" }`；已授权用 FileProvider + `Intent.ACTION_VIEW`（`application/vnd.android.package-archive`，`FLAG_GRANT_READ_URI_PERMISSION`）调起系统安装器并返回 `{ status: "started" }`；校验失败 reject 可读错误；
  - `openInstallPermissionSettings` → 打开 `Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES` 的 `package:<applicationId>` 页面（`startActivity` 并 resolve）。
- 不新增 Android 依赖/SDK；SHA-256 用 `java.security.MessageDigest` 流式计算。
- release 签名：`src-tauri/gen/android/app/build.gradle.kts` 增加 `signingConfigs.release`，从仓库外 `keystore.properties`（路径/口令，`.gitignore` 忽略）或环境变量读取；release 构建必须签名，禁止发布 debug 签名包。
- Rust 侧下载用现有 `reqwest`（`rustls-tls`）+ `tokio`：为流式写盘给 `reqwest` 增加 `stream` feature、`tokio` 增加 `fs`/`io-util` feature（现有依赖的 feature 调整，需批准）。下载文件写入 `app_cache_dir()/updates/tidelog-<versionName>-arm64.apk`。

**命令与事件**

```ts
downloadAndroidUpdate(): Promise<void>;        // 流式下载到 cache/updates，发 app-update-progress
installAndroidUpdate(): Promise<"started" | "permission_required">;
openAndroidInstallPermission(): Promise<void>;
// 复用 getAppVersion()/checkAppUpdate()；checkAppUpdate 拉 latest-android.json 并对比 versionCode
```

**交互**

- 移动端设置页「设备名」之后、「局域网同步」之前（或页面底部，保持现有卡片结构）新增「版本与更新」卡：当前版本 `vX.Y.Z (versionCode)`、「检查更新」按钮、状态文案/进度/错误。
- 启动后在移动端页面挂载完成延迟 3 秒调用 `checkAppUpdate()`（静默）；发现更新时设置卡显示新版信息、底部导航「设置」显示小圆点；无更新/失败静默。设置页手动检查显示完整结果。
- 发现新版：显示 `vX.Y.Z`、文件大小（格式化为 MB）、纯文本更新说明、「下载更新」按钮。
- 下载流程：点击「下载更新」→ `downloadAndroidUpdate()`；下载中显示进度（已下载/总量、百分比）并禁用按钮；成功后显示「已下载，可安装」与「安装更新」；失败显示可读错误 + 重试；退出 App 后重新进入需重新下载（不做断点续传）。
- 安装流程：
  1. 点击「安装更新」→ `installAndroidUpdate()`；
  2. 返回 `permission_required` 时显示提示「请允许 Tidelog 安装未知应用」+「去允许安装」按钮 → `openAndroidInstallPermission()` 跳系统设置；用户返回后再次点「安装更新」；
  3. 返回 `started` 时系统安装器弹出；用户确认后 Android 覆盖安装并保留数据；取消则留在旧版本，已下载 APK 保留到下次启动/下次下载；
  4. 更新完成后新版本启动，设置卡显示新版本号。
- 启动时清理 `cache/updates/` 中与当前已安装版本不一致的旧 APK（保留当前最新下载文件除外，或直接清空，用户重新下载）。
- 不做后台服务、不做静默安装、不做自动重启（由系统安装器控制）。

### 4.3 共用前端

- 新增 `src/api/update.ts`：统一命令封装、类型 `AppUpdateInfo`、`app-update-progress` 监听辅助；组件不直接 `invoke`。
- 新增共享 composable `src/update/useAppUpdate.ts`（或 `src/stores/update.ts`）：集中管理状态机（idle / checking / up-to-date / available / downloading / downloaded / installing / permission-required / error）、启动静默检查、手动检查、进度事件；桌面和移动端只负责渲染各自的卡片布局。
- 状态文案固定中文：
  - 检查中：「正在检查更新…」
  - 已是最新：「已是最新版本」
  - 发现新版：「发现新版本 vX.Y.Z」
  - 下载中：「正在下载更新… 42%（12.3 MB / 29.1 MB）」
  - 已下载：「已下载，可安装」
  - 需要权限：「请允许 Tidelog 安装未知应用」
  - 失败：「检查更新失败：…」/「下载失败：…」/「安装失败：…」
- 所有错误原地显示，不弹 toast、不自动重试；更新检查失败不影响写作/同步/局域网功能。

## 5. 安全、签名与发布

### 5.1 签名与密钥

- **桌面 minisign**：执行 `npm run tauri signer generate -- -w ~/.tauri/tidelog.key` 生成私钥（仓库外）；公钥内容写入 `tauri.conf.json` 的 `plugins.updater.pubkey`。构建发布时通过环境变量 `TAURI_SIGNING_PRIVATE_KEY`（及口令 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`）提供私钥，禁止写入仓库/日志/测试夹具。私钥丢失后已安装客户端无法再接收自动更新（只能手动重装）。
- **Android release keystore**：用 `keytool` 生成 `~/.android/tidelog-release.jks`（仓库外，建议有效期 ≥25 年）；keystore 路径/别名/口令写入本机 `keystore.properties`（已忽略）或环境变量。keystore 丢失后已安装客户端无法覆盖更新，只能卸载重装。首次从 debug 版切到 release 版必须卸载旧 debug 应用（D10）。
- Android 包名保持 `com.tidelog.app`；发布版 `versionCode` 严格递增。

### 5.2 发布脚本（`scripts/release.mjs`）

1. 校验工作区干净、当前分支为 `main`、三处版本一致、tag `v<version>` 尚未发布；校验 `version` 高于 GitHub 上最新 Release（或首次发布）。
2. 运行门禁（`npm run check:web`、`npm run check:rs`；失败则中止）。
3. 构建桌面 release：设置 `TAURI_SIGNING_PRIVATE_KEY` 后执行 `npm run tauri build`，产出 MSI/NSIS 与 `.sig`；检查签名文件存在。
4. 构建 Android arm64 release：加载 release keystore，执行 Tauri Android aarch64 release 构建（Windows 下沿用「编译 libtidelog_lib.so → 复制到 jniLibs → gradlew assembleArm64Release」流程，脚本封装）；确认 APK 已用 release 证书签名。
5. 生成 `latest.json`（桌面，MSI/NSIS/通用 keys）与 `latest-android.json`（Android，含实际文件大小与 SHA-256）；校验 JSON 字段完整。
6. 用 `gh release create v<version> --draft --title "Tidelog v<version>" --notes <notes> <assets...>` 创建草稿并上传全部资产；确认资产齐全后 `gh release edit v<version> --draft=false` 发布。
7. 输出发布 URL 与校验摘要；脚本不在仓库保存任何密钥。

### 5.3 首次上线顺序

1. 生成桌面 minisign 密钥与 Android release keystore（需人工保管口令）。
2. 实现代码并发布首个带更新能力的版本（建议 `v0.2.0`），手动安装到 PC 与手机（手机先同步再卸载旧 debug 版）。
3. 之后发 `v0.2.1`（或下一版本）验证两端自动更新闭环。

## 6. 代码改动清单（实施时）

| 文件 | 改动 |
|---|---|
| `src-tauri/Cargo.toml`、`Cargo.lock` | 桌面依赖块新增 `tauri-plugin-updater = "2"`；`reqwest` 增 `stream` feature、`tokio` 增 `fs`/`io-util` feature（需批准） |
| `src-tauri/tauri.conf.json` | `bundle.createUpdaterArtifacts=true`；`plugins.updater`（pubkey/endpoints/windows.installMode=passive） |
| `src-tauri/src/lib.rs` | 仅桌面注册 updater 插件；桌面/移动分别注册更新命令 |
| `src-tauri/src/commands/update.rs`（新增） | `get_app_version`、`check_app_update`、`start_desktop_update`、`download_android_update`、`install_android_update`、`open_android_install_permission`；进度事件 |
| `src-tauri/src/domain/update.rs`（新增） | Android 清单结构/字段校验、`versionCode` 比较等纯函数与单测 |
| `src-tauri/src/update_plugin.rs`（新增，仅 Android） | Tauri Android 插件注册与调用桥（与 `sync/local_network.rs` 同模式） |
| `src-tauri/gen/android/.../UpdatePlugin.kt`（新增）、`AndroidManifest.xml`、`file_paths.xml`、`build.gradle.kts` | 版本读取、APK 大小/SHA-256 校验、未知应用安装权限设置、FileProvider 安装 Intent、`REQUEST_INSTALL_PACKAGES`、release signingConfig |
| `src/api/update.ts`（新增）、`src/update/useAppUpdate.ts`（新增） | 统一更新 API/状态机/进度监听 |
| `src/App.vue`、`src/mobile/MobileSettings.vue`、相关 CSS | 版本与更新卡、导航设置小圆点、桌面安装前 `flushSave()`、移动端下载/权限/安装流程 |
| `tests/mobile.html`、`tests/sync-card.html`、`src/api/` 测试 | mock 更新命令与进度；覆盖检查/已是最新/下载/权限/错误/保存失败中止等状态；断言不会自动安装 |
| `scripts/release.mjs`、`package.json`、`.gitignore` | 发布脚本与 `release` script；忽略 `keystore.properties` 等密钥文件 |
| 文档 | 实现后增补 PRD FR、更新 SPEC-001 命令/数据不变说明、`SPEC-009`、`AGENTS.md`、`docs/PROGRESS.md`；`SPEC-011` 状态改已实现 |

## 7. 验证与验收

### 7.1 自动/浏览器 mock

- 单元测试：`domain/update.rs` 覆盖 Android 清单字段校验、缺字段/非法 sha256/非正整数 size、`versionCode` 相等/更低/更高；桌面 `latest.json` 解析由 Tauri updater 负责。
- `check:web`：新增 API 测试；`tests/mobile.html` 与 `tests/sync-card.html` mock 更新命令/事件，覆盖：启动静默检查不改页面、发现新版显示卡片与圆点、下载进度、权限提示、错误重试、桌面保存失败时不调用安装；断言无更新时不显示错误、不会自动调用安装命令。
- 浏览器截图检查明暗主题与窄屏无溢出（更新卡沿用现有 token/布局）。

### 7.2 桌面人工验收

1. 用 v0.2.0 NSIS 安装包安装（同时确认 MSI 安装也能更新）；启动应用，模拟/使用 v0.2.1 Release，确认启动静默检查后侧栏「设置」圆点、设置页显示新版本与说明；主动点「检查更新」可重复检查。
2. 点「下载并安装」：确认进度显示、`flushSave()` 成功后才退出、Windows 被动安装器完成、重启后版本变为 v0.2.1，日记/计划/主题/同步配对数据仍在。
3. 构造保存失败（如只读数据目录或 mock 失败）：确认不启动安装，显示「保存失败，已取消更新」。
4. 断网/无效清单/签名不匹配：显示可读错误，应用仍可用；不自动重试。
5. 升级不影响托盘、便签、局域网接收与同步。

### 7.3 Android 人工验收

1. 手机先与桌面同步/备份，卸载旧 debug 版；安装 v0.2.0 release 签名 arm64 APK；确认设置页显示当前版本与 `versionCode`。
2. 发布 v0.2.1 Release 后：应用启动静默检查（或设置页检查）显示新版、大小、说明与底部导航圆点；无网络/404 时手动检查显示可读错误。
3. 点「下载更新」：显示进度；下载中断/失败可重试；下载完成后校验大小与 SHA-256；篡改 URL/清单中的哈希应报「更新包校验失败」且不调安装器。
4. 首次点「安装更新」弹出权限引导；去系统设置允许「安装未知应用」后返回再点，弹出系统安装器；确认安装后应用被覆盖，版本号与 `versionCode` 更新，原有日记/配对/同步数据保留。
5. 取消系统安装：仍停留在旧版本，应用正常使用；重新启动后旧缓存 APK 被清理/可重新下载。
6. API 37 模拟器验证下载→校验→权限页→安装器流程；真机验证完整覆盖升级与数据保留。

## 8. 风险与边界

- **GitHub 可达性**：国内网络访问 GitHub Releases 可能慢或失败；检查超时（建议 15s）与下载超时/错误提示必须可读，不阻塞启动；不自动重试；后续可再评估镜像，但首版不引入第三方更新源。
- **GitHub Release `latest` 语义**：`/releases/latest/download/` 只解析已发布且非 prerelease 的最新 Release；draft 资产不可访问。发布脚本必须先上传齐再取消 draft；若清理/删除旧 Release，旧版本客户端检查会失败，需保留至少最新清单资产。
- **Android 无法静默安装**：用户必须确认系统安装器与「未知应用」权限；取消安装会停留在旧版本。Android 系统若允许降级/版本相同则不会触发更新（比较 `versionCode` 严格大于）。
- **签名密钥丢失**：桌面 minisign 私钥或 Android keystore 丢失都会导致既有安装无法自动升级，只能手动重装；密钥必须仓库外备份，禁止进 Git/日志。
- **桌面实现方式**：`tauri-plugin-updater` 是新增 Rust 依赖，`reqwest`/`tokio` feature 调整也需批准；Windows SmartScreen 对未做代码签名的 exe 仍可能提示，不在本文范围。安装器会退出应用，务必先保存；不恢复未保存草稿。
- **APK 体积/流量**：Android release APK 仍可能较大（含字体/库）；清单提供 `size`，用户在移动网络下自行决定是否下载；不做后台自动下载。
- **数据迁移**：更新后首次启动由现有迁移保证数据结构；不支持自动回滚到旧版本（旧版本可能不识别新迁移），失败需手动重装并从快照恢复。
- **发布流程风险**：本地发布脚本依赖 Node/`gh`/Android SDK/NDK/Gradle 与签名环境；脚本失败后可能留下 draft Release，需人工检查后重跑或删除草稿。

## 9. 待拍板（实施前确认）

| 编号 | 问题 | 建议默认 | 备选/代价 |
|---|---|---|---|
| F1 | 桌面更新安装包类型 | MSI 与 NSIS 都发，`latest.json` 同时提供 `windows-x86_64-msi`/`windows-x86_64-nsis`/通用 key | 只发 NSIS：产出更少，但旧 MSI 安装需走 NSIS 迁移确认 |
| F2 | 启动时自动检查更新 | 启动后延迟检查一次 + 设置页手动检查 + 设置导航圆点（推荐） | 仅打开设置页时检查：更省流量，但“自动更新”感知弱 |
| F3 | 新增依赖/feature | 批准 `tauri-plugin-updater = "2"`，以及 `reqwest` 的 `stream`、`tokio` 的 `fs`/`io-util` feature | 不用官方插件需自己实现签名校验与 Windows 安装器调用，成本高且风险大 |
| F4 | Android 首次切换 release 签名 | 先同步/备份后卸载旧 debug 版，再装 v0.2.0 release 版 | 继续用 debug keystore 签名可免卸载，但不适合公开发布与长期更新 |
