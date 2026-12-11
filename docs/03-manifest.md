# 03 · 插件清单 `plugin-manifest.json` 全部字段

清单是插件的「身份证 + 说明书」。平台拿到你的包，第一件事就是读这份清单来决定**认不认你、给你什么权限、把你放到哪**。所以它的格式要求很严格：**多一个自造字段都会被拒**（封闭清单校验）。

本章按后端 Wasm 插件（`backend-wasm-plugin`）这条主路径，逐个字段讲清楚「填什么、有什么规矩、填错会怎样」。

> 平台只认契约 schema `paas.plugin-manifest.v1` 这一份权威定义。本章是它的「人话版」；两者冲突时以 schema 为准。

## 1. 一个最小可用的清单

先看你最终要交出来的样子（这也是[第 2 章](02-quickstart.md)用的那份）：

```json
{
  "manifest_schema_version": "paas.plugin-manifest.v1",
  "plugin_id": "plg_hello_paas",
  "plugin_type": "backend-wasm-plugin",
  "version": "0.1.0",
  "display_name": "Hello WALAB 插件",
  "vendor_id": "your-vendor-id",
  "summary": "一句话介绍这个插件做什么",
  "runtime": {
    "kind": "wasm-component",
    "entry": "paas:plugin@0.1.0#plugin.run"
  },
  "wit_package": "paas:plugin@0.1.0",
  "wit_world": "plugin",
  "capabilities": {
    "required": [],
    "optional": []
  }
}
```

**必填**的只有 6 个顶层字段：`manifest_schema_version`、`plugin_id`、`plugin_type`、`version`、`runtime`、`capabilities`。其余都是可选，但建议把 `display_name`、`vendor_id`、`summary` 填上，市场目录和安装确认页会更友好。

## 2. 顶层字段逐个讲

| 字段 | 必填 | 填什么 | 规矩（违反被拒） |
|---|---|---|---|
| `manifest_schema_version` | ✅ | 固定字符串 `paas.plugin-manifest.v1` | 必须一字不差；旧版清单族已全部废弃，无兼容窗口 |
| `plugin_id` | ✅ | 插件唯一 ID | 必须以 `plg_` 开头，后面只用**小写字母、数字、下划线**，最长 64 字符。同一企业内唯一，装上后**改不得** |
| `plugin_type` | ✅ | 插件类别 | 后端 Wasm 插件固定填 `backend-wasm-plugin`（其他类别见第 6 节） |
| `version` | ✅ | 版本号 | 三段数字 `主.次.补丁`（如 `0.1.0`），可带预发布后缀（如 `1.2.3-beta.1`），最长 64 字符；**不支持** `+build` 构建元数据 |
| `runtime` | ✅ | 运行方式，见第 3 节 | 对象 |
| `capabilities` | ✅ | 权限声明，见第 4 节 | 对象，至少要有 `required` 数组 |
| `display_name` | 可选 | 给人看的名字 | 1～256 字符 |
| `vendor_id` | 可选 | 作者/厂商标识 | 1～256 字符。注意：这只是「包里声明的署名」，**不会**把包的所有权转给别人，也不构成已验证的发布者身份 |
| `summary` | 可选 | 一句话介绍 | 最长 1024 字符 |
| `display_name_locales` | 可选 | 多语言显示名 `{ "zh-CN": "...", "en": "..." }` | 两个键都要给；只做展示，绝不参与身份/路由/授权 |

## 3. `runtime`：插件怎么跑

```json
"runtime": {
  "kind": "wasm-component",
  "entry": "paas:plugin@0.1.0#plugin.run",
  "profile": "small"
}
```

| 字段 | 填什么 | 说明 |
|---|---|---|
| `kind` | `wasm-component` 或 `ui-iframe` | 后端 Wasm 插件用 `wasm-component`；纯前端页面插件用 `ui-iframe` |
| `entry` | 入口标识 | 后端 Wasm 插件**必须**精确等于 `paas:plugin@0.1.0#plugin.run`；`ui-iframe` 则填 iframe 入口相对路径（不许用通配符源） |
| `profile` | `small` / `medium` / `large` | 可选资源档位，不填用默认 |

配套的两个字段（`wasm-component` 时必填）：

| 字段 | 填什么 |
|---|---|
| `wit_package` | 固定 `paas:plugin@0.1.0` |
| `wit_world` | `plugin`（基础世界）或 `plugin-keyvalue`（要用键值存储时，见[第 4 章](04-platform-capabilities.md)） |

> **为什么是固定的？** 平台对后端 Wasm 插件只认 `paas:plugin@0.1.0` 这一个 WIT 包、这一条 `plugin.run` 入口。这三者必须和你编译时用的 wit 包/世界完全一致，否则装载期就会被拒。模板仓库已经替你配好，一般不用改。

## 4. `capabilities`：声明你要什么权限

```json
"capabilities": {
  "required": ["analytics.lake.read.v1"],
  "optional": []
}
```

- `required`：插件**必须**拥有的权限，缺了跑不起来。
- `optional`：可选权限，有更好、没有也能跑。

每条权限是一个**点分 capability id**，语法和「禁表」都有严格规定：

### 4.1 语法

