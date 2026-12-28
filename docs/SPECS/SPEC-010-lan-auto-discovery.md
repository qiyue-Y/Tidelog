# SPEC-010 局域网同步自动发现（UDP）

| 项 | 值 |
|---|---|
| 状态 | 已实现（2026-12-28；API 37 模拟器端到端验证通过，真机待复测） |
| 版本 | 0.2 |
| 日期 | 2026-12-28 |
| 关联 | `PRD.html` v0.23（FR-08）、`SPEC-008` v0.4、`SPEC-009` v0.7 |
| 平台 | Android 手机（探测方）+ Windows 桌面（应答/接收方） |

本文把同步入口从「手机手输电脑 IP:端口」改为「手机手动点扫描发现附近正在接收的电脑」。发现层采用类似 LocalSend 思路的 **UDP 探测**，但按 Tidelog 固定角色裁剪：桌面只应答、手机只发探测；不引入周期广播、不兼容 LocalSend 协议、不保留手输地址。

参考 LocalSend Protocol v2.2 §3.1：默认 UDP 组播 `224.0.0.167:53317`，使用 `224.0.0.0/24` 是因为部分 Android 设备拒绝其他组播组；手机/桌面发现报文为 JSON，响应可用 HTTP `/register` 或 UDP 兜底。本文只借用「UDP 组播组 + JSON 探测/应答 + 子网兜底」思路，不使用其 HTTP register 回调（手机不监听得保持角色固定）。

## 1. 已确认决定

| # | 决定 |
|---|---|
| D1 | **角色不变**：桌面只在「开启接收」期间监听 UDP 并单播应答；手机只发探测、收应答；桌面不主动扫描/连接，手机不监听 HTTP/UDP 服务、不做周期广播。 |
| D2 | **不保留手输地址**（2026-12-27 用户决定）：删除手机端地址输入框、手动连接按钮、`last_addr` 预填及所有「在手机上输入 IP」提示；同步入口只来自扫描结果。 |
| D3 | **UDP 发现**（2026-12-27 用户确认）：组播组 `224.0.0.167`、UDP 端口 `47831`、TTL=1；桌面单播回应请求来源 `IP:port`，手机用**源 IP + 响应 `port`** 组成 `host:port`。 |
| D4 | **三层探测**（2026-12-27 用户确认）：手机扫描同时发 ① UDP 组播 ② UDP 广播（`255.255.255.255` + 各接口子网广播）③ 本机子网单播扫描（≤1024 个地址，/24 约 254 包）；任一通道可达即可发现，降低路由器屏蔽组播的影响。 |
| D5 | **移除 mDNS**：桌面不再注册 `_tidelog._tcp.local.`；从 `Cargo.toml` 移除未再使用的 `mdns-sd` 依赖（2026-12-27 用户批准）；不新增 Rust/npm 依赖。 |
| D6 | **不新增 Android 权限**：`ACCESS_LOCAL_NETWORK` 已有；Android 17 上改为点「扫描附近电脑」时经 Tauri Android 插件 `LocalNetworkPlugin` 检查/申请运行时权限（首次弹系统框，拒绝返回可读错误；不再在 App 启动时提前弹），`MainActivity` 不再直接申请；手机只发组播/广播并收单播，不需要 `MulticastLock`；若真机发现组播发送被厂商过滤，由广播/单播扫描兜底，仍不通再评估 `CHANGE_WIFI_MULTICAST_STATE`。 |
| D7 | **协议与配对不变**：发现报文只含设备名/ID/协议版本/端口，不含日记数据；首次仍 6 位码配对 + Argon2id + XChaCha20-Poly1305；不自动配对、不自动同步、不自动重试。 |
| D8 | **扫描由用户手动触发**（2026-12-28 用户决定）：进入设置页/同步卡不自动扫描；初始显示「尚未扫描」与「扫描附近电脑」按钮；点按钮才申请权限并发探测，扫描过后按钮为「重新扫描」。 |

