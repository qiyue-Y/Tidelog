# SPEC-008 局域网同步（M7）

| 项 | 值 |
|---|---|
| 状态 | 已确认（2026-12-25，§10 已拍板；同日按用户决定收紧同步角色：桌面只接收、手机只发起；2026-12-28 自动发现改由 SPEC-010 UDP 实现，手机手动点扫描并在点扫描时申请 Android 17 本地网络权限，移除手输地址与 mDNS） |
| 版本 | 0.5 |
| 日期 | 2026-12-28 |
| 关联 | `PRD.html` v0.23（FR-08）、`SPEC-001` v0.23 §3.1 / §7、`SPEC-009` v0.8、`SPEC-010` v0.2 |
| 平台 | Windows 桌面端（只接收同步请求）；Android 端（只发起同步，见 SPEC-009） |

本文把 `PRD` FR-08 与 `SPEC-001` §7 的同步契约落成可实现的桌面端方案：两台设备在同一局域网里「见面即同步」，不设中心服务器、不做实时同步。PRD 是产品行为的唯一事实源；本文与 PRD 冲突时以 PRD 为准并回改本文。Android 客户端单独见 `SPEC-009`。

## 1. 范围与已对齐决定

| # | 决定 |
|---|---|
| D1 | 启用 PRD FR-08（原 P2）。**角色固定不可颠倒：桌面端 = 接收方/应答方（B），只负责接收同步请求；手机端 = 发起方（A），只负责请求同步。** 桌面端包含接收服务 + 合并 + 设置页接收卡；Android 客户端见 SPEC-009。最多两台设备；Rust 单测中双数据目录 A/B 只用于协议与合并验证，不构成桌面端产品入口。 |
| D2 | 「见面即同步」：不后台常驻监听、不自动定时重试。用户在**桌面端**设置页「局域网同步」卡点「开启接收」后本机启动临时 HTTP 服务（TCP 47821–47830）与 UDP 自动发现应答（47831）；3 分钟无请求或离开设置页/停止/退出即关闭；由**手机端**手动点「扫描附近电脑」发现桌面并发起配对与同步（SPEC-010）；设备不在同一 Wi-Fi、桌面没开接收都不算错误，只显示未发现/连接失败。 |
| D3 | 自动发现与地址：手机端在同步页手动点「扫描附近电脑」后，通过 UDP 三层探测发现桌面（组播 `224.0.0.167:47831` + 广播 + 本机子网单播扫描，详见 SPEC-010），**不提供手动输入 IP/端口**；桌面端只在监听时响应该探测并单播回应，不浏览/不连接对端；`sync_peers.last_addr` 仅作协议内部记录，不在界面预填或展示。 |
| D4 | 首次配对：**手机端（发起方 A）**显示 6 位数字码（5 分钟过期、连续 5 次错误作废）；**桌面端（接收方 B）**输入确认；双方用 `Argon2id(6 位码, salt = 排序后的两个 deviceId 拼接)` 派生同一把 32 字节密钥；之后所有数据请求用 `XChaCha20-Poly1305` 加密。密钥不落明文、不进数据库/日志/导出。 |
| D5 | 合并以「整行」为单位，不拆字段。两端各自并发修改同一行时，较晚修改的一版胜出；落败的一版原样写入 `conflict_copies`（冲突副本，可在界面查看与切回），不丢弃、不拼接。时间相同则比较 `origin_device` 字典序，大者胜。 |
| D6 | 传输中断：每批（≤200 行且 ≤1 MiB）在一个事务内合并并推进游标；已提交批次有效，未提交整批回滚，下次从游标续传，不产生半行、不重复应用。 |
| D7 | 版本差异过大：先显示预计传输量（行数与字节数）由用户确认后再开始。阈值 `LARGE_SYNC_BYTES = 1 MiB`（双向合计），可调。 |
| D8 | 数据模型调整（本轮关键）：`entries` 与 `summaries` 改确定性主键；`thread_aliases` 增加行 id / 同步列 / 软删除；`merge_logs` 增加同步列；`plan_days` 不同步，**计划每日继承只在桌面端执行**（Android 端从不调用 `get_plan`，避免两端各自继承出重复待办）。详见 §2。 |
| D9 | 本轮不做：实时同步、后台常驻监听、云中转、超过两台设备、TLS/证书、字段级合并、CRDT、按表选择性同步。 |
| D10 | 新增依赖待用户批准（§8）：`axum`、`tokio`、`argon2`、`chacha20poly1305`、`if-addrs`（`mdns-sd` 已于 2026-12-28 按 SPEC-010 移除）。复用已有 `reqwest` / `getrandom`。 |

## 2. 数据模型与迁移 `0004_sync.sql`

### 2.1 同步表清单与行身份

参与同步的表都必须有稳定、可跨设备收敛的行身份 `id`，以及 SPEC-001 §3.1 的同步字段（`version_id` / `base_version_id` / `updated_at` / `origin_device` / `seq` / `deleted_at`）。

