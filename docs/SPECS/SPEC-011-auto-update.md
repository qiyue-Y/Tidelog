# SPEC-011 应用内自动更新（Android；PC 更新挂起）

| 项 | 值 |
|---|---|
| 状态 | 已实现并发布 v0.2.0（2026-12-30；Android 本地模拟器闭环与 release 构建已验证；真机升级待验证；PC 更新挂起 TODO） |
| 版本 | 0.3 |
| 日期 | 2026-12-29 |
| 关联 | `PRD.html` v0.24（FR-13）、`SPEC-001` v0.23、`SPEC-009` v0.9、`SPEC-010` v0.2；GitHub 仓库 `qiyue-Y/Tidelog`（public） |
| 平台 | Android 端（本期）；Windows 桌面端更新挂起 |

本文定义 Tidelog 的应用内自动更新。按 2026-12-29 用户决定：**本期只实现 Android 端**；PC 端不用安装包、只保留 exe 手动使用，PC 自动更新挂起在 TODO 中，不引入相关依赖。Android 通过公开仓库 `https://github.com/qiyue-Y/Tidelog` 的 GitHub Releases 分发，不搭建额外更新服务器、不在客户端内置 GitHub token。

## 1. 目标与边界

- Android：启动后静默检查一次更新，设置页可手动检查；发现更新后在设置页「版本与更新」卡展示版本说明与大小，底部导航「设置」显示小圆点；用户点「下载更新」后流式下载 arm64 APK 到应用缓存并显示进度；下载完成后由 Kotlin 插件校验大小与 SHA-256，再调 Android 系统安装器由用户确认安装。**不能静默安装**。
- 本期不做：PC 端自动更新（挂起）、Tauri 官方 updater、MSI/NSIS 产物、`minisign`/`tauri-plugin-updater`、自定义 exe 替换、强制更新、自动后台安装、增量/差分更新、自动降级、多更新通道、iOS、应用商店内更新。
- 更新只替换程序文件，不改数据目录；SQLite 迁移仍由现有启动流程执行。同 `applicationId` + 同 release 签名 + 更高 `versionCode` 才能覆盖安装并保留数据。

## 2. 已确认决定

| # | 决定 |
|---|---|
| D1 | **公开 GitHub 仓库分发**（2026-12-29 用户确认）：仓库 `qiyue-Y/Tidelog` 为 public，Release 资源公开可下载；客户端只访问 `https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest-android.json` 静态地址，**不调用需要认证的 GitHub API，不内置 token**。 |
| D2 | **本期只做 Android；PC 更新挂起**（2026-12-29 用户决定）：不在 PC 端加安装包/更新逻辑。Tauri 官方 updater 在 Windows 只支持 MSI/NSIS 安装器；用户先不用安装包、PC 只保留 exe 使用，PC 自动更新记入 TODO（未来如做纯 exe 更新，另行设计下载、验签与替换脚本，不在本期）。 |
| D3 | **Android 自建 APK 更新**：Tauri 官方 updater 插件不支持 Android；新增 Kotlin Tauri 插件 `UpdatePlugin.kt` + Rust 包装命令，负责读取当前 `versionName`/`versionCode`、校验 APK 大小/SHA-256、检查「安装未知应用」权限、通过现有 FileProvider 调起系统安装器。 |
| D4 | **检查时机**：Android 应用启动并挂载完成后延迟 3 秒静默检查一次，不阻塞、不弹窗；设置页提供手动「检查更新」。发现更新时在设置页展示，并在底部导航「设置」显示强调色小圆点（`aria-label` 标明有可用更新）；不自动下载、不自动安装，由用户点击确认。不做定时轮询/后台服务。 |
| D5 | **版本号规则**：`package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml` 三处版本必须一致（`MAJOR.MINOR.PATCH`），发布 tag 为 `v<version>`；Android `versionName`/`versionCode` 由 Tauri CLI 按版本生成（当前 `0.1.0 → 1000`、`0.2.0 → 2000`），发布脚本校验三处一致且版本号高于已发布版本，版本号下降/相同拒绝发布。只发布稳定版，不发布 prerelease 到 `latest`。 |
| D6 | **Release 资产与清单**：Android Release 放 arm64 APK 和静态清单 `latest-android.json`；先建 draft 上传全部资产，再取消 draft 发布，保证 `releases/latest/download/...` 只在资产齐全时生效。本期 Release 不产出/不要求 PC 资产。 |
| D7 | **更新包完整性**：Android 校验 `latest-android.json` 中的 `size` 与 `sha256`；下载完成后用 Kotlin 对文件流式算 SHA-256；安装时 Android 系统还会校验 APK 签名与已安装应用一致。清单通过 GitHub HTTPS 获取。 |
| D8 | **数据安全**：更新保留应用数据（同 `applicationId` + 同 release 签名 + 更高 `versionCode`）；下载缓存仅存 `cache/updates/`，应用启动时清理旧 APK。 |
| D9 | **发布方式**：本地发布脚本（Node ESM + `gh` CLI）构建、签名、生成清单并发布；Android keystore 只留在本机/环境变量，不进仓库；暂不接 GitHub Actions。 |
| D10 | **Android 签名切换**：当前手机/模拟器上的 debug APK 与 release APK 签名不同，无法覆盖安装；用户已接受首次切换到 release 签名需先同步/备份手机数据、卸载旧 debug 版再安装新的 release 版，之后才能正常自动更新。 |

