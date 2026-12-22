# SPEC-005 M4 AI 基础：密钥、配置、客户端与硬规则

| 项 | 值 |
|---|---|
| 状态 | 已确认（2026-12-21，密钥 A2 + AI 卡自动保存 / 测试 / 模型列表） |
| 版本 | 0.3 |
| 日期 | 2026-12-21 |
| 关联 | `PRD.html` v0.18（FR-09）、`SPEC-001` v0.22 §1.2 / §4.5 / §6 |
| 平台 | Windows 桌面端（Tauri 2 + Rust） |

本文只定义 M4 的 **AI 通道本身**：密钥怎么存、配置怎么改、请求怎么发、失败怎么降级、输出怎么守边界。两个用户可见功能（任务提取、周摘要）见 `SPEC-006`。PRD 仍是产品行为的唯一事实源；本文与 PRD 冲突时以 PRD 为准并回改本文。

## 1. 范围与决定

| # | 决定 |
|---|---|
| D1 | 密钥存本机应用数据目录的**加密文件**（A2，Qoder / Chromium OSCrypt 同款）：随机 32 字节 master key 用 **Windows DPAPI**（`CryptProtectData`，用户作用域 + 应用 entropy）包裹写 `ai_key.key`；API key 用 **AES-256-GCM**（随机 12 字节 nonce，文件头 `TLK1`）加密写 `ai_key.dat`。**不写 Windows 凭据管理器**、不读环境变量、不落明文、不进数据库 / 日志 / 回显。边界：同一 Windows 用户下的进程可解密（DPAPI 用户作用域的固有限制，与凭据管理器相同）。 |
| D2 | 密钥单独两条命令：`set_ai_key` / `get_ai_key_status`；后者只回 `{ configured }`，永不回密钥本身。`set_ai_key("")` 删除两份文件。 |
| D3 | `Settings` 增加 `aiBaseUrl` / `aiModel`（字符串，空串 = 未配置）。密钥**不在** `Settings`、不在 `get_settings` 返回里。 |
| D4 | 设置页「AI」卡：地址、模型、密钥**填入即保存**（输入防抖 + 失焦/回车落库，无保存/清除按钮，无独立保存行）；卡头「测试」按钮发一次最小 chat 请求；模型输入右侧纯图标按钮（白底、无文字）拉取 `/models` 作为输入框下拉候选。 |
| D5 | 客户端走 **OpenAI 兼容协议**：`POST {baseUrl}/chat/completions`，`response_format={"type":"json_object"}`，`temperature=0.2`，`max_tokens` 按任务设，超时 30 秒。 |
| D6 | 只发必要字段：日期、正文、任务文本、线名与近期提及摘要。不发历史全量、设备信息、文件路径。 |
| D7 | 失败分类：未配置 → `AI_UNAVAILABLE`；HTTP 非 2xx → `AI_UNAVAILABLE` 并记一条本地日志（不含正文）；JSON 解析失败重试一次，仍失败 → `AI_UNAVAILABLE`。网络失败不自动重试。 |
| D8 | 系统提示固定六条硬规则（§4.2）+ **黑名单本地再过滤**：命中整条丢弃并记录一次，不静默放行、不自动重试。 |
| D9 | AI 不可用不影响任何本地功能；降级矩阵沿用 SPEC-001 §6.5。 |
| D10 | 依赖经用户 2026-12-21 批准：`aes-gcm`、`getrandom`、`windows-sys`（DPAPI）、HTTP 客户端（见 §2.3）；不使用 `keyring`。 |

## 2. 模块与存储

### 2.1 新增 / 扩展模块

```
src-tauri/src/
├─ secrets.rs            密钥文件封装：DPAPI 包 master key + AES-256-GCM 密文
├─ ai/
│  ├─ mod.rs
│  ├─ client.rs          OpenAI 兼容请求、超时、失败分类、JSON 重试
│  └─ prompt.rs          三个任务的系统提示与输出解析
├─ domain/
│  └─ blacklist.rs       纯函数：黑名单命中判定 / 逐条过滤（不碰 DB、不碰 Tauri）
├─ db/settings.rs        扩展：meta 读写 aiBaseUrl / aiModel（复用 meta 表，无迁移）
└─ commands/ai.rs        set_ai_key / get_ai_key_status（本文）；提取/摘要命令见 SPEC-006
```