| 表 | 行身份 `id` | 现状 | 本轮处理 |
|---|---|---|---|
| `threads` | 原 UUID | 已有同步字段 | 不变 |
| `entries` | `'e-' \|\| log_date`，如 `e-2026-12-25` | 原随机 UUID，且 `log_date UNIQUE` | 改确定性 id；迁移重写旧行并同步改子表引用 |
| `tasks` | 原 UUID | 已有同步字段 | 不变 |
| `thread_mentions` | 原 UUID | 已有同步字段 | 不变 |
| `summaries` | `'s-' \|\| kind \|\| '-' \|\| period_start \|\| '-v' \|\| version`，如 `s-week-2026-12-21-v1` | 原随机 UUID，且 `UNIQUE(kind, period_start, version)` | 改确定性 id；迁移重写旧行 |
| `plan_items` | 原 UUID | 已有同步字段 | 不变 |
| `thread_aliases` | `'ta:' \|\| thread_id \|\| ':' \|\| alias` | 复合主键 `(thread_id, alias)`，无同步字段，删除是硬删 | 重建表：`id TEXT PRIMARY KEY` + 同步字段 + `deleted_at`；删除改软删 |
| `merge_logs` | 原 UUID | 无同步字段 | 重建/加列并回填历史行；`undone_at` 变化时刷新同步字段 |
| `plan_days` | — | 无同步字段 | **不同步**；仅桌面端使用（D8） |
| `conflict_copies` | — | 本地表（0001 已有） | 不同步 |
| `sync_peers` | — | 新增 | 本机对端、游标与上次地址（§2.3） |

为什么 `entries` / `summaries` 要改确定性 id：`entries.log_date UNIQUE` 与 `summaries UNIQUE(kind, period_start, version)` 是业务唯一键。若两台设备离线各自新建同一天日记或同一周摘要，随机 id 不同，按 id 合并会撞唯一约束；若保留两个随机 id 又要重映射子表（`tasks.entry_id`、`thread_mentions.entry_id`）。改成确定性 id 后，同一逻辑行在两端天然是同一个 `id`，直接套用统一合并规则，引用无需重映射。

### 2.2 迁移内容

已发布迁移不改；新增 `0004_sync.sql` 并在 `db/mod.rs` 增加 `schemaVersion = 4` 的升级分支。涉及主键重写与表重建，按 SQLite 推荐流程在一个事务内完成：迁移连接临时 `PRAGMA foreign_keys = OFF` → 建/搬/删/改名 → `PRAGMA foreign_key_check` 为空 → 恢复 `PRAGMA foreign_keys = ON` → 提交。

1. `entries` 重写 id：先在 `entries` 仍是旧 id 时改子表引用——`tasks.entry_id`、`thread_mentions.entry_id` 改为 `'e-' || (SELECT log_date FROM entries WHERE id = 旧 entry_id)`；再把 `entries.id` 改为 `'e-' || log_date`。没有其他表引用 entry id。
2. `summaries` 重写 id：`'s-' || kind || '-' || period_start || '-v' || version`；无子表引用。
3. `thread_aliases` 重建：

```sql
CREATE TABLE thread_aliases_new (
  id              TEXT PRIMARY KEY,
  thread_id       TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  alias           TEXT NOT NULL,
  created_at      TEXT NOT NULL,
  version_id      TEXT NOT NULL,
  base_version_id TEXT,
  updated_at      TEXT NOT NULL,
  origin_device   TEXT NOT NULL,
  seq             INTEGER NOT NULL,
  deleted_at      TEXT
);
```

   旧行按 `id = 'ta:' || thread_id || ':' || alias` 迁移，同步字段在 Rust 侧回填：`version_id` 新 UUID、`origin_device = meta.deviceId`、`seq = next_seq`、`updated_at = created_at`、`deleted_at = NULL`。应用层（`db/threads.rs`）改为：新增别名用确定性 id `INSERT`；若同 id 行已软删则 `UPDATE` 清 `deleted_at` 并刷新同步字段；移除别名写 `deleted_at`（不硬删）；所有读取过滤 `deleted_at IS NULL`。`id` 唯一已覆盖 `(thread_id, alias)`，不再另设唯一索引。
4. `merge_logs` 重建并增加 `version_id`、`base_version_id`、`updated_at`、`origin_device`、`seq`、`deleted_at`；历史行回填：`updated_at = created_at`、`version_id` 新 UUID、`origin_device = meta.deviceId`、`seq = next_seq`。撤销合并更新 `undone_at` 时同时刷新同步字段与 `seq`。
5. 新建 `sync_peers`（§2.3）。
6. `meta.schemaVersion = '4'`。

代码侧同步修改：
- `db/entries.rs`：新建行用 `e-<log_date>`；`save_entry` 对已存在（含软删除复用）行保持原 id。
- `db/summaries.rs`：新建摘要用确定性 id。
- `db/threads.rs`：别名插入/软删/查询（改名、合并、撤销、`get_thread`、`list_threads` 搜索）按上款调整。
- `db/mod.rs`：迁移执行与回填。
- 其他写路径沿用既有 `next_seq` / `deviceId`，不新增本地同步字段逻辑。

