# SPEC-010 局域网同步自动发现

| 项 | 值 |
|---|---|
| 状态 | 草案 v0.1（2026-12-27，待确认） |
| 版本 | 0.1 |
| 日期 | 2026-12-27 |
| 关联 | `PRD.html` v0.22（FR-08）、`SPEC-008` v0.3、`SPEC-009` v0.5 |
| 平台 | Android 手机（发现方）+ Windows 桌面（接收/被发现的应答方） |

## 1. 目标与决定

把同步入口从「手机手输电脑 IP:端口」改为「进入同步卡自动扫描附近正在开启接收的电脑，点选后配对/同步」，体验接近 LocalSend；同步协议、加密和配对码流程不变。

| # | 决定 |
|---|---|
| D1 | **角色不变**：桌面只接收、只广播服务；手机只发起、只扫描；桌面不浏览/不发起，手机不监听。 |
| D2 | **不保留手动输入地址**（2026-12-27 用户决定）：移除手机端 `电脑地址` 输入框、`连接并配对` 手动按钮、`last_addr` 预填与相关提示；同步入口只来自扫描结果。 |
| D3 | **发现方式：mDNS 浏览**。桌面 `start_sync_listen` 时继续注册 `_tidelog._tcp.local.`；TXT 补 `schemaVersion=4`（现有 `deviceId`/`deviceName`/`proto` 保留）；手机端用 Rust `mdns-sd` 浏览，只在同步卡可见时扫描。 |
| D4 | **生命周期**：桌面监听停止/空闲 3 分钟/退出时注销 mDNS；手机进入设置页同步卡自动扫描一次（约 2.5 秒），提供「重新扫描」，离开设置页即停止扫描；不后台常驻、不自动重试。 |
| D5 | **地址解析**：手机端从 mDNS 解析 IPv4 列表，过滤自己与 `proto/schemaVersion` 不匹配项，**只保留与本机某个非回环 IPv4 同子网的地址**（排除 WSL/WireGuard/虚拟网卡地址），同 `deviceId` 去重；SRV 端口拼成 `host:port`。 |
| D6 | **Android 权限**：已有 `ACCESS_LOCAL_NETWORK`（API 37 运行时申请）；新增普通权限 `CHANGE_WIFI_MULTICAST_STATE`，`MainActivity` 在 `onResume` 获取 `WifiManager.MulticastLock`、`onPause` 释放，保证手机能收到 mDNS 组播。 |
| D7 | **新增命令仅手机端注册**：`scan_sync_peers(): Promise<SyncDiscoveredPeer[]>`；桌面端不注册、不新增扫描入口。`request_pair`/`preview_sync`/`run_sync` 仍收 `addr` 参数，但 `addr` 只由扫描结果传入，不再来自用户输入。 |
| D8 | **不新增依赖**：复用 `mdns-sd`、`if-addrs`；不加 Android 原生 NsdManager 插件，不改 Windows 桌面 UI 交互（桌面仍只有「开启接收/停止接收」）。 |
| D9 | **首版只用 mDNS**；若真机/路由器实测 mDNS 组播被屏蔽，再补 LocalSend 式 UDP 组播/广播兜底（另评估 UDP 端口与防火墙规则）；不把手输地址加回来。 |

## 2. 数据与命令

```ts
type SyncDiscoveredPeer = {
  deviceId: string;
  deviceName: string;
  addr: string;          // 如 192.168.1.107:47821，由 mDNS SRV + 同子网 IPv4 得出
  proto: number;         // 必须为 1
  schemaVersion: number; // 必须为 4
};

scan_sync_peers(): Promise<SyncDiscoveredPeer[]>; // 仅手机端；浏览器 mock 也按此契约
```

- 桌面广播 TXT：`deviceId`、`deviceName`、`proto=1`、`schemaVersion=4`；实例名沿用 `tidelog-<deviceId 前 8 位>`。
- 扫描命令内部流程：启动 `mdns-sd` browse → 收集 `ServiceResolved` → 过滤/转换 → 等待最多 2.5 秒 → 停止 browse → 返回按 `deviceName`/`deviceId` 排序的列表；不访问数据库、不发同步请求。
- 安全边界：mDNS 只暴露设备名/ID/协议版本/端口，不传日记正文与密钥；首次仍必须 6 位码配对 + Argon2id + XChaCha20-Poly1305；未配对前不推送数据。

## 3. 手机端页面与交互（`MobileSettings.vue`）