- `secrets.rs`：应用数据目录（与数据库同目录，`TIDELOG_DATA_DIR` 可覆盖）下维护 `ai_key.key` / `ai_key.dat`；`set_ai_key("")` 删除两份文件（一侧缺失即视为未配置）。每次保存生成新 master key 与随机 nonce。读取只在实际调用 AI 或查状态时发生，不缓存到磁盘。
- `domain/blacklist.rs` 保持纯函数，可脱离应用单测（沿用 `domain/` 约定）。

### 2.2 配置存储

- `aiBaseUrl` / `aiModel` 存 `meta` 表（键值），不新增迁移。
- `set_settings` 校验：`aiBaseUrl` 去空白后必须为 `http://` 或 `https://` URL，去掉尾部 `/`；`aiModel` 去空白后 1..=80 字符；两者允许空串（未配置）。非法 → `VALIDATION_FAILED`。
- `theme` 等既有字段与校验不变。

### 2.3 依赖（2026-12-21 已批准）

| 依赖 | 用途 | 选型与理由 |
|---|---|---|
| `windows-sys` | DPAPI：`CryptProtectData` / `CryptUnprotectData`、`LocalFree` | `0.52`，features `Win32_Foundation` / `Win32_Security_Cryptography` / `Win32_System_Memory` |
| `aes-gcm` | AES-256-GCM 加密 API key | `0.10`（RustCrypto 标准 AEAD） |
| `getrandom` | master key / nonce 随机数 | `0.2` |
| `reqwest` | 调 `/chat/completions` | `0.12`，`default-features=false`，`features=["json","rustls-tls"]`（async、避免 Windows 上 OpenSSL） |

## 3. 命令契约

沿用 `AppError { code, message }`；camelCase 参数与返回。

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `set_ai_key` | `key: string` | `void` | 写加密文件；空串删除两份文件（界面不再提供清除按钮）；写后不回显、不落库、不进日志 |
| `get_ai_key_status` | — | `{ configured: boolean }` | 只回是否已配置 |
| `test_ai_connection` | — | `void` | 测试按钮：用已配置地址/模型/密钥发一次最小 `chat/completions`（`ping`、`max_tokens=1`）；失败 `AI_UNAVAILABLE` |
| `list_ai_models` | — | `string[]` | 取模型列表按钮：`GET {baseUrl}/models`，解析 `data[].id` 去重升序；失败 `AI_UNAVAILABLE` |
| `get_settings` | — | `Settings` | 增加 `aiBaseUrl` / `aiModel`；不含密钥 |
| `set_settings` | `Settings` | `Settings` | 校验见 §2.2 |

```ts
Settings = {
  theme: 'system' | 'light' | 'dark' | null;
  aiBaseUrl: string;   // '' = 未配置
  aiModel: string;     // '' = 未配置
}
```

「已配置可调用」= `aiBaseUrl` 非空 && `aiModel` 非空 && `get_ai_key_status().configured`。三者缺一即 `AI_UNAVAILABLE`。

## 4. 客户端与提示词

### 4.1 请求

- `POST {aiBaseUrl}/chat/completions`，header `Authorization: Bearer <key>`（调用时从加密文件读）。
- body：`model`、`messages`（system + user）、`response_format={"type":"json_object"}`、`temperature=0.2`、`max_tokens`（提取 512 / 摘要 1024，可在 prompt.rs 常量调整）。
- 超时 30s；超时归 `AI_UNAVAILABLE`。
- 返回只取 `choices[0].message.content` 解析 JSON；解析失败重试一次（同请求），仍失败 `AI_UNAVAILABLE`。
- `GET {aiBaseUrl}/models`（仅点取模型按钮时）：解析 `data[].id` 去重升序；HTTP 非 2xx / 解析失败归 `AI_UNAVAILABLE`。
- 测试按钮（仅点测试时）：`POST {aiBaseUrl}/chat/completions` 带固定 `ping`、`max_tokens=1`、`temperature=0`；不发送任何用户记录。

### 4.2 系统提示硬规则（顺序与措辞固定）

