# WALAB Wasm 插件 SDK（Rust）

面向 WASM 插件开发者的 Rust SDK：**写出符合 WALAB 平台规范的插件**，并用**本地模拟宿主**在自己机器上把插件跑起来验证——不连平台、不部署。

> License: Apache-2.0 OR MIT

## 这个仓库给你什么

| 内容 | 用途 |
|---|---|
| `wit/plugin.wit` | 插件与平台之间的**权威接口契约**：你的插件必须实现 `run` / `describe` 导出，能调用的宿主能力就这四个（`log` / `identity` / `now-nanos` / `lake-summary`） |
| Rust 库（`src/lib.rs`） | 清单校验、WIT 世界校验、能力策略、schema 驱动的 UI 构建器、生命周期信封适配 |
| `paas-plugin-host`（`src/bin/`） | **本地模拟宿主**：平台真实宿主的行为镜像，让你在本地验证插件能否被装载、授权边界是否正确 |
| `guest/` | 可编译运行的示例插件（lifecycle demo） |
| `docs/` | quickstart、API、本地宿主完整指南 |

## 快速上手

### 1. 编译本地宿主

```sh
cargo build --release
# 产物:target/release/paas-plugin-host(Unix)/ paas-plugin-host.exe(Windows)
```

或用 cargo install 装到 PATH：

```sh
cargo install --path . --locked
paas-plugin-host --help
```

### 2. 准备一个插件包目录

`--package` 指向解开的 `.paasplugin` 目录：

```text
dist/
  plugin-manifest.yaml     # paas.plugin-manifest.v1
  wit/world.wit            # 世界声明
  component.wasm           # 编译出的 wasm 组件
  fixtures/                # 可选:本地 fixture 数据
```

### 3. 本地验证

```text
paas-plugin-host check    --package ./dist   # 只校验不跑:平台认不认这个包
paas-plugin-host describe --package ./dist   # 打印组件自述 describe()
paas-plugin-host run      --package ./dist   # 调一次 run(),看输出与日志
```

详见 [docs/local-plugin-host.md](docs/local-plugin-host.md) 与 [docs/quickstart.md](docs/quickstart.md)。

## 本地宿主是什么、不是什么

`paas-plugin-host` 是平台真实宿主（svc-plugin-runtime）的**行为镜像**：同一个 wasmtime 48、同一组 WIT 世界、同一条装载管线、同一套授权边界。

- **是**：验证你的插件能否被 wasmtime 装载、授权 import 形状是否正确、`run`/`describe` 进出与错误语义是否对。
- **不是**：不模拟签名验证、上架审核、跨企业隔离、真实数据。那些在平台侧（开发沙箱）。

### 授权边界（与平台一致）

- **`wasi:keyvalue`**：缺省不授，用了它的组件在**链接期就被拒**。加 `--grant-keyvalue` 模拟平台已授予。
- **`host.lake-summary`**：缺省 fail-closed，与平台未接线时逐字一致。用 `--lake-fixture <目录>` 以本地 fixture 应答，布局 `<目录>/lake-summary/<projection>.json`。

## 退出码

| 码 | 含义 |
|----|------|
| 0 | 成功 |
| 2 | 用法错误 |
| 3 | invalid package（清单/WIT/wasm 校验失败） |
| 4 | instantiate 失败（含未授权 import 被拒） |
| 5 | 插件 run/describe 返回错误或 trap |
| 6 | fuel/epoch 超限 |
| 7 | 宿主内部错误 |

## 仓库结构

```text
src/lib.rs            SDK 库入口(清单/生命周期/UI schema)
src/local_host/       本地模拟宿主(库,可被其他工具复用)
src/bin/paas_plugin_host.rs   paas-plugin-host CLI
wit/plugin.wit        权威 WIT 接口契约 + deps/keyvalue
guest/                示例插件(lifecycle demo)
tests/                库与宿主授权决策测试
docs/                 quickstart / API / 本地宿主指南
contracts/ui/         UI schema 契约
```

## 编译示例插件

```sh
cargo build --release --manifest-path guest/Cargo.toml --target wasm32-wasip2
```

编出的 wasm 组件即可喂给 `paas-plugin-host run`。

## 许可

Apache-2.0 OR MIT，任选其一。