- 移除：电脑地址输入框、手动「连接并配对」按钮、`lastAddr` 预填及「先在电脑输入地址」类文案。
- 进入设置页同步卡自动调用 `scanSyncPeers()`：
  - 扫描中：显示「正在扫描附近电脑…」，按钮禁用。
  - 有结果：列出设备卡片（设备名 + 可选地址小字）；未配对显示「配对」，已配对显示「立即同步」。
  - 无结果：显示「未发现可同步的电脑，请确认电脑端已点『开启接收』且在同一 Wi-Fi」，提供「重新扫描」按钮。
  - 扫描失败：显示可读错误（复用 `errorMessage`），不移除已有列表，可重新扫描。
- 配对：点击设备「配对」→ 用该设备 `addr` 调 `request_pair` → 沿用现有逻辑显示 6 位码/等待桌面确认/成功或失败/过期/取消。
- 已配对后的同步：点击「立即同步」→ 用扫描到的 `addr` 走 `preview_sync` / `run_sync`；成功后刷新「上次同步」；扫描没发现时隐藏同步按钮并提示重新扫描。
- 不自动配对、不自动同步、不自动反复扫描；所有同步入口只从扫描列表进入。
- 桌面端 `App.vue` 同步卡无需改交互（仍只有「开启接收/停止接收」和本机地址展示）；本机地址可保留用于排查，但不再是手机端输入来源。

## 4. 改动文件

| 文件 | 改动 |
|---|---|
| `src-tauri/src/sync/mod.rs` | 增加 `SyncDiscoveredPeer` 结构；常量/协议版本复用 |
| `src-tauri/src/sync/discover.rs`（新增） | mDNS browse、TXT 解析、同子网过滤、去重、2.5s 聚合；纯函数单元测试 |
| `src-tauri/src/sync/runtime.rs` | 桌面 mDNS TXT 增加 `schemaVersion=4`；保持只注册不浏览 |
| `src-tauri/src/commands/sync.rs` + `lib.rs` | 新增仅 `#[cfg(mobile)]` 的 `scan_sync_peers` 并只注册到手机 `invoke_handler` |
| `src-tauri/gen/android/app/src/main/AndroidManifest.xml` | 增加 `CHANGE_WIFI_MULTICAST_STATE` |
| `src-tauri/gen/android/app/src/main/java/com/tidelog/app/MainActivity.kt` | `onResume`/`onPause` 持有/释放 `MulticastLock`；保留 `ACCESS_LOCAL_NETWORK` 申请 |
| `src/api/sync.ts` | 新增 `SyncDiscoveredPeer`、`scanSyncPeers()` |
| `src/mobile/MobileSettings.vue` + `mobile.css` | 删除手输地址；新增自动扫描、设备列表、重新扫描、空态/错误态；配对/同步改从列表设备取 `addr` |
| `tests/mobile.html` | mock `scan_sync_peers`；覆盖进入自动扫描、点击配对、配对码/确认、立即同步、空态+重新扫描、无手输输入框、不自动重试 |
| 文档 | 实现后同步 PRD FR-08（去掉手动输入地址硬要求）、SPEC-008 D3/§4.1/§6、SPEC-009 D5/§4.3/§7、AGENTS 决定 28、PROGRESS |

## 5. 验证

- `npm run check:rs`：新增发现过滤/去重/同子网匹配纯函数单测；`scan_sync_peers` 仅手机端注册（桌面不暴露）。
- `npm run check:web`：前端类型/单测/构建通过；`/tests/mobile.html` 在 390×844、412×915 明暗主题 PASS；断言无地址输入框、无手动连接按钮。
- Android：`cargo check --target aarch64-linux-android` 与 arm64 debug APK 构建通过；安装到 Redmi 真机（Android 17，已授权 `ACCESS_LOCAL_NETWORK`）。
- 真机 + 隔离桌面实例实测：桌面点「开启接收」→ 手机进入同步卡自动出现电脑 → 点配对 → 手机显示 6 位码 → 桌面输入确认 → 点立即同步 → 双方显示成功；关闭桌面接收后重新扫描为空态；不出现任何手输地址入口。
- 模拟器 API 35 可测 UI/扫描空态；mDNS 跨模拟器 NAT 可能发现不了宿主机，以真机+桌面实测为准。

## 6. 风险与边界

- 路由器/AP 屏蔽组播（mDNS）或 Windows 防火墙拦截 UDP 5353 时，手机将显示「未发现」且没有手输地址兜底；首版按用户决定不保留手输，若真机实测出现该情况再加 UDP 广播/组播兜底（D9）。
- 桌面监听 3 分钟空闲会自动停止并注销 mDNS，手机需在桌面处于「停止接收/正在接收」状态时扫描。
- mDNS 广播的设备名未认证，可能被局域网伪造；配对码与后续加密仍是安全边界。
- 首版不解决跨 VLAN/跨子网发现；手机只有同一 Wi-Fi 子网可发现。