### 2.3 `sync_peers` 与配对密钥

```sql
CREATE TABLE IF NOT EXISTS sync_peers (
  device_id      TEXT PRIMARY KEY,             -- 对端 deviceId；最多一行（两台设备上限）
  device_name    TEXT NOT NULL,
  recv_seq       INTEGER NOT NULL DEFAULT 0,   -- 本机已收到该对端的最大 seq（该对端的 seq 空间）
  last_addr      TEXT NOT NULL DEFAULT '',     -- 上次成功地址 host:port
  paired_at      TEXT NOT NULL,
  last_synced_at TEXT
);
```

- 配对密钥文件放数据目录 `sync_keys/<对端 deviceId>.key`，格式沿用 `secrets.rs` 的 A2：随机 master key 用 Windows DPAPI（用户作用域）包裹 + AES-256-GCM 密文。不进数据库、不进日志、不导出。Android 端存法见 SPEC-009。
- `deviceName` 存 `meta.deviceName`：`Settings` 增加 `deviceName: string`（`get_settings` / `set_settings`），去空白后 1..=40 字符；缺省桌面「我的电脑」。非法 → `VALIDATION_FAILED`。`deviceName` 与 `deviceId` 不参与合并。

### 2.4 同步行格式与入站顺序

- 传输行：`{ "table": "entries", "row": { <列名 snake_case>: 值, ... } }`，`row` 为该表全列（含同步字段）。
- 同批次入站按表分组、同表按 `seq` 升序应用：`threads` → `entries` → `plan_items` → `summaries` → `tasks` → `thread_mentions` → `thread_aliases` → `merge_logs`。`foreign_keys = ON` 保持开启；缺少父行（违反外键）视为协议错误，整批回滚并返回 `SYNC_FAILED`（正常不会发生：父行的 `seq` 必小于子行）。
- 对外发送按 `seq` 升序，每批 ≤200 行且估算行 JSON 字节 ≤1 MiB。

## 3. 合并规则

### 3.1 单行合并（统一算法）

对入站行 `R`（表 `T`，行身份 `id`），在本地同表按 `id` 查找 `L`：

1. `L` 不存在 → 原样插入 `R`（保留其 `version_id` / `base_version_id` / `updated_at` / `origin_device` / `seq` / `deleted_at`），计 `applied + 1`。
2. 业务列内容相同（忽略 `version_id` / `base_version_id` / `updated_at` / `origin_device` / `seq`，其余列含 `deleted_at` 全等）→ 无操作（防升级/重复传输产生假冲突）。
3. `R.version_id == L.version_id` → 无操作。
4. `R.base_version_id == L.version_id` → `R` 是直接后继，整行替换 `L`，计 `applied + 1`。
5. `L.base_version_id == R.version_id` → `R` 是 `L` 的旧版（本地更新），忽略 `R`。
6. 其他（并发修改）→ 比较 `updated_at`（ISO8601 UTC 毫秒），晚者胜；相同则比较 `origin_device` 字典序，大者胜。
   - 远端胜：整行替换 `L`，计 `applied + 1`；把 `L` 的旧列值写入 `conflict_copies`（`table_name = T`、`row_id = id`、`payload` = 该行全列 JSON），计 `conflicts + 1`。
   - 本地胜：本地不变；把 `R` 整行写入 `conflict_copies`，计 `conflicts + 1`。
   - 软删除与编辑互撞同样走本分支：删除本身也是一次修改，较晚者胜；落败的一版进 `conflict_copies`，所以删除不会静默吞掉另一端编辑，编辑也不会静默复活已删除行。
   - 冲突副本去重：同一 `(table_name, row_id, payload)` 已有未解决副本（`resolved_at IS NULL`）时不重复插入。
- 入站行落库时**不**生成本地 `seq`/`version_id`，行字段原样保留；只有本机后续修改才生成新的本地版本（`base_version_id` = 当前 `version_id`、`origin_device` = 本机、`seq` = `next_seq()`）。
- 冲突副本表（0001 已有）：`conflict_copies(id, table_name, row_id, payload, created_at, resolved_at)`。

### 3.2 差量与游标

- 游标 `sync_peers.recv_seq` 固定表示「**本机已从该对端收到的最大对端 seq**」，只增不减（冲突/忽略也算已收到）；仅在该批合并事务提交成功时推进。游标只对应「对端产生」的行：本机收到对端的行保持其 `origin_device` 与原 `seq`，不会当成自己的行重发。
- 对外发送查询（跨全部同步表，按 `seq` 合并排序）：
  `WHERE origin_device = :本机 deviceId AND seq > :已发送游标 ORDER BY seq ASC LIMIT :batch`
  其中 `:已发送游标` = hello 握手时对端返回的 `recvSeq`（对端已收到的本机 seq，即对端 `sync_peers[本机].recv_seq`），**不是**本机 `sync_peers[对端].recv_seq`（那是本机已收到对端的）。`seq` 是设备内跨表共用的全局递增序号；只挑 `origin_device = 本机`，不会把对端自己的行回传。