## 2. 发现协议

### 2.1 常量

```rust
pub const DISCOVERY_PORT: u16 = 47831;
pub const DISCOVERY_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 167);
pub const DISCOVERY_TTL: u32 = 1;
pub const DISCOVERY_MAX_PACKET_BYTES: usize = 1024;
pub const DISCOVERY_SCAN_TIMEOUT_MS: u64 = 2500;
pub const DISCOVERY_PROBE_INTERVAL_MS: u64 = 400;
pub const DISCOVERY_MAX_SWEEP_HOSTS: u32 = 1024;
```

### 2.2 报文（UTF-8 JSON，明文，单包 ≤1 KiB）

手机 → 组播/广播/子网各 IP:47831：

```json
{
  "app": "tidelog",
  "kind": "discover",
  "proto": 1,
  "schemaVersion": 4,
  "deviceId": "<手机 deviceId>"
}
```

桌面 → 请求来源 IP:port（单播）：

```json
{
  "app": "tidelog",
  "kind": "announce",
  "proto": 1,
  "schemaVersion": 4,
  "deviceId": "<桌面 deviceId>",
  "deviceName": "书房电脑",
  "port": 47821
}
```

- `port` 为桌面当前实际监听的 TCP 同步端口（47821–47830，占用顺延）；手机必须校验 `1..=65535` 并用 UDP 源 IP 组装 `addr`，**不信任报文内任何 IP 字段**。
- 文字段校验：`app == "tidelog"`、`kind` 匹配、`proto == 1`、`schemaVersion == 4`、`deviceName` 去空白 1..=40 字；否则忽略。
- 桌面拒绝大于 1 KiB、非 JSON 或缺字段的包；不回错误包。
- 手机收到 `discover` 回显或自身 `deviceId` 时忽略；按 `deviceId` 去重；源 IP 必须属于本机某个非回环 IPv4 的同子网。

### 2.3 时序与生命周期

- **桌面**：`start_sync_listen` 在 TCP 端口确定后绑定 `0.0.0.0:47831` UDP 并启动应答任务；对每个非回环 IPv4 接口尝试 `join_multicast_v4(224.0.0.167, iface_ip)`（单个接口失败记录日志、不阻塞，广播/单播仍可收）。收到合法 `discover` → `touch_activity()` 刷新 3 分钟空闲计时 → 单播回 `announce`。`stop_sync_listen` / 离开设置页 / 空闲 3 分钟 / 退出 → 关闭 UDP 任务并退出组播组。**桌面不主动发任何发现包。**
- **手机**：每次用户点扫描创建临时 UDP socket（绑定 `0.0.0.0:0`、`SO_BROADCAST=true`、非阻塞）：
  0. 先调用 Android 插件 `ensurePermission`：API < 37 直接通过；API 37 未授权时弹系统权限框，允许后继续、拒绝则返回 `SYNC_FAILED` 可读错误且不发送探测；
  1. 立即发送一次 UDP 组播（`224.0.0.167:47831`，使用系统默认组播接口）、`255.255.255.255:47831`，并对各非回环 IPv4 接口发送其子网广播与子网单播扫描（同网段接口按网络地址+掩码去重，避免 eth0/wlan0 重复扫描）；
  2. 首波发送完成后开始计时，400ms 后再发一轮组播 + 广播（单播扫不重复）；
  3. 非阻塞收包直到首波后 2500ms 截止；返回去重后的设备列表（按 `deviceName`、`deviceId` 排序）。发送阶段遇到 `WouldBlock` 重试一次，避免模拟器/慢设备上首波耗时超过收集窗口导致漏收应答。
  - 子网单播扫描：按 `if-addrs` 的 IPv4 + netmask 计算网络地址/广播地址；仅当主机数 ≤1024（如 /24 的 254 台）时扫描，排除网络地址、广播地址、本机；主机数过大跳过该接口的单播扫描（仍发组播/广播）。
  - 单次扫描结束 socket 关闭；不监听、不后台常驻、不自动重复扫描；重复由用户点「重新扫描」。