1. 只做压缩、串联、定位、计数。
2. 不评价、不建议、不鼓励、不预测。
3. 不生成原文中不存在的事实。
4. 摘要每条不超过一句话，总条数不超过 5。
5. 输出仅为 JSON，不带解释文字。
6. 以下词不得出现在输出中：效率、完成率、坚持、执行力、进步、退步、优秀、不足、应该、建议、加油、继续保持、低于上周、超过平均。

### 4.3 黑名单本地过滤

- 词表即第 6 条 14 个词，常量放 `domain/blacklist.rs`。
- 对模型输出的**每一条**（`did[i]` / `threadNotes[i].note` / 候选 `text`）做包含判定；命中则**整条丢弃**并累计一次本地计数日志（不含正文）。
- 不静默放行、不因丢弃而自动重新请求。

## 5. 设置页 UI

- 在「外观」卡之后新增「AI」卡，沿用现有 `settings-card` / `settings-row` / `settings-copy` 结构与 token、字号、2px 焦点环；不新增组件库。
- 卡头左侧「AI」，右侧「测试」按钮：点击先刷入待保存内容再调 `test_ai_connection`；成功显示绿色胶囊「连接正常」，失败显示错误原因。
- 行 1「服务地址」：`input type=url`；行 2「模型」：`input` 带 `list` 下拉候选（`datalist`），右侧 28×28 白底纯图标按钮（下载箭头图标）调用 `list_ai_models`，成功后填充下拉候选；行 3「API 密钥」：`input type=password`，不显示常驻状态标签（仅保存中提示「保存中…」）。
- 三个输入均**填入即保存**：输入防抖（地址/模型 600ms、密钥 800ms）与失焦/回车落库；不设「保存密钥」「清除」「保存地址与模型」按钮。密钥永不回显原值。
- 未配置时不报错、不阻断；提取/摘要按钮的降级由 SPEC-006 负责。
- 明暗主题只换配色，布局不变；1000×600 无横向溢出。

## 6. 测试

**Rust（`check:rs`）**
- `domain/blacklist.rs`：14 词逐一命中、正常句不误杀、逐条过滤只丢命中条。
- `set_settings`：非法 URL / 空模型 / 超长模型拒绝；空串允许；尾斜杠归一。
- `secrets.rs`：DPAPI + AES-256-GCM 往返、两份文件均不含明文、覆盖后密文轮换、缺失视为未配置、密文损坏返回 `IO_ERROR`。
- `ai/client.rs`：JSON 解析失败重试一次、非 2xx 归 `AI_UNAVAILABLE`、超时归类（用本地 mock transport 或注入 trait，不真联网）。

**人工 / CDP（测试库或真实库的设置页）**
1. 填地址 + 模型（不点按钮）失焦或停顿后自动保存，重启后仍在；`get_settings` 返回不含密钥字段。
2. 填入密钥即自动保存 → 徽标「已配置」；重启仍「已配置」；输入框不回显原值；数据目录生成 `ai_key.key` / `ai_key.dat` 且搜索不到密钥明文。
3. 点「测试」显示「连接正常」或错误原因；点模型列表图标拉取成功后模型输入框出现下拉候选。
4. 错地址 / 断网时触发一次 AI 调用（SPEC-006 入口）返回 `AI_UNAVAILABLE`，本地记录/周页照常。

**门禁**：`npm run check:rs`、`npm run check:web` 全绿。

## 7. 实施顺序

1. 依赖已批准（`windows-sys` / `aes-gcm` / `getrandom` / `reqwest`）。
2. `secrets.rs` + `db/settings.rs` 扩展 + `commands/ai.rs` 密钥两条 + 设置页「AI」卡。
3. `ai/client.rs` + `ai/prompt.rs` + `domain/blacklist.rs`。
4. 降级与测试；回写 SPEC-001 §4.5 / §6 与 PROGRESS。

## 8. 非目标

- 不做任务提取 / 周摘要的功能与 UI（SPEC-006）。
- 不做 `propose_links` / 线提议、月/年摘要。
- 不自动 / 后台调用 AI；测试按钮只在点击时发固定 `ping`，不发送任何用户记录；取模型列表只在点击时请求 `/models`。
- 不改本地记录、周页本地块、密钥云同步或环境变量读取。
- 不使用 Windows 凭据管理器；不做主密码加密库 / 解锁流程（备选方案 B 未采用）。