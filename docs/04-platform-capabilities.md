# 04 · 平台能力怎么用

插件跑在沙箱里，**不能直连**任何数据库、缓存、消息队列、对象存储。要用平台能力，唯一的办法是调用「宿主 import」——平台宿主提供的一组函数，由平台网关和数据网关代理到真实中间件，并按你清单里声明的权限放行。

本章逐个讲当前**真实可用**的能力：在清单里怎么声明、SDK/代码里调哪个函数、背后走哪条链路、会返回什么错误、租户隔离下能看到什么。

> **先立一条规矩**：本章只写已上线能力。没上线的标「暂不可用」——不要照着 WIT 里没实现的接口写代码，否则运行期会拿到一个永远失败的调用。

## 1. 能力总览

| 能力 | 调用接口 | 清单声明 | 授权 | 状态 |
|---|---|---|---|---|
| 结构化日志 | `host.log(level, msg)` | 无需声明 | 基础能力，默认有 | ✅ 可用 |
| 宿主身份 | `host.identity()` | 无需声明 | 基础能力，默认有 | ✅ 可用 |
| 单调时钟 | `host.now_nanos()` | 无需声明 | 基础能力，默认有 | ✅ 可用 |
| 数据湖有界汇总 | `host.lake_summary(...)` | `analytics.lake.read.v1` | 运行时按授权逐次放行 | ✅ 可用（需授权） |
| 键值存储 | `wasi:keyvalue/store` | `plugin.runtime.keyvalue.v1` + `plugin-keyvalue` 世界 | ⚠️ 授权持久化未生效 | ⚠️ 接口在、授权有限 |
| 数据文档读写 | — | — | — | ⛔ 暂不可用 |
| 缓存 / 消息 / 对象存储 / 模型调用 | — | — | — | ⛔ 暂不可用 |

## 2. 基础能力：日志、身份、时钟（无需声明）

这三个是**基础世界 `plugin` 自带的宿主 import**，不需要在清单里声明任何 capability，每个后端 Wasm 插件都能直接用。

### 2.1 结构化日志 `host.log`

```text
log: func(level: string, message: string)
```

写一条结构化日志。`level` 取 `trace|debug|info|warn|error`，其他值按 `info` 处理。日志进平台的 tracing 系统，是你在沙箱里排障的**第一手信息**——插件没有控制台、没有文件，出了错全靠它。

```rust
host::log("info", "开始处理订单同步");
host::log("debug", &format!("收到 op={}", req.op));
host::log("error", &format!("校验失败: {reason}"));
```

> 在本地宿主里，`run` 命令会把插件写的日志一并打印出来；在平台上，日志随调用链走，可在日志/调用记录里按 request_id 检索。

### 2.2 宿主身份 `host.identity`

```text
identity: func() -> string
```

返回一段 JSON 文本，形如 `{"service","version","instance","namespace","group"}`，告诉你这个插件正跑在哪个服务、哪个版本上。东西向调用链排障时，这是定位「到底谁在执行我的插件」的关键。

### 2.3 单调时钟 `host.now_nanos`

```text
now-nanos: func() -> u64
```

返回宿主单调时钟的纳秒数。插件自测耗时用（比如统计一次计算花了多久）。它叫「单调」是因为只保证递增、不代表真实墙钟时间——别拿它当当前时间用。

## 3. 数据湖有界汇总 `host.lake_summary`（需授权）

这是**第一个需要清单声明 + 平台授权**的能力，也是理解「权限怎么运作」的最好例子。

### 3.1 接口签名

```text
lake-summary: func(projection: string, date-from: string, date-to: string) -> result<string, string>
```

| 参数 | 填什么 |
|---|---|
| `projection` | 注册投影名，1～128 字符，不含 `/`、`%`。固定值 `"ai-usage"` 表示 AI 用量汇总 |
| `date-from` / `date-to` | 日期范围，`YYYY-MM-DD` |

- **成功**：返回有界聚合结果的 JSON 文本。宿主**不解释**这段内容（和 `run` 一样，输入输出都是未加工的原样字节，由你自己解析）。
- **失败**：返回人可读的错误字符串。注意——**拒绝发生在读湖之前**，越权或输入越界根本不会碰到数据。

### 3.2 在清单里声明

```json
"capabilities": {
  "required": ["analytics.lake.read.v1"],
  "optional": []
}
```

### 3.3 背后走哪条链路（为什么要授权）

```text
插件 host.lake_summary
   │
   ▼
插件运行时
   │  ① 先向能力网关请求 analytics.lake.read.v1 的权威决策
   ▼
能力网关  ── 独立核对:签名上下文 + 唯一运行安装 + 该数据产品的授权 + License 额度
   │  ② 全部通过才代理一次有界查询,用自己的可信上下文
   ▼
数据网关  →  数据湖有界 summary
```

关键点：

- **运行时自己不持有数据网关权限**。每次调用前都现场取一次授权决策，**绝不缓存**——拒绝了就连数据网关都碰不到。
- 授权绑定在「企业 + 站点 + 插件 + 安装实例」上，所以**租户隔离是天然的**：你只能看到自己企业被授权的那部分汇总数据，看不到别的企业的。
- 空结果或部分内容缺失的结果**不会被伪造**——要么是真数据，要么明确报错。