## 3. 清单、地址与版本

### 3.1 静态入口

- 清单：`https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest-android.json`
- `latest` 指向 GitHub 上最新一个已发布（非 draft、非 prerelease）的 Release；清单内的 `apkUrl` 指向同 Release 的 tag 资源，避免跨 Release 竞态。

### 3.2 `latest-android.json`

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

- 字段全部必填；`versionName` 为 `MAJOR.MINOR.PATCH`，`versionCode` 为正整数，`sha256` 为 64 位十六进制（允许大写输入，解析后统一小写校验），`size` 为正整数，`apkUrl` 必须为 `https://github.com/qiyue-Y/Tidelog/releases/` 前缀的 HTTPS URL；`notes`/`pubDate` 允许空字符串但字段必须存在。
- 比较规则：**仅比较 `versionCode`**（Android 系统覆盖安装也要求 code 更大）；`remote.versionCode > currentVersionCode` 才提示更新。`versionName` 只用于展示。
- APK 只构建 `arm64-v8a` 一个 ABI；release 构建开启优化/去除调试符号以减小体积，实际大小以构建实测为准。

## 4. 客户端行为

### 4.1 Android 原生与依赖

- `src-tauri/gen/android/app/src/main/AndroidManifest.xml`：新增 `<uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />`。
- `file_paths.xml`：增加 `<cache-path name="updates" path="updates/" />`；通过 `${applicationId}.fileprovider` 生成 content URI。
- 新增 `src-tauri/gen/android/app/src/main/java/com/tidelog/app/UpdatePlugin.kt`（`@TauriPlugin`，由 Rust 插件桥注册，仅 `target_os = "android"` 编译）：
  - `appVersion` → `{ versionName, versionCode }`（`longVersionCode` 优先，低版本回退 `versionCode`）；
  - `installApk(path, sha256, size)` → 校验文件位于 `cacheDir/updates/`、扩展名 `.apk`、存在且大小为 `size`、SHA-256（`java.security.MessageDigest` 流式）等于 `sha256`；校验失败 reject 可读错误；检查 `canRequestPackageInstalls()`（API < 26 视为允许）；未授权返回 `{ status: "permission_required" }`；已授权用 FileProvider + `Intent.ACTION_VIEW`（`application/vnd.android.package-archive`，`FLAG_GRANT_READ_URI_PERMISSION | FLAG_ACTIVITY_NEW_TASK`）调起系统安装器并返回 `{ status: "started" }`；
  - `openInstallSettings` → 打开 `Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES` 的 `package:<applicationId>` 页面并 resolve。