- 桌面「开启接收」时若 UDP 47831 绑定失败（被占用），返回 `SYNC_FAILED`（清掉已启动的 TCP 监听），界面可读提示；手机端若 socket 绑定/发送出现权限错误，返回 `SYNC_FAILED` 可读文案（如未授予本地网络权限）。

## 3. 命令与类型（仅手机端新增）

```ts
type SyncDiscoveredPeer = {
  deviceId: string;
  deviceName: string;
  addr: string; // 源 IP + announce.port
  proto: number;
  schemaVersion: number;
};

ensureLocalNetworkPermission(): Promise<void>; // 仅手机端注册；Android 17 未授权时弹系统框，拒绝则 reject 可读错误
scanSyncPeers(): Promise<SyncDiscoveredPeer[]>; // 仅手机端注册；无结果返回 []，网络/权限错误 reject
```

- Rust `commands::sync::scan_sync_peers` 与 `ensure_local_network_permission` 用 `#[cfg(mobile)]` 定义并只加入手机 `invoke_handler`；桌面端不注册、不新增扫描命令。
- Android 插件：`sync/local_network.rs` 注册 `com.tidelog.app.LocalNetworkPlugin`（Kotlin，`@TauriPlugin` 声明 `ACCESS_LOCAL_NETWORK` 别名 `localNetwork`，`@Command ensurePermission`）；仅 `target_os = "android"` 编译注册。`MainActivity` 不再在启动时申请权限。
- `request_pair(addr)` / `preview_sync(addr?)` / `run_sync(addr?, confirmed)` 契约不变；`addr` 只来自 `scanSyncPeers()` 结果，手机 UI 不再提供手输入口。
- `get_sync_state` 的 `addresses` / `sync_peers.last_addr` 仅为协议兼容与排查保留；手机 UI 不再显示或预填，桌面 UI 不再展示地址清单和「输入本机地址」提示。
- 发现不写数据库、不改 `sync_peers`；只有配对成功后才写 peer/key。

## 4. 手机端页面（`MobileSettings.vue`）

- **删除**：`电脑地址` 输入框、「连接并配对」手动按钮、`lastAddr` 预填、页面「先在电脑设置页…输入本机地址」类文案、进入页面自动扫描。
- 进入「局域网同步」卡不自动扫描，显示「尚未扫描。点『扫描附近电脑』查找…」与「扫描附近电脑」按钮；点击后先 `ensureLocalNetworkPermission()` 再 `scanSyncPeers()`：
  - 权限被拒：显示可读错误「未允许访问本地网络，无法扫描附近电脑；可在系统设置中开启」，保持未扫描态与「扫描附近电脑」按钮；
  - 扫描中：「正在扫描附近电脑…」，按钮禁用并显示「扫描中…」；
  - 有结果：设备卡片列表（设备名；未配对按钮「配对」，已配对按钮「立即同步」）；配对/同步直接用该行 `addr`；按钮变「重新扫描」；
  - 无结果：「未发现可同步的电脑，请确认电脑端已点『开启接收』且在同一 Wi-Fi」+「重新扫描」；
  - 扫描失败：可读错误 + 按钮回到可点状态，保留已有列表；不自动重试。
- 配对：点未配对设备「配对」→ `request_pair(peer.addr)` → 沿用 6 位码/等待确认/成功/失败/过期/取消。
- 已配对：点扫描到对应对端行的「立即同步」→ `preview_sync(peer.addr)` → 大传输确认（如需）→ `run_sync(peer.addr, confirmed)`；若已配对但本次未扫描到对端，显示未发现提示 + 重新扫描，不显示同步按钮。
- 不保留任何手动填写地址/端口的输入控件（包括隐藏折叠入口）。

## 5. 桌面端页面（`App.vue`）