```text
^[a-z][a-z0-9_-]*(\.[a-z0-9_-]+)+(\.v[1-9][0-9]*)?$
```

- 至少两段点分，段内用小写字母/数字/下划线/连字符，首字符必须是小写字母。
- 新声明**必须带 `.vN` 版本后缀**（N≥1，无前导零），例如 `analytics.lake.read.v1`。
- 最长 128 字符。

### 4.2 真实可用的 capability id（只列已上线的）

| capability id | 作用 | 怎么用 |
|---|---|---|
| `analytics.lake.read.v1` | 只读数据湖有界汇总（如 AI 用量） | 声明后插件可调 `host.lake_summary`，运行时按授权放行 |
| `plugin.runtime.keyvalue.v1` | 插件私有键值存储读写 | 配合 `wit_world: "plugin-keyvalue"`，授权生效状态见[第 4 章](04-platform-capabilities.md) |

> **常见误区**：`platform.log` 这种写法**不是**一个受管 capability id——写日志用的 `host.log` 是宿主基础能力，不需要也不靠 capability 声明。模板里把它写进 `required` 只是历史遗留的占位，不影响校验（它语法合法、也不在禁表），但它**不代表任何权限**。

### 4.3 禁表（写了必被拒）

有些能力无论声明与否、宿主是否愿意，**一律不授予**。例如（不完整列举）：`customer_data.read`、`secret.read_plaintext`、`prod.deploy`、`license.issue`、`grant.create`、`tax.submit`、`ot.command` 等。完整禁表以平台契约为准。这些是给「读客户明文数据」「改生产部署」这类高危操作划的红线。

### 4.4 越权会怎样

你在清单里声明了权限，**不代表平台就给你**。声明只是「申请」：安装时的权限确认页会把它展示给企业管理员，运行时才按「实际授权」放行。插件用到没声明/没授权的能力，运行期会被拒。详见[第 8 章](08-security-and-review.md)。

## 5. `config_schema`：声明非秘密配置项（可选）

如果你的插件需要企业管理员填一些**非秘密**的配置（比如「同步间隔分钟数」「默认仓库名」），可以用 `config_schema` 声明这些字段，平台据此渲染配置表单：

```json
"config_schema": {
  "type": "object",
  "properties": {
    "sync_interval_minutes": { "type": "number", "title": "同步间隔(分钟)" },
    "default_repo": { "type": "string", "title": "默认仓库" }
  },
  "required": ["sync_interval_minutes"],
  "additionalProperties": false
}
```

规矩：

- 只是**表单元数据**的一个受限 JSON Schema 子集：不许放具体值、默认值、秘密字段、引用或嵌套 schema。
- `required` 里列的每个键必须也出现在 `properties` 里。
- **只声明不授权**：写了 `config_schema` 不等于配置存储已激活——配置的读写端点是独立能力。
- 秘密（密钥、口令）**永远不要**放这里。

## 6. 其他类别与高级字段（简要）

清单 schema 还支持几类进阶用法，后端 Wasm 插件开发者多数用不到，列在这里备查：

| 字段 / 类别 | 干什么 | 备注 |
|---|---|---|
| `plugin_type` 其他取值 | `ui-page-plugin`、`ui-widget-plugin`、`edge-connector-plugin` 等 | 类别只是目录归类，**不**等于已运行、已授权；运行方式仍由 `runtime.kind` 决定 |
| `backend_runtime` | 混合型 `ui-iframe` 插件声明的后端 Wasm 运行时 | 只允许 `runtime.kind` 为 `ui-iframe` 时出现；`wasm-component` 时不许出现 |
| `menu_entries` | 声明插件菜单（含 GVA 投影） | 只有显式带 `gva` 对象的菜单才投影到 GVA；菜单键由 `plugin_id` 派生 |
| `apis` | 声明插件 API | `api_id` 由服务端分配，键是稳定声明键 |
| `target_surfaces` | 声明交付界面（`pc_web_host` / `app_flutter_webview`） | 只选渲染目标，不授予角色/权限 |
| `data_products` | 声明数据产品元数据 | `produced_by_capability` 必须引用一个已声明的 capability；**声明不产生任何能力或跨插件访问权** |

> 这些字段的细节以 schema 为准；本章不展开是因为后端 Wasm 插件主路径用不到。需要时按 schema 的字段约束填，别自造键。

## 7. 校验清单（写完自查）

- [ ] 能被 JSON 解析（无多余逗号、无中文引号、除菜单外无 `null`）
- [ ] 6 个必填字段齐全
- [ ] `plugin_id` 以 `plg_` 开头、只用小写/数字/下划线、≤64 字符
- [ ] `version` 是三段数字（要发新内容时已递增）
- [ ] `runtime.entry` 精确等于 `paas:plugin@0.1.0#plugin.run`（后端 Wasm）
- [ ] `wit_package` / `wit_world` 与编译时一致
- [ ] capability id 都带 `.vN` 后缀、不在禁表
- [ ] **没有**任何 schema 之外的自造字段

写完清单，下一步是把它和程序一起打成包：[第 5 章 打包与签名](05-packaging-and-signing.md)。清单里每一项能力怎么用，看[第 4 章 平台能力](04-platform-capabilities.md)。