- 接收方每批在一个 SQLite 事务内完成「合并 + 把 `sync_peers[发送方].recv_seq` 推进到本批最大 seq」，提交成功才回 `lastSeq`；失败/中断回滚，游标不动，下次从原游标重发该批。重复收到已应用的行由 3.1 规则 1–3 幂等跳过。
- 本机改写对端同步来的行（如手机端改正文）会写成本地新版本（本地 `seq`、本地 `origin_device`），之后正常发给对端。
- 时间统一用 UTC ISO8601 毫秒；不联网校时，设备时钟偏差会影响「较晚胜出」判定，属已知限制（§7）。

## 4. 协议（细化 SPEC-001 §7）

### 4.1 服务生命周期与地址

- **桌面端（接收方）**点「开启接收」时启动临时 HTTP 服务（`axum` + `tokio`），绑定 `0.0.0.0`，端口从 `47821` 起、占用则顺延到 `47830`（最多 10 次），并启动 UDP 自动发现应答（见 SPEC-010）。服务只存在于同步会话：3 分钟无任何活动、用户离开设置页/点停止、应用退出即关闭 HTTP 与 UDP 自动发现；不后台常驻、不自动重试。**手机端不启动监听服务。**
- 桌面端同时启动 UDP 自动发现应答器（`0.0.0.0:47831`，加入组播 `224.0.0.167`，仅响应合法 `discover` 并单播回 `announce`，详见 SPEC-010）；手机端在同步页手动点「扫描附近电脑」得到桌面地址（UDP 源 IP + announce.port）后再发起配对/同步，不保留手输地址入口。
- 桌面端不再展示需手机输入的本机地址；`sync_peers.last_addr` 仅作内部记录；桌面端不浏览/不发起连接。
- 协议 `proto=1` 与 `schemaVersion=4` 不匹配时返回 `409 { "error": "INCOMPATIBLE" }`，手机界面提示「两端应用版本不一致，请先升级」，不同步、不改数据。

### 4.2 握手与配对

以下路径都在 `/sync/` 下。`deviceId` = 本机 `meta.deviceId`（UUID v4，创建库时生成）。**A = 手机端（唯一发起方），B = 桌面端（唯一接收方）；桌面端不发起任何 `/sync/*` 请求。**

**`POST /sync/hello`（明文 JSON）**

请求：`{ "proto": 1, "schemaVersion": 4, "deviceId": "A", "deviceName": "我的电脑", "recvSeq": 12 }`
`recvSeq` = 手机端 A 已从桌面端 B 收到的 seq 游标（`sync_peers[B].recv_seq`，未配对为 0）。

响应：
- 未配对（B 没有对端记录，或对端不是 A）→ `401 { "error": "NOT_PAIRED", "deviceId": "B", "deviceName": "我的电脑" }`。
- B 已与别的设备配对 → `403 { "error": "PEER_LIMIT" }`。
- 版本不兼容 → `409 { "error": "INCOMPATIBLE" }`。
- 成功 → `200 { "proto": 1, "deviceId": "B", "deviceName": "我的电脑", "recvSeq": 7 }`，`recvSeq` = B 已从 A 收到的 seq 游标（`sync_peers[A].recv_seq`）。

**首次配对（未配对时）**

1. A（手机）在界面生成并显示 6 位数字码（`getrandom` 均匀取 0..=999999 左侧补零，5 分钟过期），调 `POST /sync/pair/start`（明文 JSON）：`{ "deviceId": "A", "deviceName": "我的手机" }`。B（桌面）生成 16 字节随机 `challenge` 并保存为「待确认配对请求」（同一时间只保留一个；已有未过期请求返回 `409 { "error": "PAIRING_BUSY" }`），响应 `{ "challenge": "<hex>", "expiresAt": "<UTC ISO>" }`。
2. B（桌面）界面显示「来自 <deviceName> 的配对请求」+ 配对码输入（`get_sync_state.pendingPair`）。用户在 B 输入 A 屏幕上的 6 位码并确认后，B 本地推导
   `K = Argon2id(password = 6 位码的 UTF-8, salt = 两个 deviceId 排序（小字典序在前）后直接拼接, m = 64 MiB, t = 3, p = 1, 输出 32 字节)`。
   连续 5 次错误作废该 `challenge`（`401 { "error": "PAIR_REJECTED" }`，界面要求重新发起）；未收到码前视为 pending。
3. A（手机）每 1 秒调 `POST /sync/pair/verify`，请求体为**用 K 加密的信封**（4.3），明文 `{ "challenge": "<hex>", "proto": 1, "schemaVersion": 4, "deviceId": "A", "deviceName": "..." }`。
   - B 尚未收到用户输入的码 → `202 { "status": "pending" }`（明文状态，不加密）。
   - B 已收到码 → 用自己推导的 K 解密并比对 `challenge`：成功则写 `sync_peers[A]`（`recv_seq = 0`）、写密钥文件，返回 `200` + 用 K 加密的 `{ "challenge": "<hex>", "deviceId": "B", "deviceName": "..." }`；解密失败 → `401 { "error": "PAIR_REJECTED" }`（计错误次数）。
   - A 解密响应并比对 `challenge` → 写 `sync_peers[B]`（`recv_seq = 0`）与密钥文件，配对完成。