- 交互不变（仍只有「开启接收/停止接收」）；**更新文案**：
  - 未开启：「桌面只接收手机发起的同步：开启后可在手机设置页点『扫描附近电脑』找到本机。」
  - 开启中：「正在接收，等待手机扫描；同步只能由手机发起。若手机扫不到，请确认 Windows 防火墙已放行 UDP 47831。」；不再显示「本机地址（在手机上输入，点击复制）」按钮和绿色「请在手机端输入：IP」文案。
- `get_sync_state.addresses` 字段保留（接口兼容/排查），桌面 `App.vue` 不再渲染。

## 6. 代码改动清单

| 文件 | 改动 |
|---|---|
| `src-tauri/src/sync/mod.rs` | 增加发现常量、`SyncDiscoveredPeer`；移除 `SERVICE_TYPE` |
| `src-tauri/src/sync/discover.rs`（新增） | 报文编解码/校验、同子网判断、子网扫描地址生成（≤1024 限制）、非阻塞探测/收包、同子网去重、UDP 应答任务、手机 `scan_peers`；纯函数与回环 UDP 单测 |
| `src-tauri/src/sync/local_network.rs`（新增，仅 Android）、`src-tauri/gen/android/.../LocalNetworkPlugin.kt`（新增） | Tauri Android 插件包装 `ACCESS_LOCAL_NETWORK` 运行时申请：点扫描时检查/弹窗/拒绝返回可读错误；`MainActivity.kt` 移除启动时权限申请 |
| `src-tauri/src/sync/runtime.rs` | 删除 `start_mdns`/`mdns` 句柄；`ListenerHandle` 改为持 UDP 应答任务关闭句柄；`start_sync_listen` 绑定 UDP 47831 失败回滚 TCP；停止/`on_serve_end`/`take_if_idle` 同步关闭 UDP |
| `src-tauri/src/commands/sync.rs`、`lib.rs` | 新增仅 `#[cfg(mobile)]` 的 `scan_sync_peers`、`ensure_local_network_permission` 并只注册手机端；Android 注册 `local-network` 插件；桌面 handler 不变 |
| `src-tauri/Cargo.toml` | 移除 `mdns-sd`（用户已批准） |
| `src/api/sync.ts` | 增加 `SyncDiscoveredPeer`、`scanSyncPeers()`、`ensureLocalNetworkPermission()` |
| `src/mobile/MobileSettings.vue`、`src/mobile/mobile.css` | 删除手输地址；手动扫描（初始「扫描附近电脑」、扫描后「重新扫描」）、权限错误态、设备列表、空态；配对/同步改从列表设备取 `addr` |
| `src/App.vue` | 桌面同步卡文案与地址展示调整（见 §5） |
| `tests/mobile.html` | mock `ensure_local_network_permission`/`scan_sync_peers`；覆盖进入设置不扫描、点按钮先权限后扫描、权限被拒错误态、点选配对/同步、空态+重新扫描、断言无地址输入框/手动连接按钮 |
| `tests/sync-card.html` | 移除 `.sync-addr` 断言，改为监听提示/无手输文案与发起命令禁用断言 |
| 文档 | 实现后更新 `PRD.html` FR-08（去掉手输地址硬要求，改为手动扫描发现）、`SPEC-008` D3/§4.1/§5/§6/§8、`SPEC-009` D5/§2.2/§3/§4.3/§6/§7、`AGENTS.md` 决定 28、`docs/PROGRESS.md` |

## 7. 验证