- Rust 下载用现有 `reqwest`（`Response::chunk()`，无需 `stream` feature）+ `tokio`：给 `tokio` 增加 `fs`、`io-util` feature（现有依赖的 feature 调整，2026-12-29 已批准）；不新增 Rust/npm 依赖。下载文件写入 `app_cache_dir()/updates/tidelog-<versionName>-arm64.apk`（先写 `.part`，完成后校验大小再改名）。
- release 签名：`src-tauri/gen/android/app/build.gradle.kts` 增加 `signingConfigs.release`，从仓库外 `keystore.properties`（路径/别名/口令，已加入 `.gitignore`）或环境变量 `TIDELOG_KEYSTORE_PATH` / `TIDELOG_KEYSTORE_PASSWORD` / `TIDELOG_KEY_ALIAS` / `TIDELOG_KEY_PASSWORD` 读取；release 构建必须签名，禁止发布 debug 签名包。

### 4.2 Rust 命令（仅手机注册）

```ts
type AppVersion = { version: string; versionCode?: number };
type AppUpdateInfo = {
  version: string;
  notes: string;
  date?: string;
  size?: number;
  versionCode?: number;
};
type UpdateProgress = { active: boolean; downloaded: number; total: number };
type InstallStatus = "started" | "permission_required";

getAppVersion(): Promise<AppVersion>;
checkAppUpdate(): Promise<AppUpdateInfo | null>; // 手动/自动共用；失败 reject 可读错误
downloadAndroidUpdate(): Promise<void>;          // 流式下载到 cache/updates，大小/哈希在安装前校验
getUpdateProgress(): Promise<UpdateProgress>;    // 下载进度轮询（与同步状态轮询同模式，不新增事件权限）
installAndroidUpdate(): Promise<InstallStatus>;   // 校验 APK 并调系统安装器
openAndroidInstallPermission(): Promise<void>;   // 打开「安装未知应用」系统设置
```

- 所有命令用 `#[cfg(mobile)]` 定义并只加入手机 `invoke_handler`；桌面 handler 不变。非 Android 手机平台返回 `UPDATE_UNSUPPORTED`（本项目只构建 Android）。
- `checkAppUpdate`：先经插件读当前 `versionName`/`versionCode`，`GET` 清单（超时 15s、响应体上限 64 KiB、`error_for_status`），经 `domain::update` 校验后比较 `versionCode`；不大于当前值返回 `null`。
- `downloadAndroidUpdate`：重新拉取清单（避免与检查时清单不一致），要求 `remote.versionCode > currentVersionCode`；流式写 `.part`，节流更新内存中的 `downloaded/total`（前端每 300ms 轮询 `getUpdateProgress`）；完成后检查字节数等于 `size`，改名为最终文件并在内存记录 `path/version/sha256/size`；失败删除 `.part` 并清空进度，返回 `下载失败：…` 可读错误；同一时间只允许一个下载（重复调用返回 `下载正在进行中`）。
- `installAndroidUpdate`：必须已有本次下载完成的缓存记录；调用插件 `installApk` 校验并调起安装器；`permission_required` 时保留下载记录，用户从系统设置返回后再次点击即可。
- 启动时清理 `cache/updates/` 中旧 `.part`/旧版本 APK。
- 错误码统一 `UPDATE_FAILED`，错误文案带「检查更新失败：/下载失败：/安装失败：/更新包校验失败」等可读前缀。

### 4.3 前端与界面

- 新增 `src/api/update.ts`（类型化封装命令）与 `src/mobile/useAppUpdate.ts`（模块级 reactive 状态机，供 `MobileApp.vue` 圆点与 `MobileSettings.vue` 卡片共用）：
  - 状态：`idle / checking / up-to-date / available / downloading / downloaded / permission-required / installing / error`；
  - `currentVersion`/`currentVersionCode`、`info`、`progress`、`error`、`hasUpdate`（发现更新且未安装时为 true）。
