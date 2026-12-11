# 02 · 快速开始：从零到在本地跑起第一个插件

> 🚀 **不想装 Rust / git？** 走云端发版路径（GitHub Actions 替你编译，纯网页操作）→ 看本仓 **[`template/` 图形化发版指南](../template/README.md)**，每一步点哪里都写清楚了。
>
> 本章是**本地开发路径**（要装 Rust），适合想改代码、想快速本地验证逻辑的人。

这一章带你**在自己的电脑上**，从零写出一个能跑的 WALAB 插件，并用本地宿主验证它「格式对、接口对、逻辑对」。全程大约 30 分钟。

完成后你会有一个能响应 `echo` / `add` / `host` 三个操作的插件，并打下继续学打包、签名、上传的基础。

## 先搞清楚：两条上传路径，本章是其中一条的配套

平台收插件包有两种方式，对应两条开发路径：

| 上传方式 | 开发路径 | 要不要装 Rust | 适合 |
|---|---|---|---|
| **拖拽上传**本地 `.paasplugin` | 本地开发：自己装 Rust 编译、本地验证 | **要装**（本章） | 想改代码、想快速本地验证逻辑 |
| **制品地址上传**（填 GitHub/Gitee 地址） | 云端发版：推个 tag，GitHub Actions 在云端替你编译出包 | **不用装** | 不写代码或偶尔发版，纯网页操作 |

**关键认知：哪怕走云端发版，平台也不帮你构建**——构建永远发生在「你自己的电脑」或「你自己的 GitHub 流水线」里，平台只收成品包。

> 本章讲的是**本地开发路径**（对应拖拽上传）。它的价值不在「编译出包」——这件事云端也能做——而在**本地快速验证**：改一行代码，几秒钟就能用本地宿主确认逻辑对不对，不用每次推 tag 等云端跑几分钟。如果你只想用模板默认逻辑、不想装任何环境，直接看本仓 `template/` 里那份「每一步点哪里都写清楚」的图形化云端发版指南，连 git 都不用装。本章先把「插件本身写对、本地验证对」这一步走通。

## 0. 准备环境（只做一次）

> 再次提醒：只有走**本地开发路径**才需要这一步。走云端发版（GitHub Actions 替你编译）的话，跳过本章直接看 `template/` 图形化指南即可，不用装下面任何东西。

本地开发需要两样东西：

1. **Rust 工具链**。去 https://rustup.rs 按提示安装（Windows 下载 `rustup-init.exe` 运行，一路回车）。装完新开一个终端，验证：

   ```sh
   rustc --version
   cargo --version
   ```

   能打印版本号即可。

2. **wasm32-wasip2 编译目标**。插件要编译成 Wasm 组件，需要加这个 target：

   ```sh
   rustup target add wasm32-wasip2
   ```

> 不需要装 Python 来跑本章。签名在插件市场网页上就能完成，只有走命令行/CI 离线签名才偶尔用到 Python（见[第 5 章](05-packaging-and-signing.md)）。

## 1. 克隆本仓，拿到模板和 SDK

```sh
git clone https://github.com/yanghao1143/walab-plugin-dev.git
cd walab-plugin-dev
```

仓里和你本章相关的有三块：

| 目录 | 是什么 |
|---|---|
| `template/` | 插件模板——你的插件代码骨架 |
| `sdk/` | 公开版 SDK + 本地模拟宿主 |
| `docs/` | 这套文档 |

## 2. 复制模板，建你自己的插件工程

把 `template/plugin` 复制出来作为一个独立工程（这里以放进 `my-plugin/` 为例）：

**Windows PowerShell：**

```powershell
Copy-Item -Recurse template\plugin my-plugin
cd my-plugin
```

**macOS / Linux：**

```sh
cp -r template/plugin my-plugin
cd my-plugin
```

`my-plugin/` 里的结构：

```text
my-plugin/
├── Cargo.toml              依赖与编译配置
├── rust-toolchain.toml     锁定 Rust 版本
├── plugin-manifest.json    清单(身份证)
├── src/
│   └── lib.rs              你的逻辑写在这里
└── wit/
    └── plugin.wit          接口定义(一般不用动)
```

## 3. 看一眼插件代码在做什么

打开 `src/lib.rs`。它做了三件事：

1. 用 `wit_bindgen::generate!` 按 `wit/plugin.wit` 生成绑定，让 Rust 代码能实现 `plugin` 世界要求的两个导出：`run` 和 `describe`。
2. `run(input)` 是**主入口**：收到一串字节（通常 JSON），解析出 `op` 字段，按操作分发——`echo` 回显、`add` 算加法、`host` 调用全部宿主 import。
3. `describe()` 返回插件自己报出的信息：插件名、版本、支持哪些操作。平台装载时调它，**不必信任上传者填的元数据，组件自己说它是谁**。

关键的一段（已简注）：

```rust
impl Guest for Plugin {
    fn run(input: Vec<u8>) -> Result<Vec<u8>, String> {
        let started = host::now_nanos();
        let req: Req = serde_json::from_slice(&input)
            .map_err(|e| format!("输入不是 JSON: {e}"))?;
        host::log("debug", &format!("收到 op={}", req.op));

        let result = match req.op.as_str() {
            "echo" => serde_json::json!({ "echoed": req.payload }),
            "add"  => serde_json::json!({ "sum": req.a + req.b }),
            "host" => { /* 调 identity/log/now_nanos 验证连通性 */ }
            other  => return Err(format!("未知 op: {other}")),
        };
        // ...序列化返回
    }
}
```

