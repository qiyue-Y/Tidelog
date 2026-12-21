# SPEC-005 M4 AI 基础：密钥、配置、客户端与硬规则

| 项 | 值 |
|---|---|
| 状态 | 草稿（待确认） |
| 版本 | 0.1 |
| 日期 | 2026-12-21 |
| 关联 | `PRD.html` v0.18（FR-09）、`SPEC-001` v0.22 §1.2 / §4.5 / §6 |
| 平台 | Windows 桌面端（Tauri 2 + Rust） |

本文只定义 M4 的 **AI 通道本身**：密钥怎么存、配置怎么改、请求怎么发、失败怎么降级、输出怎么守边界。两个用户可见功能（任务提取、周摘要）见 `SPEC-006`。PRD 仍是产品行为的唯一事实源；本文与 PRD 冲突时以 PRD 为准并回改本文。

## 1. 范围与决定

| # | 决定 |
|---|---|
| D1 | 密钥只存 **Windows 凭据管理器**（`keyring` crate，底层 DPAPI 加密）。不读环境变量、不落明文、不进数据库 / 配置文件 / 日志 / 回显。 |
| D2 | 密钥单独两条命令：`set_ai_key` / `get_ai_key_status`；后者只回 `{ configured }`，永不回密钥本身。 |
| D3 | `Settings` 增加 `aiBaseUrl` / `aiModel`（字符串，空串 = 未配置）。密钥**不在** `Settings`、不在 `get_settings` 返回里。 |
| D4 | 设置页新增「AI」卡：地址、模型、密钥输入与配置状态；保存分别走 `set_settings` / `set_ai_key`。 |
| D5 | 客户端走 **OpenAI 兼容协议**：`POST {baseUrl}/chat/completions`，`response_format={"type":"json_object"}`，`temperature=0.2`，`max_tokens` 按任务设，超时 30 秒。 |
| D6 | 只发必要字段：日期、正文、任务文本、线名与近期提及摘要。不发历史全量、设备信息、文件路径。 |
| D7 | 失败分类：未配置 → `AI_UNAVAILABLE`；HTTP 非 2xx → `AI_UNAVAILABLE` 并记一条本地日志（不含正文）；JSON 解析失败重试一次，仍失败 → `AI_UNAVAILABLE`。网络失败不自动重试。 |
| D8 | 系统提示固定六条硬规则（§4.2）+ **黑名单本地再过滤**：命中整条丢弃并记录一次，不静默放行、不自动重试。 |
| D9 | AI 不可用不影响任何本地功能；降级矩阵沿用 SPEC-001 §6.5。 |
| D10 | 新增依赖须先经用户批准：`keyring`、HTTP 客户端（候选见 §2.3）。未批准前不写进 `Cargo.toml`。 |

## 2. 模块与存储

### 2.1 新增 / 扩展模块

```
src-tauri/src/
├─ secrets.rs            keyring 读写封装（service/account 固定常量）
├─ ai/
│  ├─ mod.rs
│  ├─ client.rs          OpenAI 兼容请求、超时、失败分类、JSON 重试
│  └─ prompt.rs          三个任务的系统提示与输出解析
├─ domain/
│  └─ blacklist.rs       纯函数：黑名单命中判定 / 逐条过滤（不碰 DB、不碰 Tauri）
├─ db/settings.rs        扩展：meta 读写 aiBaseUrl / aiModel（复用 meta 表，无迁移）
└─ commands/ai.rs        set_ai_key / get_ai_key_status（本文）；提取/摘要命令见 SPEC-006
```

- `secrets.rs`：service 固定 `"tidelog"`、account 固定 `"ai_key"`。`set_ai_key("")` 视为清除凭据。读取只在实际调用 AI 时发生，不缓存到磁盘。
- `domain/blacklist.rs` 保持纯函数，可脱离应用单测（沿用 `domain/` 约定）。

### 2.2 配置存储

- `aiBaseUrl` / `aiModel` 存 `meta` 表（键值），不新增迁移。
- `set_settings` 校验：`aiBaseUrl` 去空白后必须为 `http://` 或 `https://` URL，去掉尾部 `/`；`aiModel` 去空白后 1..=80 字符；两者允许空串（未配置）。非法 → `VALIDATION_FAILED`。
- `theme` 等既有字段与校验不变。