- `MobileApp.vue`：挂载完成加载当前版本，延迟 3 秒调用 `checkAppUpdate()`（静默：失败不提示）；底部导航「设置」按钮在 `hasUpdate` 时显示强调色小圆点（`aria-label="有可用更新"`，样式走 `--accent` token）。
- `MobileSettings.vue`：在「设备名」与「局域网同步」之间新增「版本与更新」卡：
  - 标题行「版本与更新」+ 当前版本 `vX.Y.Z（versionCode）`；
  - 空闲/已是最新/失败时显示「检查更新」按钮；发现新版显示 `vX.Y.Z`、大小（格式化 MB）、纯文本更新说明（`white-space: pre-wrap`）与「下载更新」；下载中显示进度文本与进度条、禁用按钮；已下载显示「已下载，可安装」+「安装更新」；
  - `permission_required` 时显示「请允许 Tidelog 安装未知应用」+「去允许安装」按钮（调 `openAndroidInstallPermission()`）；用户从系统设置返回后再次点「安装更新」；
  - 错误原地显示（`m-error`），不弹窗、不自动重试；
  - 固定文案：检查中「正在检查更新…」、最新「已是最新版本」、发现新版「发现新版本 vX.Y.Z」、下载中「正在下载更新… 42%（12.3 MB / 29.1 MB）」、已下载「已下载，可安装」、需要权限「请允许 Tidelog 安装未知应用」。
- 更新下载/检查不阻塞写作、保存与同步；启动静默检查失败不影响任何功能。

## 5. 安全、签名与发布

### 5.1 签名与密钥

- Android release keystore：用 `keytool` 生成 `~/.android/tidelog-release.jks`（仓库外，建议有效期 ≥25 年）；keystore 路径/别名/口令写入本机 `src-tauri/gen/android/keystore.properties`（已忽略）或环境变量。keystore 丢失后已安装客户端无法覆盖更新，只能卸载重装；禁止进仓库/日志/测试夹具。
- Android 包名保持 `com.tidelog.app`；发布版 `versionCode` 严格递增；首次从 debug 版切到 release 版必须卸载旧 debug 应用（D10）。
- 清单与 APK 均从 GitHub HTTPS 下载；APK 的 SHA-256/大小由清单给出并由客户端强制校验；APK 签名由 Android 系统校验与已安装应用一致。

### 5.2 发布脚本（`scripts/release.mjs`）

1. 校验工作区干净、当前分支为 `main`、三处版本一致、tag `v<version>` 尚未发布；校验 `version` 高于 GitHub 上最新 Release（或首次发布）；校验 release keystore 配置存在。
2. 运行门禁（`npm run check:web`、`npm run check:rs`；失败则中止）。
3. 构建 Android arm64 release：加载 keystore，执行 Tauri Android aarch64 release 构建（Windows 下沿用「编译 libtidelog_lib.so → 复制到 jniLibs/arm64-v8a → gradlew assembleArm64Release」流程，脚本封装）；用 `apksigner verify` 确认 APK 已用 release 证书签名；产出/复制为 `Tidelog_<version>_arm64.apk`。
4. 计算 APK 的 `size` 与 `sha256`，生成 `latest-android.json`，校验字段完整。
5. 用 `gh release create v<version> --draft --title "Tidelog v<version>" --notes <notes> <apk> <latest-android.json>` 创建草稿并上传全部资产；确认资产齐全后 `gh release edit v<version> --draft=false` 发布。
6. 输出发布 URL 与校验摘要；脚本不在仓库保存任何密钥、私钥或口令。
7. 支持 `node scripts/release.mjs --dry-run` 只构建并生成 `src-tauri/target/release/android-release/` 下 APK 与清单、不创建 Release，用于本地验收。

### 5.3 首次上线顺序

1. 生成 Android release keystore（仓库外保存，口令由用户保管）。
2. 实现代码并把版本升到 `0.2.0`，发布 `v0.2.0`（首个带更新能力的版本）；手机先同步/备份、卸载旧 debug 版，再手动安装 release arm64 APK。
3. 发布 `v0.2.1`（或下一版本）验证手机自动更新闭环；之后每次发版走发布脚本。

## 6. 代码改动清单（实施时）