4. 取消/拒绝：A（手机）调 `cancel_pair`；B（桌面）可在界面点「拒绝」（`reject_pair`，或 `POST /sync/pair/cancel` 明文清 pending）。5 分钟过期后配对失败，回到初始态。
5. 配对成功后首次同步 `recv_seq` 均为 0，会把两端所有历史行补过去；之后才按游标增量。

**已配对后的 `hello`** 返回 200；之后所有数据请求必须带加密信封，解密失败 `401 BAD_ENVELOPE`，格式错 `400`。

### 4.3 加密信封

- 算法 `XChaCha20-Poly1305`（`chacha20poly1305` crate；32 字节密钥、24 字节随机 nonce、16 字节 tag）。
- 请求/响应体二进制：`nonce(24) || ciphertext || tag(16)`，`Content-Type: application/octet-stream`。明文为 UTF-8 JSON；每次请求 `getrandom` 新 nonce，不复用。
- 加密 JSON 顶层必带 `"ts": "<UTC ISO8601 毫秒>"`；接收方检查与本机时间差 ≤300 秒，否则 `401 STALE`。`/sync/hello` 与 `/sync/pair/start` 明文只含设备 id/名称/游标，不传正文、不传密钥。

### 4.4 数据端点（均已配对，均用 4.3 信封）

| 端点 | 请求明文 | 响应明文 | 语义 |
|---|---|---|---|
| `POST /sync/summary` | `{ "since": n }`（发起方已从 B 收到的游标） | `{ "rows": n, "bytes": n, "lastSeq": n }` | B 计算自己作为 origin 的待发差量：`origin_device = B AND seq > since` 的行数、JSON 估算字节、最大 seq（无行 0）。A 本地用 hello 返回的 `recvSeq` 同样算自己的待发量，两者相加得预计传输量。 |
| `POST /sync/push` | `{ "proto": 1, "rows": [Row, ...] }` | `{ "applied": n, "conflicts": n, "lastSeq": n }` | B 在一个事务内合并该批（§3），`lastSeq` 为本批最大 seq（B 据此把 `sync_peers[A].recv_seq` 推进到它）；失败整批回滚、游标不动。 |
| `POST /sync/pull` | `{ "since": n, "limit": 200 }` | `{ "rows": [Row, ...], "lastSeq": n }` | B 返回 `origin_device = B AND seq > since` 的至多 `limit` 行（按 seq 升序）；`lastSeq` 为本批最大 seq（无行 0）；A 合并后把本地 `sync_peers[B].recv_seq` 推进到它。 |

- 错误体为不加密的小 JSON `{ "error": "..." }`：`401 NOT_PAIRED / PAIR_REJECTED / STALE / BAD_ENVELOPE`、`403 PEER_LIMIT`、`409 INCOMPATIBLE / PAIRING_BUSY`、`413 PAYLOAD_TOO_LARGE`、`422 SYNC_FAILED`、`500 INTERNAL`。
- **以下会话只由手机端（A）发起，桌面端（B）仅应答；桌面端不调用 `summary` / `push` / `pull` 发起请求。** 一次同步会话（A 执行）固定顺序：
  1. `POST /sync/hello` 拿 B 已收到的 A 游标（A 待发差量的起点）。
  2. `POST /sync/summary` 拿 B 的待发量（`since` = A 的 `sync_peers[B].recv_seq`）；A 算自己待发量；合计 > `LARGE_SYNC_BYTES` 返回预览请前端确认（D7），未确认不调用 `push/pull`。
  3. 分批 `POST /sync/push` 直到 A 待发差量发完（每批按 `seq` 升序取）。
  4. 循环 `POST /sync/pull` 直到返回空行；A 每批在同一事务内合并并推进 `sync_peers[B].recv_seq`。
  5. B 在每次成功处理 `push`/`pull` 时更新 `last_synced_at`；A 在 `run_sync` 结束时更新。
- 鉴权：每端最多一个对端，B（桌面）用唯一对端密钥解密；`hello` 已带发起方 `deviceId`，会话内绑定该对端，其他设备 `hello` 得 `403 PEER_LIMIT` 或 `401 NOT_PAIRED`。只有手机端（A）用 `reqwest` POST，单请求超时 30 秒；单批失败即中止本次同步，已提交批次保留。

### 4.5 安全边界（写进文档/界面提示）

- HTTP 只明文暴露元数据（路径、设备 id/名、大致包长）；内容由 XChaCha20-Poly1305 加密。不做 TLS/证书、不做前向保密。
- 6 位配对码的安全依赖 5 分钟过期 + 5 次错误作废 + Argon2id 慢哈希；仅用于同一局域网，局域网内其他设备可能触发配对请求（需本机用户输入配对码确认）。
- 密钥只在数据目录加密文件；不进日志、数据库、导出。
- 局域网同步不能替代备份（PRD）；备份仍走 M6 快照/导出。

