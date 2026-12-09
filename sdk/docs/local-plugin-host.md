# 本地模拟宿主（Local Plugin Host）

> svc-plugin-registry#15 第 9 步①。面向**外部插件开发者**：不连平台、不部署，
> 在你自己的机器上把 wasm 插件跑起来，验证插件逻辑能不能被真实宿主接受。

`paas-plugin-host` 是 `svc-plugin-runtime`（平台真实宿主）的**行为镜像**——
同一个 wasmtime 48、同一组 WIT 世界、同一条装载管线、同一套授权边界。它不是
另一套宿主，也不发明新接口。插件在本地能跑通，到平台侧的装载语义是一致的。

**它不做什么（边界，先读这条）：** 本地宿主**不**模拟签名验证、上架审核、
跨企业隔离、真实 lake/AI 用量数据。那些在平台侧。本地只有「插件能不能被
wasmtime 装载 + 授权边界对不对 + 插件逻辑输出对不对」这一层。

## 编译

```powershell
cargo build --release
# 产物:target/release/paas-plugin-host.exe(Windows)/ paas-plugin-host(Unix)
```

## 三个命令

```text
paas-plugin-host check    --package ./dist   只校验不跑
paas-plugin-host describe --package ./dist   装载并打印组件自述
paas-plugin-host run      --package ./dist   调一次 run(),打印输出与日志
```

`--package` 指向**平台上传的同一份 `.paasplugin` 包文件**（`.tar.gz`），或一个解开的目录。

宿主吃的就是你准备上传平台的那个包——不用手工解开、不用重命名、不用补 wit 文件：

```powershell
paas-plugin-host check --package ./dist/plg_my_plugin-0.1.0.paasplugin
```

**包内成员（与平台上传格式一致）：**

```text
plugin-manifest.json     # paas.plugin-manifest.v1(JSON,平台上传格式权威)
plugin.wasm              # 编译出的 wasm 组件(上传格式权威成员名)
```

也兼容**解开的目录**（方便调试）。目录模式下规则放宽：

```text
dist/
  plugin-manifest.json   # 或 plugin-manifest.yaml —— 双认可,JSON 优先
  plugin.wasm            # 或 component.wasm(平台物化产物名) —— 双认可,plugin.wasm 优先
                         #   也接受 component.wat 便于手写小插件调试
  wit/world.wit          # 可选:独立 WIT 源(平台包不含;有则交叉校验,无则从二进制抽)
  fixtures/              # 可选:本地 fixture 数据(见下)
```

> 关键：wasmtime 装载只需要 wasm 组件字节。WIT 世界声明宿主**直接从组件二进制里
> 抽取校验**（与平台装载期同一判定），不要求你单独提供 wit 文件。

### check：装载前校验

只走装载管线，不调用插件。验证清单 schema、wasm 合法性、组件**实际导出**的
run/describe 签名（从二进制抽，与平台装载期同一判定）、授权 import 形状。退出码
非 0 即被拒（见下表）。用于快速回答「我这个包平台认不认」。

### describe：组件自述

装载成功后调用组件的 `describe()`，打印插件自报的元数据 JSON。用于确认
插件的 `describe` 导出接线正确。

### run：调一次

调一次 `run()`，打印插件返回的 bytes（按 UTF-8 显示）与宿主捕获的插件日志。
输入可经 `--input '<JSON>'` 传入，缺省从 stdin 读。

```powershell
# 推荐经文件喂输入,避免 shell 转义/编码破坏 JSON(Windows 尤其):
type input.json | target\release\paas-plugin-host.exe run --package .\dist
```

## 授权边界（与平台一致）

- **`wasi:keyvalue`（plugin-keyvalue 世界）**：缺省**不授**。用了 keyvalue 的
  组件在**链接期就被拒**（instantiate 失败）。要模拟平台已授予，加
  `--grant-keyvalue`。
- **`host.lake-summary`（analytics.lake.read.v1）**：缺省 **fail-closed**——
  插件调用会拿到「lake summary unavailable: no lake authority wired」，
  与平台未接线时的行为逐字一致。要用本地数据应答，提供 fixture：

```text
--lake-fixture ./mydata        # 该目录放 fixtures
# 或缺省读 <package>/fixtures
```

fixture 布局：`<fixture-root>/lake-summary/<projection>.json`，例如
`fixtures/lake-summary/ai-usage.json` 对应 AI 用量投影。只有 manifest 声明了
`analytics.lake.read.v1` 的插件才会被授予该读取能力。

## 退出码

| 码 | 含义 |
|----|------|
| 0 | 成功 |
| 2 | 用法错误（未知命令/缺参） |
| 3 | invalid package（清单/WIT/wasm 校验失败或形状不符） |
| 4 | instantiate 失败（含未授权 import 被拒） |
| 5 | 插件 `run`/`describe` 返回错误或 trap |
| 6 | fuel/epoch 超限 |
| 7 | 宿主内部错误 |

## 与平台的差异（有意简化，语义不减）

本地宿主简化了**规模**，不简化**语义**：

- 不开池化分配器、不跑独立 epoch ticker 线程（用 store deadline）、不缓存多组件。
- `wasi:http` / `wasi:tls` / `wasi:config` 三个 WASI 扩展第一期**不模拟**
  （无状态 world `plugin` 用不到）；用到时按 runtime 同法接入。

这些不影响「插件能否被装载、授权边界是否正确」这一核心命题。

## 参考实现

- 宿主逻辑：`src/local_host/`（每一处注释标注对应 `svc-plugin-runtime/src/runtime.rs` 的行）
- CLI：`src/bin/paas_plugin_host.rs`
- 单元测试：`tests/local_host.rs`（授权决策层）
- 示例组件：`guest/`（lifecycle demo，可 `cargo build --release --manifest-path guest/Cargo.toml --target wasm32-wasip2` 编出 wasm 后喂给宿主）