| 文件 | 改动 |
|---|---|
| `src-tauri/Cargo.toml`、`Cargo.lock` | `tokio` 增加 `fs`/`io-util` feature（需批准；无新增 crate） |
| `src-tauri/src/domain/update.rs`（新增）、`domain/mod.rs` | Android 清单结构/字段校验、版本名/`versionCode` 比较等纯函数与单测 |
| `src-tauri/src/update_plugin.rs`（新增，仅 Android）、`lib.rs` | Tauri Android 插件注册与调用桥（与 `sync/local_network.rs` 同模式）；手机注册更新命令；启动清理 `cache/updates` |
| `src-tauri/src/commands/update.rs`（新增）、`commands/mod.rs` | `get_app_version`、`check_app_update`、`download_android_update`、`get_update_progress`、`install_android_update`、`open_android_install_permission` |
| `src-tauri/gen/android/.../UpdatePlugin.kt`（新增）、`AndroidManifest.xml`、`file_paths.xml`、`build.gradle.kts` | 版本读取、APK 大小/SHA-256 校验、未知应用安装权限设置、FileProvider 安装 Intent、`REQUEST_INSTALL_PACKAGES`、release signingConfig |
| `src/api/update.ts`、`src/mobile/useAppUpdate.ts`（新增） | 统一更新 API/状态机/进度轮询 |
| `src/mobile/MobileApp.vue`、`src/mobile/MobileSettings.vue`、`src/mobile/mobile.css` | 版本与更新卡、底部导航小圆点、启动静默检查、下载/权限/安装流程 |
| `tests/mobile.html`、`src/api/update.test.ts`（新增） | mock 更新命令与进度；覆盖检查/已是最新/下载/权限/错误/启动不自动安装等状态 |
| `scripts/release.mjs`（新增）、`package.json`、`.gitignore` | 发布脚本与 `release:android` script；忽略 `keystore.properties`、`*.jks` |
| 文档 | 实现后增补 PRD FR、更新 SPEC-009/`AGENTS.md`/`docs/PROGRESS.md`；`SPEC-011` 状态改已实现 |

## 7. 验证与验收

### 7.1 自动/浏览器 mock

- 单元测试：`domain/update.rs` 覆盖 Android 清单字段校验（缺字段、非法 `sha256`、非正整数 `size`、非 GitHub 前缀/非 HTTPS `apkUrl`、非法版本名）、`versionCode` 相等/更低/更高判断、文件名生成。
- `check:web`：新增 `src/api/update.test.ts`；`tests/mobile.html` mock 更新命令与进度，覆盖：启动静默检查发现新版时圆点出现且不改页面、手动检查无更新显示「已是最新版本」、下载进度、安装返回 `permission_required` 显示权限引导、去允许安装、开始安装、错误原地显示且不自动安装；断言无更新时不显示错误、任何路径都不会自动调 `install_android_update`。
- 浏览器截图检查明暗主题与窄屏无溢出（沿用现有 token/布局）。

### 7.2 模拟器 / 真机人工验收

已实测（2026-12-29，API 37 x86_64 模拟器 + 本机临时更新源）：
1. 基线 debug APK v0.1.0（versionCode 1000）安装后保存一条日记；点「检查更新」发现 v0.2.0（显示说明与 199.3 MB），底部导航出现圆点。
2. 下载显示进度（0%→…→199.3 MB）；使用 Node 本地源完成下载；下载失败时原地显示「下载失败：…」并可「重试下载」。
3. 未允许安装未知应用时点「安装更新」显示「请允许 Tidelog 安装未知应用」+「去允许安装」；系统设置页打开成功；授权返回后再点「安装更新」调起 Android 系统安装器「Update this app?」。
4. 点「Update」后 `dumpsys package` 显示 `versionName=0.2.0 versionCode=2000`；重开应用后更新前的日记仍在；设置页显示「当前版本 v0.2.0（2000）」。
5. release 签名构建（`node scripts/release.mjs --dry-run`）通过：arm64 APK 13,783,459 字节、已用 release 证书签名、versionCode 2000、SHA-256 `32304abfd325c90bbfe84a8febad6d5505a00b0e9ebeee580b64831859edb028`；release x86_64 APK 安装后更新卡版本读取与扫描权限弹窗正常（R8 未裁剪 Tauri 插件）。
6. `check:web` 13 文件 51 测试通过；`check:rs` 101 通过 + 1 ignored；`tests/mobile.html` 390×844 / 412×915 PASS（含启动静默检查、已是最新、检查失败、下载失败重试、进度、权限引导、安装）。
7. 2026-12-30 已公开发布 `v0.2.0`（tag 指向 `9b91c90`，非 draft/非 prerelease）：资产 `Tidelog_0.2.0_arm64.apk`（13,783,459 字节、SHA-256 `32304abfd325c90bbfe84a8febad6d5505a00b0e9ebeee580b64831859edb028`）与 `latest-android.json`，公开地址 `https://github.com/qiyue-Y/Tidelog/releases/latest/download/latest-android.json`。