## 5. 命令契约

沿用 `AppError { code, message }` 与 camelCase 参数/返回。

**角色固定（命令注册隔离）**：桌面端只注册接收方命令 `start_sync_listen` / `stop_sync_listen` / `get_sync_state` / `submit_pair_code` / `reject_pair` / `list_conflict_copies` / `resolve_conflict_copy`；手机端只注册发起方命令 `get_sync_state` / `scan_sync_peers` / `request_pair` / `cancel_pair` / `preview_sync` / `run_sync` / `list_conflict_copies` / `resolve_conflict_copy`。Rust 侧 `request_pair` / `cancel_pair` / `preview_sync` / `run_sync` 命令用 `#[cfg(mobile)]`（桌面端不编译/不注册），`start_sync_listen` / `stop_sync_listen` / `submit_pair_code` / `reject_pair` 用 `#[cfg(desktop)]`（手机端不编译/不注册）；两端不能调用对方命令。

```ts
type Settings = {
  theme: 'system' | 'light' | 'dark' | null;
  aiBaseUrl: string;
  aiModel: string;
  deviceName: string;   // 新增；桌面默认「我的电脑」
};
```

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `get_settings` / `set_settings` | 同上 | `Settings` | 增加 `deviceName` 校验 1..=40 |
| `start_sync_listen` | — | `{ port: number, addresses: string[] }` | 仅桌面端注册。启动临时 HTTP 服务 + UDP 47831 自动发现应答；已在监听复用并返回当前端口；端口占用失败 `SYNC_FAILED` |
| `stop_sync_listen` | — | `void` | 仅桌面端注册。关闭 HTTP 监听与 UDP 自动发现；幂等 |
| `ensure_local_network_permission` | — | `void` | 仅手机端注册（Android）。Android 17 检查/弹出 `ACCESS_LOCAL_NETWORK` 权限框；拒绝 `SYNC_FAILED` 可读错误；见 SPEC-010 |
| `scan_sync_peers` | — | `SyncDiscoveredPeer[]` | 仅手机端注册。执行一次 UDP 三层探测（组播/广播/子网单播扫描，首波后收集约 2.5s，见 SPEC-010）；无结果返回 `[]`，socket/权限错误 `SYNC_FAILED` |
| `get_sync_state` | — | `SyncState` | 见下；前端在同步卡可见时每 1 秒轮询 |
| `request_pair` | `addr: string` | `{ code: string, expiresAt: string }` | 仅手机端注册。手机发起方：`addr` 来自 `scan_sync_peers` 结果；校验 `host:port`，连 `addr` 走 hello（未配对）→ `pair/start`；生成 6 位码并启动后台 1s 一次的 `pair/verify` |
| `cancel_pair` | — | `void` | 仅手机端注册。取消手机端发起/等待中的配对 |
| `submit_pair_code` | `code: string` | `void` | 仅桌面端注册。桌面接收方确认 `pendingPair`：6 位数字；推导密钥并标记就绪；无 pending → `VALIDATION_FAILED` |
| `reject_pair` | — | `void` | 仅桌面端注册。桌面接收方拒绝当前 `pendingPair` |
| `preview_sync` | `addr?: string` | `SyncPreview` | 仅手机端注册。握手 + summary；UI 传入扫描结果 `addr`（省略时协议仍可用 `sync_peers.last_addr`）；未配对 `SYNC_UNPAIRED`；不可达 `SYNC_UNREACHABLE`；返回 `{ peerName, outgoing: { rows, bytes }, incoming: { rows, bytes }, needsConfirm }` |
| `run_sync` | `addr?: string, confirmed: boolean` | `SyncReport` | 仅手机端注册。执行 §4.4 全流程（`addr` 来自扫描结果）；`needsConfirm` 为真而 `confirmed` 为假 → `VALIDATION_FAILED`（文案「传输量较大，请先确认」）；返回 `{ applied, conflicts, outgoingRows, incomingRows }` |
| `list_conflict_copies` | — | `ConflictCopyView[]` | 未解决副本，按 `created_at DESC` |
| `resolve_conflict_copy` | `id, action: 'apply' \| 'dismiss'` | `void` | `apply` = 切回：把 payload 写回当前行并生成本地新版本（`version_id` 新 UUID、`base_version_id` = 当前行 `version_id`、`updated_at` = 现在、`origin_device` = 本机、`seq` = `next_seq()`）；payload 的 `deleted_at` 非空则恢复为已删除行。`dismiss` = 写 `resolved_at`。都只改本地，后续同步把新版本带给对端 |