### 2.3 依赖候选（待批准）

| 依赖 | 用途 | 候选与理由 |
|---|---|---|
| `keyring` | Windows 凭据管理器读写 | `keyring = "3"`，Windows 后端即 DPAPI，符合 D1 |
| HTTP 客户端 | 调 `/chat/completions` | 首选 `reqwest = { version = "0.12", default-features = false, features = ["json", "rustls-tls"] }`（async、避免 Windows 上 OpenSSL）；备选 `ureq`（blocking、更小，但需 `spawn_blocking`） |

批准前本文其余部分可先落 `secrets.rs` 骨架与 `domain/blacklist.rs`（不依赖新 crate 的部分）。

## 3. 命令契约

沿用 `AppError { code, message }`；camelCase 参数与返回。

| 命令 | 入参 | 出参 | 说明 |
|---|---|---|---|
| `set_ai_key` | `key: string` | `void` | 写入凭据管理器；空串清除；写后不回显、不落库、不进日志 |
| `get_ai_key_status` | — | `{ configured: boolean }` | 只回是否已配置 |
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

- `POST {aiBaseUrl}/chat/completions`，header `Authorization: Bearer <key>`（调用时从凭据管理器读）。
- body：`model`、`messages`（system + user）、`response_format={"type":"json_object"}`、`temperature=0.2`、`max_tokens`（提取 512 / 摘要 1024，可在 prompt.rs 常量调整）。
- 超时 30s；超时归 `AI_UNAVAILABLE`。
- 返回只取 `choices[0].message.content` 解析 JSON；解析失败重试一次（同请求），仍失败 `AI_UNAVAILABLE`。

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
- 行 1「服务地址」：`input type=url`，绑定 `aiBaseUrl`；行 2「模型」：`input`，绑定 `aiModel`；两行共用一个「保存」按钮走 `set_settings`，失败就地 `settings-error`。
- 行 3「API 密钥」：`input type=password` + 状态徽标「已配置 / 未配置」+「保存密钥」按钮走 `set_ai_key`；保存成功后清空输入框、徽标变「已配置」；提供「清除」按钮（`set_ai_key("")`）。密钥永不回显原值。
- 未配置时不报错、不阻断；提取/摘要按钮的降级由 SPEC-006 负责。
- 明暗主题只换配色，布局不变；1000×600 无横向溢出。

## 6. 测试

**Rust（`check:rs`）**
- `domain/blacklist.rs`：14 词逐一命中、正常句不误杀、逐条过滤只丢命中条。
- `set_settings`：非法 URL / 空模型 / 超长模型拒绝；空串允许；尾斜杠归一。
- `secrets.rs`：set/get/status/清除 往返（真实凭据管理器，见下人工步骤；单测可用内存替身测封装逻辑）。
- `ai/client.rs`：JSON 解析失败重试一次、非 2xx 归 `AI_UNAVAILABLE`、超时归类（用本地 mock transport 或注入 trait，不真联网）。

**人工 / CDP（测试库或真实库的设置页）**
1. 填地址 + 模型保存，重启后仍在；`get_settings` 返回不含密钥字段。
2. 填密钥 → 徽标「已配置」；重启仍「已配置」；输入框不回显原值；清除后「未配置」。
3. 错地址 / 断网时触发一次 AI 调用（SPEC-006 入口）返回 `AI_UNAVAILABLE`，本地记录/周页照常。

**门禁**：`npm run check:rs`、`npm run check:web` 全绿。

## 7. 实施顺序

1. 用户批准 `keyring` + HTTP 客户端依赖。
2. `secrets.rs` + `db/settings.rs` 扩展 + `commands/ai.rs` 密钥两条 + 设置页「AI」卡。
3. `ai/client.rs` + `ai/prompt.rs` + `domain/blacklist.rs`。
4. 降级与测试；回写 SPEC-001 §4.5 / §6 与 PROGRESS。

## 8. 非目标

- 不做任务提取 / 周摘要的功能与 UI（SPEC-006）。
- 不做 `propose_links` / 线提议、月/年摘要。
- 不自动 / 后台调用 AI；不做「测试连接」类独立探测请求（正文只在提取/摘要时送出）。
- 不改本地记录、周页本地块、密钥云同步或环境变量读取。