注意几个要点，它们对应平台的硬约束：

- 输入输出都是 `Vec<u8>`（裸字节），用 JSON 编解码是**你的选择**，不是平台强制。
- 错误是 `String`（人可读），宿主会原样放进响应体。
- 调宿主能力用 `host::log` / `host::now_nanos` / `host::identity`。

## 4. 编译成 Wasm 组件

在 `my-plugin/` 里：

```sh
cargo build --release --target wasm32-wasip2
```

第一次会下载依赖，稍慢。成功后产物在：

```text
target/wasm32-wasip2/release/<crate名>.wasm
```

`<crate名>` 是 `Cargo.toml` 里 `name` 字段把连字符换成下划线后的形式（模板默认 `hello_paas_plugin.wasm`）。

> **这是一个组件，不是普通模块**。`wasm32-wasip2` target 编译出来的就是 Component Model 组件。分辨方法见[第 5 章](05-packaging-and-signing.md)——平台只收组件。

## 5. 准备本地宿主

本地宿主是 SDK 提供的一个「模拟平台」程序，能在**不连平台**的情况下装载你的插件包，验证它能不能被 wasmtime 装载、授权边界对不对、逻辑输出对不对。

在 SDK 目录编译（回到仓库根）：

```powershell
cd ..\sdk            # Windows:从 my-plugin 回到仓库根再进 sdk;按你的实际路径调整
cargo build --release
```

产物：

```text
Windows:     target\release\paas-plugin-host.exe
macOS/Linux: target/release/paas-plugin-host
```

## 6. 打包并做三项检查

本地宿主加载的是**和平台同一份 `.paasplugin` 包**，也能直接加载一个解开的目录。先用最快的方式——把产物整理成一个目录验证：

```text
pkg/
├── plugin-manifest.json    从 my-plugin/ 拷来
└── plugin.wasm             就是第 4 步编出的那个 .wasm,改名为 plugin.wasm
```

然后依次做三项检查（以 Windows 为例，Unix 去掉 `.exe`、用 `/`）：

**第一项检查 `check`——平台认不认这个包：**

```powershell
target\release\paas-plugin-host.exe check --package .\pkg
```

成功会打印 sha256、大小、授权情况。**这项检查不过，上传平台一定被拒**——常见原因：wasm 不是组件、清单字段不对、`run`/`describe` 签名不符。

**第二项检查 `describe`——插件能否正确报出自己的信息：**

```powershell
target\release\paas-plugin-host.exe describe --package .\pkg
```

应打印插件自报的 JSON，例如：

```json
{"name":"hello-paas-plugin","version":"0.1.0","world":"paas:plugin/plugin@0.1.0","ops":{"echo":"...","add":"...","host":"..."}}
```

**第三项检查 `run`——真调一次逻辑：**

Windows 下建议把输入存到文件再读入（避免 PowerShell 吃掉引号）。新建 `input.json`：

```json
{"op":"add","a":40,"b":2}
```

```powershell
type input.json | target\release\paas-plugin-host.exe run --package .\pkg
```

成功会打印插件返回，末尾附一行本次运行的资源消耗和耗时（`fuel_used` 是运行时计算资源消耗计数、`wall_micros` 是实际耗时微秒数，一般用不到，知道即可）：

```text
{"op":"add","plugin":"hello-paas-plugin","result":{"a":40,"b":2,"sum":42},"elapsed_nanos":...}

fuel_used=... wall_micros=...
```

再试 `echo` 和 `host`：

```json
{"op":"echo","payload":{"hello":"world"}}
{"op":"host"}
```

`host` 这个操作会真实调用 `identity`/`log`/`now_nanos` 三个宿主 import，用来验证连通性——返回里能看到宿主身份 JSON 和一次 `log` 调用的耗时。

## 7. 把 `add` 换成你自己的逻辑

到这里你已经把模板跑起来了。现在改 `src/lib.rs`，比如加一个 `upper` 操作把字符串转大写：

```rust
"upper" => serde_json::json!({ "upper": req.payload.as_str().unwrap_or("").to_uppercase() }),
```

重新 `cargo build --release --target wasm32-wasip2`，把新的 wasm 拷进 `pkg/plugin.wasm`，再跑一次 `run` 验证。**这就是开发循环**：改代码 → 编译 → 本地宿主验证。

## 8. 你已经到哪一步了

✅ 三项检查都过，说明**插件本身是对的**：格式平台认、`run`/`describe` 两个接口实现正确、授权边界对、逻辑输出对。

接下来才是「上线流程」：

| 想做 | 看哪章 |
|---|---|
| 搞清楚清单每个字段 | [第 3 章 清单字段](03-manifest.md) |
| 用平台能力（lake 汇总、键值存储） | [第 4 章 平台能力](04-platform-capabilities.md) |
| 打包、签名，产出正式 `.paasplugin` | [第 5 章 打包与签名](05-packaging-and-signing.md) |
| 上传到平台 / 发版安装 | [第 6 章 发布与安装](06-publish-and-install.md) + 本仓 `template/` 图形化发版指南 |
| 本地排错、退出码 | [第 7 章 调试](07-debugging.md) |

> **边界提醒**：本地宿主验的是「插件对不对」，不是「上线流程通不通」。前者本地能闭环，后者必须上平台/沙箱。两件事别混。