```ts
type SyncState = {
  deviceId: string;
  deviceName: string;
  listening: boolean;
  port: number | null;
  addresses: string[];                 // 桌面端本机地址（接口保留/排查；桌面 UI 不展示、手机不手输）
  peer: { deviceId: string; deviceName: string; lastAddr: string; lastSyncedAt: string | null } | null;
  pair: {                              // 仅手机端出现（桌面端恒为 null）
    role: 'initiator' | 'responder';
    state: 'waiting_code' | 'verifying' | 'paired' | 'rejected' | 'expired';
    deviceName: string;
    code?: string;                     // 仅 initiator 且 waiting_code
    expiresAt: string;
    error?: string;
  } | null;
  pendingPair: { deviceName: string; expiresAt: string } | null;  // 仅桌面端出现（手机端恒为 null）
  unresolvedConflicts: number;
};

type ConflictCopyView = {
  id: string;
  table: 'entries' | 'tasks' | 'threads' | 'thread_mentions' | 'summaries' | 'plan_items' | 'thread_aliases' | 'merge_logs';
  rowId: string;
  createdAt: string;
  label: string;    // 如「日记 2026-12-25」「任务」「主题」「摘要」
  content: string;  // 可读全文：entries 正文 / tasks、plan_items 文本 / threads 名称 / summaries、merge_logs 正文或 JSON / 其余原样 JSON
  detail: string;   // 补充摘要：如心情、类型、日期
};
```

错误码补充：`SYNC_UNREACHABLE`（连不上/超时/被拒绝）、`SYNC_UNPAIRED`、`SYNC_INCOMPATIBLE`、`SYNC_FAILED`（协议/服务端错误）；沿用 `VALIDATION_FAILED` / `IO_ERROR`。错误文案给用户可读中文，不泄露密钥与正文。

## 6. 页面与交互

本节只写**桌面端（接收方）**设置卡；手机端（发起方）页面见 SPEC-009。

- 设置页在「AI」卡后新增「局域网同步」卡，沿用 `settings-card` / `settings-row` / token / 2px 焦点环，不引入组件库；明暗只换配色；1000×600 无横向溢出。
- 卡内自上而下：
  1. 设备名输入框：填入即保存（防抖 600ms + 失焦/回车），1..=40 字。
  2. 「开启接收」按钮：调 `start_sync_listen` 并开始轮询；监听中按钮变「停止接收」，显示「正在接收，等待手机扫描；同步只能由手机发起。若手机扫不到，请确认 Windows 防火墙已放行 UDP 47831」提示；离开设置页/切走视图时调 `stop_sync_listen`；空闲 3 分钟由后端自动停。**不展示本机地址清单或手输提示，不提供发现列表、对端地址输入、发起配对、立即同步或大传输确认。**
  3. 配对区（按 `pendingPair`）：显示「<deviceName> 请求配对」+ 6 位码输入 +「确认配对」/「拒绝」；码错误原地报错并保留输入（最多 5 次）。手机端 `waiting_code` / `verifying` 状态不显示在桌面。
  4. 已配对对端信息：设备名、上次同步时间与提示「同步由手机端发起」；不提供「立即同步」按钮，不调用 `preview_sync` / `run_sync`。
  5. 手机端完成同步后，轮询发现 `peer.lastSyncedAt` 变化时显示「已收到手机端同步」；离开设置页时自动停止监听并刷新当前日期（`get_entry`），避免界面保留同步前旧正文。
  6. 「冲突副本」区（`unresolvedConflicts > 0` 时显示）：每条显示 `label`、`content`（过长截断可展开）、`createdAt`、「设为当前」（`apply`）与「忽略」（`dismiss`）；操作后原地刷新列表与状态。空态隐藏该区。
- 同步卡可见时每 1 秒轮询 `get_sync_state`（不可见/离开即停）；不新增事件通道。
- 同步过程不把正文写进日志或界面提示。

## 7. 实施顺序、测试与已知限制

### 实施顺序

1. `0004_sync.sql` 迁移 + `entries`/`summaries` 确定性 id + `thread_aliases`/`merge_logs` 同步列 + `sync_peers` + 合并单行纯函数（`sync/merge.rs`）+ 单测。
2. 配对（`sync/pairing.rs`）、加密信封、`axum` 服务与 `reqwest` 客户端、游标会话（`sync/session.rs`）+ 双库单测。
3. 命令与设置页「局域网同步」卡 + 冲突副本 UI。
4. 浏览器 mock + 双实例/双机联调（Windows 防火墙允许入站）。

### 测试（`npm run check:rs` / `check:web` 之外）