### 3.4 本地怎么测

本地宿主默认**拒绝** lake 查询（和平台未配置该能力时行为一致）：直接调会拿到 `lake summary unavailable: no lake authority wired`。要用你自己的测试数据应答，准备一个 fixture 目录，按 `lake-summary/<投影名>.json` 的路径规则放数据文件：

```powershell
paas-plugin-host run --package ./dist/plg_my_plugin-0.1.0.paasplugin --lake-fixture ./mydata
```

只有清单里声明了 `analytics.lake.read.v1` 的插件，本地宿主才会授予这项读取。

## 4. 键值存储 `wasi:keyvalue`（接口在，授权有限——如实说明）

键值存储让插件能持久化一小块**私有**键值数据（比如同步游标、上次处理到哪一条）。它走的世界**不是**基础 `plugin`，而是 opt-in 的 `plugin-keyvalue`。

### 4.1 接口（WASI 标准）

`plugin-keyvalue` 世界额外引入 `wasi:keyvalue/store@0.2.0-draft`，提供：

| 操作 | 作用 |
|---|---|
| `open(identifier)` | 打开一个桶（bucket） |
| `bucket.get(key)` | 读，键不存在返回 `none` |
| `bucket.set(key, value)` | 写（覆盖或新建） |
| `bucket.delete(key)` | 删 |
| `bucket.exists(key)` | 查存在性 |
| `bucket.list-keys(cursor)` | 分页列键 |

错误是闭集：`no-such-store`（桶标识不认识）、`access-denied`（无权访问该桶）、`other(消息)`。

### 4.2 怎么声明

要同时满足两件事：

```json
"wit_world": "plugin-keyvalue",
"capabilities": {
  "required": ["plugin.runtime.keyvalue.v1"],
  "optional": []
}
```

### 4.3 ⚠️ 授权现状（重要，别踩坑）

- 运行时**会**按授权在链接期接入或拒斥这个世界：`grants.keyvalue == false`（含 dev-preview）时，用了 keyvalue 的组件在**链接期就被拒**（instantiate 失败），根本没机会跑。
- 但「把 `grants.keyvalue` 持久化并生效」依赖平台侧一个**尚未落地**的授权策略存储环节。所以**当前在平台上能真正授权成功的情况有限**——不要假设它已稳定可用。
- **本地开发不受影响**：本地宿主加 `--grant-keyvalue` 就能模拟平台已授权，正常开发和测试你的键值逻辑：

```powershell
paas-plugin-host run --package ./dist/plg_my_plugin-0.1.0.paasplugin --grant-keyvalue
```

> 结论：**可以**用 `plugin-keyvalue` 世界开发键值插件并在本地验证；但上线到平台、依赖真实键值授权前，先确认该能力的授权持久化已生效（关注本仓文档更新）。

## 5. 暂不可用的能力（不要虚构）

下面这些平台中间件能力**当前没有**对插件开放的可用接口，文档不虚构造假。它们会随平台后端能力上线后在本章补齐：

| 能力 | 状态 |
|---|---|
| 平台数据库业务数据读写（数据文档） | ⛔ 暂不可用 |
| 缓存 | ⛔ 暂不可用 |
| 消息队列 | ⛔ 暂不可用 |
| 对象存储 | ⛔ 暂不可用 |
| 模型调用（AI） | ⛔ 暂不可用 |

> 注意区分：「数据湖汇总」是能**只读**查平台已经聚合好的数据（如 AI 用量），不等于「能用平台数据库存你自己的业务数据」。后者（数据文档）是独立能力，尚未开放。如果你的插件需要持久化业务数据，当前可行的是用上面的**键值存储**（授权生效后）。

## 6. 身份与租户上下文

插件每一次运行都绑定在「企业（tenant）+ 站点（site）+ 插件 + 安装实例」上，这个上下文由平台用签名信封下发、运行时核验，**插件自己报的不算数**。含义：

- 你能读到的数据，天然被限制在本企业范围内；**跨企业访问一律 404**——不是「没权限」的提示，而是那个东西在你眼里根本不存在。
- 授权、配额、审计都按这个上下文记账。
- 你不需要、也不能自己拼身份头或伪造上下文——网关和运行时会拒绝任何不可信的输入。

## 7. 错误码怎么读

能力调用的错误分两类：

- **宿主 import 返回的 `result` 错误**（人可读字符串）：如 lake 的「未授权 / 依赖不可用 / 输入越界」。这些发生在插件内部，由你决定如何处理（重试、降级、报错给调用方）。
- **平台接口返回的结构化错误码**（上传、预检、安装等阶段）：如 `tenant_admin_required`、`wasm_not_component`、`signature_invalid`、`capability 越权`。完整列表见[第 9 章 FAQ](09-faq.md)和[第 6 章](06-publish-and-install.md)。

排查问题永远从这里入手：先看插件日志（`host.log`），再按 request_id 查平台侧调用记录。[第 7 章](07-debugging.md)有完整的本地三项检查排查法。
