# kv-notes · 键值便签示例插件

一个**覆盖数据读写 + 配置项声明 + 权限声明**的完整示例：用 `wasi:keyvalue` 键值存储实现一个简单的「便签」插件，提供增、删、查、列四个操作。

> 这是比仓根 `template/` 更进一步的示例——`template` 只做无状态计算，这个示例演示**插件怎么持久化自己的数据**。

## 覆盖点对照

| 要求 | 本示例怎么覆盖 |
|---|---|
| 数据读写 | `wasi:keyvalue/store` 的 `set/get/delete/list-keys`，操作 `add/get/delete/list` |
| 权限声明 | 清单 `capabilities.required: ["plugin.runtime.keyvalue.v1"]` |
| 配置项 | 清单 `config_schema` 声明 `store_bucket`、`max_note_len` 两个非秘密配置 |
| 前端页面 | 见下方「关于前端页面」的诚实说明 |

### 关于前端页面（诚实说明）

本示例是**纯后端** `backend-wasm-plugin`（`runtime.kind = wasm-component`），不带前端页面。带页面的插件是 `ui-page-plugin`（`runtime.kind = ui-iframe`）或混合插件，那是一条独立的交付路径（ui 资源打包、菜单注册、渲染），不在本示例范围。后端能力的「数据读写 / 配置 / 权限」三件事本示例已完整覆盖并可编译运行。

## 目录结构

```text
kv-notes/
├── plugin/                  插件工程
│   ├── Cargo.toml
│   ├── rust-toolchain.toml
│   ├── plugin-manifest.json   ← 权限 + 配置声明都在这
│   ├── src/lib.rs             ← add/get/list/delete 四个操作
│   └── wit/                   paas:plugin/plugin-keyvalue 世界 + wasi:keyvalue 依赖
├── input-add.json           本地验证输入:写一条便签
├── input-list.json          本地验证输入:列出全部键
└── README.md                本文件
```

## 前置

- Rust 工具链 + `wasm32-wasip2` target（见[第 2 章](../../docs/02-quickstart.md)第 0 步）
- 本仓 `sdk/` 编译出的本地宿主 `paas-plugin-host`

## 编译

```sh
cd plugin
cargo build --release --target wasm32-wasip2
```

产物：`plugin/target/wasm32-wasip2/release/kv_notes_plugin.wasm`（已验证是组件：头部第 7 字节 `01`）。

## 本地验证：三项检查

把产物整理成一个目录（`plugin-manifest.json` + 改名后的 `plugin.wasm`），或用打包好的 `.paasplugin`。关键是**键值存储默认不授权**，必须加 `--grant-keyvalue` 模拟平台已授权：

```powershell
# 第一关:平台认不认(注意要加 --grant-keyvalue,否则 import 了 keyvalue 的组件在链接期被拒)
paas-plugin-host check --package ./pkg --grant-keyvalue

# 第二项检查:插件能否正确报出自己的信息(describe)
paas-plugin-host describe --package ./pkg --grant-keyvalue
```

`describe` 应打印：

```json
{"name":"kv-notes-plugin","version":"0.1.0","world":"paas:plugin/plugin-keyvalue@0.1.0","ops":{"add":"...","get":"...","list":"...","delete":"..."},"capabilities":["plugin.runtime.keyvalue.v1"],"config":["store_bucket","max_note_len"]}
```

第三项检查 `run` 真调一次：

```powershell
# 写一条便签(Windows 用文件读入输入避免引号被吃掉)
type input-add.json | paas-plugin-host run --package ./pkg --grant-keyvalue
```

预期输出（`key` 由宿主时钟生成，每次不同）：

```json
{"op":"add","plugin":"kv-notes-plugin","ok":true,"result":{"key":"note-...","stored_len":25},"elapsed_nanos":...}
```

> **本地验证的局限**：本地宿主的 keyvalue 是**内存后端**，每次 `run` 都是全新实例——所以你 `add` 之后再 `list` 是看不到上一条的（跨调用不保留）。这是本地简化的规模差异，不是插件逻辑错。验证重点是 `add`/`get`/`delete` 单次调用内部确实走了 `set`/`get`/`delete` 并成功返回。平台上授权生效后才是持久化存储。

### 负对照：不授权就被拒

不加 `--grant-keyvalue` 再跑 `check` 或 `run`，组件会在**链接期/实例化时被拒**——这正是平台的权限拦截语义：用了没授权的 keyvalue，连跑的机会都没有。

```powershell
paas-plugin-host check --package ./pkg
# 预期:实例化失败,提示 import 了未授权的 keyvalue,退出码 4
```

## 上线提醒

⚠️ 键值存储在**平台上的授权持久化尚未完全生效**（依赖平台侧授权策略存储落地，见[第 4 章](../../docs/04-platform-capabilities.md)第 4.3 节）。本示例用于**开发和学习**数据读写的写法；部署到平台依赖真实键值授权前，先确认该能力已生效。