- `npm run check:rs`：发现报文解析/过滤/去重、同子网匹配、/24 子网扫描地址（排除网络/广播/自身）、>1024 主机跳过扫描、回环 UDP `discover → announce` 单测；本机实网卡 `scanner_discovers_local_responder`（`#[ignore]`，手动 `--ignored`）验证扫描→应答。
- `npm run check:web`：类型/单测/构建通过；`tests/mobile.html` 390×844、412×915 明暗 PASS，断言进入设置不扫描、点按钮先申请权限再扫描、权限被拒错误态、无 `电脑地址` 输入框/`连接并配对` 手动按钮；`tests/sync-card.html` PASS。
- **Android 17（API 37）模拟器验收**（2026-12-28 实测）：
  - 全新安装启动不弹权限框；进设置不自动扫描，显示「尚未扫描」与「扫描附近电脑」；
  - 点「扫描附近电脑」弹系统权限框（`Allow Tidelog to find, connect to, and determine the relative position of nearby devices?`）；点「DON’T ALLOW」显示可读错误且保持未扫描态；再次在系统设置授权后点扫描可恢复；
  - 点「ALLOW」后约 2.7–3s 发现宿主机桌面端（`10.0.2.2:47821`），显示设备名与「配对」；配对码在桌面输入确认后显示配对成功与「立即同步」；
  - 点「立即同步」显示「已合并 N 条，冲突 M 条」；模拟器写入 1 条正文同步后桌面今天页可见；
  - 桌面 3 分钟空闲自动关闭 UDP 后重新扫描显示未发现空态，桌面重新「开启接收」后恢复发现。
- Android：`cargo check --target aarch64-linux-android`、x86_64/arm64 debug APK 构建通过。
- **Windows 防火墙**：开发/测试机为 `tidelog.exe` 增加 UDP 47831 入站允许规则（`netsh advfirewall` 或按提示授权；UAC，尚未完成）。`start_sync_listen` 监听时检查 `netstat`/UDP 监听状态。
- **真机 + 桌面隔离实例验收（待复测）**：
  1. 桌面点「开启接收」；手机设置页点「扫描附近电脑」，出现电脑名，页面无任何地址输入框；点「配对」显示 6 位码 → 桌面输入确认 → 手机显示配对成功。
  2. 手机点「立即同步」→ 双方同步成功（如手机已有数据应显示合并条数，桌面今天页可见）。
  3. 桌面停止接收/关闭监听后，手机「重新扫描」显示未发现空态与「重新扫描」按钮，无手输地址入口。
  4. 检查三种探测通道至少一种生效（组播/广播/单播扫描）；若真机仅部分通道可用记录实测结果。
- 回归：桌面端「开启接收」的 3 分钟空闲自动关闭、角色隔离断言（桌面不调用发起命令、手机不注册接收命令）仍通过。

## 8. 风险与边界

- **AP 隔离/访客网络/VLAN**：同网段客户端之间互不通信时，组播/广播/单播扫描全部无效；此时同步本身也不可达，无协议可解。
- **Windows 防火墙/Huorong**：UDP 47831 入站未放行时，手机扫描为空；开发/安装需放行，桌面提示排查。
- **Android 17 本地网络权限**：`ACCESS_LOCAL_NETWORK` 未授权时 UDP 扫描会被拦；点「扫描附近电脑」时申请，首次拒绝弹窗后系统可能不再弹（`USER_FIXED`），错误文案提示到系统设置开启，授权后重新点扫描恢复。
- **扫描开销**：一次扫描约 250–500 个小 UDP 包；仅用户点「扫描附近电脑」/「重新扫描」触发，无后台扫描/周期广播。模拟器 API 35 无本地网络权限；API 37 镜像已用于端到端验收。
- **安全**：UDP 发现明文、设备名未认证，可能被同网段伪造；不暴露日记内容，首次配对仍以 6 位码 + Argon2id + 加密信封为安全边界；手机以 UDP 源 IP + 响应端口为准并校验同子网。
- **多网卡/虚拟网卡**：桌面忽略单接口组播加入失败；手机按本机各非回环 IPv4 子网过滤应答；虚拟网卡地址不应出现在列表。
- **未做**：不做 LocalSend 协议兼容、不做跨子网/VLAN 发现、不做常驻广播、不做手动兜底（2026-12-27 用户决定）。