- 迁移 `0004`：确定性 id 重写、`tasks.entry_id`/`thread_mentions.entry_id` 重指向、`thread_aliases` 重建与回填、`merge_logs` 回填、`foreign_key_check` 为空、`PRAGMA integrity_check` ok、迁移后旧读写测试仍绿。
- 合并单行：插入、内容相同 no-op、直接后继、祖先忽略、并发较晚胜出、时钟相同按 `origin_device` 字典序、删除 vs 编辑、冲突副本落盘、重复同步不重复副本、已解决后再次冲突可新建。
- 差量与游标：只发 `origin_device = 本机 AND seq > 游标`；不回传对端行；200 行/1 MiB 分批边界；批次中途失败回滚且游标不动；重跑幂等（第二轮 0 行）；两台内存库互同步后集合一致。
- 顺序与外键：批次内父行先于子行；缺父行整批拒绝。
- 配对与加密：Argon2id 派生两端一致（deviceId 顺序无关）；错码拒绝；5 次作废；5 分钟过期；信封往返；篡改/错密钥/过期 `ts` 拒绝；nonce 不复用。
- `preview_sync` 行数/字节估算与 `needsConfirm` 阈值；`run_sync` 未确认大传输拒绝（移动端发起方逻辑；Rust 单测双库验证协议，不代表桌面端暴露发起命令）。
- `resolve_conflict_copy` 的 `apply`/`dismiss` 后版本字段正确（新 `version_id`/`base_version_id`/本地 `seq`）。
- 集成（临时数据目录 ×2 + 回环随机端口；A=发起方、B=接收方）：完整配对 → 双方新增/修改/软删/并发冲突 → 两库收敛、游标推进、二次同步 0 变化；不可达 `SYNC_UNREACHABLE`；版本不匹配 `SYNC_INCOMPATIBLE`。
- 浏览器 mock 页 `/tests/sync-card.html`（1000×600 明暗）：桌面端只有开启接收/停止接收、自动扫描提示、待确认配对输入与错码、手机端完成后对端上次同步时间与冲突副本切回、离开设置页刷新当前日期并停止监听；不展示手输地址；并断言桌面端不调用 `request_pair` / `cancel_pair` / `preview_sync` / `run_sync`；标题 `PASS` 方算通过。UDP 自动发现单测/浏览器测试见 SPEC-010 §7。
- 双设备人工验收：桌面开启接收 → 手机同步卡点「扫描附近电脑」出现桌面 → 点「配对」显示 6 位码，桌面输入确认 → 手机点立即同步 → 桌面今天页与冲突副本更新 → 改/删记录后再由手机同步 → 冲突 → 停止桌面接收后手机重新扫描为空态。

### 已知限制

- 「较晚修改胜出」依赖两端系统时钟；不做 NTP/逻辑时钟。
- 无 TLS/证书固定；仅应用层加密。
- 仅支持一台对端（两台设备）；未做软删除 12 个月物理清理（留待后续）。
- `plan_days` 不同步、计划继承只在桌面执行（D8）；若将来支持两台桌面同时各自首次初始化同一天计划，需另定规则。
- Windows 防火墙可能拦截入站监听（TCP 47821–47830 与 UDP 47831）；首次需允许应用通过防火墙，失败时手机显示未发现可同步的电脑，需检查桌面是否开启接收、防火墙与是否在同一 Wi-Fi。
- 手机覆盖电脑正文导致 AI 任务 `stale` 的重新校验仍发生在电脑端下次 `save_entry`（沿用现有规则），同步本身不校验任务。

## 8. 依赖（需用户批准后再改 `Cargo.toml`）

| 依赖 | 用途 | 说明 |
|---|---|---|
| `axum` | 临时同步 HTTP 服务 | 与 Tauri 同进程，仅同步会话监听 |
| `tokio` | 异步运行时/监听/定时 | 最小 features：`rt-multi-thread`、`net`、`time`、`sync`；版本批准时锁定 |
| `argon2` | 配对码派生密钥 | Argon2id，m=64 MiB、t=3、p=1，仅配对时调用 |
| `chacha20poly1305` | XChaCha20-Poly1305 传输加密 | 32 字节密钥 + 24 字节随机 nonce |
| `if-addrs` | 本机 IPv4 接口/子网信息 | 用于自动发现的子网匹配、广播地址与单播扫描范围 |

复用已有 `reqwest`（客户端）与 `getrandom`（随机码/challenge/nonce）。不加新 npm 依赖。

## 9. 对既有文档的修改点（本轮只写本文，后续同步）

- `PRD.html` FR-08：P2 → 启用（同步范围、两台设备、先桌面后 Android）。
- `SPEC-001`：§7 以本文为准（补确定性 id、`sync_peers`、配对/信封/端点/游标细节）；§3.2 说明 `entries`/`summaries` 确定性 id 与 `thread_aliases`/`merge_logs` 同步列；§11 原 M7/M8 拆为 SPEC-008 / SPEC-009。
- `AGENTS.md`：决定新增「局域网同步见 SPEC-008」「Android 见 SPEC-009」；待两篇确认后统一更新。

## 10. 待拍板（写代码前确认）

| 编号 | 问题 | 建议默认 | 备选/代价 |
|---|---|---|---|
| S1 | 同步入口位置 | 设置页「AI」卡后新增「局域网同步」卡，不加侧栏项 | 新增侧栏「同步」页（页面更多，收益小） |
| S2 | 大传输确认阈值 | 1 MiB（双向合计） | 512 KiB / 2 MiB；仅影响确认提示频率 |
| S3 | 新依赖清单 §8 | 按表批准 | 任意一项不批准会影响对应实现（如去掉 mDNS 只能手输地址） |

2026-12-25 用户确认：S1、S2、S3 均按建议默认通过。