待人工验收（需公开 Release 与真机/已连接设备）：
1. 公开 `v0.2.0`（首个带更新能力的版本），手机先同步/备份、卸载旧 debug 版后手动安装 release arm64 APK；设置页显示当前版本与 `versionCode`。
2. 发布 `v0.2.1` 后：应用启动静默检查（或设置页检查）显示新版、大小（release 约 14 MB）、说明与底部导航圆点；无网络/404 时手动检查显示可读错误。
3. 篡改清单哈希/大小应报「更新包校验失败」且不调安装器；取消系统安装应停留在旧版本，重新启动后清理旧缓存。
4. 真机（arm64）验证完整覆盖升级与数据保留；未授权本地网络权限不影响 GitHub 下载（本地局域网测试源才需要该权限）。
5. 确认桌面端没有任何更新入口/命令，原有桌面功能与 `check:web`/`check:rs` 回归通过。

## 8. 风险与边界

- **GitHub 可达性**：国内网络访问 GitHub Releases 可能慢或失败；检查超时 15s、下载超时/错误提示必须可读，不阻塞启动；不自动重试；首版不引入第三方更新源。
- **GitHub Release `latest` 语义**：`/releases/latest/download/` 只解析已发布且非 prerelease 的最新 Release；draft 资产不可访问。发布脚本必须先上传齐再取消 draft；若清理/删除旧 Release，旧版本客户端检查会失败，需保留至少最新清单资产。
- **Android 无法静默安装**：用户必须确认系统安装器与「未知应用」权限；取消安装会停留在旧版本。Android 系统若允许降级/版本相同则不会触发更新（比较 `versionCode` 严格大于）。
- **签名密钥丢失**：Android keystore 丢失会导致既有安装无法自动升级，只能手动重装；必须仓库外备份，禁止进 Git/日志。
- **APK 体积/流量**：Android release APK 仍可能较大（含字体/库）；清单提供 `size`，由用户决定是否在移动网络下载；不做后台自动下载。
- **数据迁移**：更新后首次启动由现有迁移保证数据结构；不支持自动回滚到旧版本（旧版本可能不识别新迁移），失败需手动重装并从快照恢复。
- **发布流程风险**：本地发布脚本依赖 Node/`gh`/Android SDK/NDK/Gradle 与签名环境；脚本失败后可能留下 draft Release，需人工检查后重跑或删除草稿。

## 9. 待拍板 / 已确认记录

| 编号 | 问题 | 结论 |
|---|---|---|
| F1 | PC 端更新方式 | **挂起（2026-12-29）**：本期不做 PC 更新；以后如做纯 exe 更新再单独立项（需处理可写目录、替换脚本与验签） |
| F2 | 启动时自动检查更新 | **已确认推荐方案**：Android 启动延迟 3 秒静默检查一次 + 设置页手动检查 + 底部导航圆点 |
| F3 | 新增依赖/feature | **已批准**：仅 `tokio` 增加 `fs`/`io-util` feature；不加 `tauri-plugin-updater`、`minisign-verify` 或 npm 插件包（`reqwest::Response::chunk()` 无需 `stream` feature） |
| F4 | Android 首次切换 release 签名 | **已接受**：先同步/备份后卸载旧 debug 版，再装 release 版 |
