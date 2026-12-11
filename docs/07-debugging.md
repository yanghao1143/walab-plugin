# 联调：在本地把插件跑起来

这篇文档解决一个问题：**不连平台、不部署，怎么在你自己的机器上把 wasm 插件跑起来，确认它能被真实宿主接受。**

写给你的前提和上一章一样：会打开命令行、会复制粘贴。如果你刚按第 5 章打好了 `.paasplugin` 包，这一章教你在上传平台**之前**先在本地验一遍——大部分"平台不收"的问题，在这一步就能发现，省得来回上传试错。

> 对照说明：本章描述的是**当前已经上线**的本地模拟宿主（`paas-plugin-host`）。开发沙箱企业（真实安装、真实调用、看日志、真实数据）随平台后端能力上线后补齐，本章届时会加上对应章节。

## 0. 先弄懂两件事

**本地模拟宿主是什么？**

它是一个叫 `paas-plugin-host` 的命令行程序，是你电脑上的"迷你平台"。它和平台真实的宿主用的是**同一个运行引擎、同一套校验规则、同一套权限边界**——所以插件在你本地能跑起来，到平台那边的装载行为是一致的。

**它能做什么、不能做什么？**

| 能（本地验得了） | 不能（要去平台/沙箱） |
|---|---|
| 这个包平台认不认（格式、清单、wasm 合不合法） | 签名验证、上架审核 |
| 插件的 run/describe 两个接口实现得对不对 | 跨企业隔离 |
| 权限边界对不对（没授权的能力会被拦） | 真实的 lake / AI 用量数据 |
| 插件逻辑的输出对不对 | 真实安装、真实调用链 |

一句话：**本地能验"插件本身对不对"，验不了"平台流程通不通"。** 后者用开发沙箱企业（待上线）。

## 1. 装好宿主程序

在插件工程目录里编译（需要 Rust 工具链，见第 2 章）：

```powershell
cargo build --release
# 产物:
#   Windows: target\release\paas-plugin-host.exe
#   macOS/Linux: target/release/paas-plugin-host
```

## 2. 三个命令就够了

宿主只有三个命令，记住它们的分工：

```text
paas-plugin-host check    --package <包>   只校验不跑 —— 平台认不认这个包
paas-plugin-host describe --package <包>   打印插件自己报出的信息 —— describe 接口实现得对不对
paas-plugin-host run      --package <包>   调一次 run —— 插件逻辑输出对不对
```

`--package` 指向**你准备上传的那个 `.paasplugin` 包文件**，比如：

```powershell
paas-plugin-host check --package ./dist/plg_my_plugin-0.1.0.paasplugin
```

不用解开、不用改任何东西——**就是你打算上传的同一份文件**。这一点很重要：本地验的和平台用的是同一个东西，验过才算数。

> 也可以指向一个**解开的目录**（调试时方便改完直接重跑，不必每次重新打包）。目录里放 `plugin-manifest.json`（或 `.yaml`）和 `plugin.wasm`（或 `component.wasm`）即可。

## 3. 第一步：check —— 平台认不认这个包

```powershell
paas-plugin-host check --package ./dist/plg_my_plugin-0.1.0.paasplugin
```

成功会打印类似：

```text
校验通过:
  sha256      ada6a01e...
  size_bytes  437290
  keyvalue    denied
  load_micros 1015014
```

失败会告诉你**卡在哪一关**（清单、wasm、还是权限），退出码非 0。常见的几类：

- **清单问题**：字段不对、缺字段、格式不对——回第 5 章核对清单。
- **wasm 不是组件**：第 8 个字节不是 `01`——回第 5 章 1.3 节分辨组件与模块。
- **run/describe 签名不符**：插件导出的接口形状不对——回第 2 章核对构建配置。

## 4. 第二步：describe —— 插件自报家门

```powershell
paas-plugin-host describe --package ./dist/plg_my_plugin-0.1.0.paasplugin
```

打印插件 `describe()` 返回的元数据 JSON，例如：

```json
{"plugin_id":"plg_sdk_lifecycle_demo","name":"sdk-lifecycle-demo","version":"0.1.0","operations":["run"]}
```

这一步确认插件的 `describe` 接口实现正确。如果 `check` 过了但 `describe` 报错，说明插件能装载、但 `describe` 接口没写对。

## 5. 第三步：run —— 真调一次

调一次插件的 `run()`，打印它返回的内容和日志。**输入是一段 JSON**，具体形状取决于你的插件实现。

Windows 下强烈建议**把输入存到文件里读入**（命令行直接写 JSON 容易被 shell 吃掉引号）：

```powershell
# 把输入存成 input.json,然后:
type input.json | target\release\paas-plugin-host.exe run --package .\dist\plg_my_plugin-0.1.0.paasplugin
```

成功会打印插件输出，末尾附一行本次运行的资源消耗和耗时（`fuel_used` 是计算资源消耗计数、`wall_micros` 是实际耗时微秒数，一般用不到，知道即可）：

```text
{ ... 插件返回的 JSON ... }

fuel_used=218062 wall_micros=1676
```

## 6. 权限边界：模拟平台授不授权

有些能力平台默认不给。本地宿主用同样的规则，帮你提前发现"插件用了没授权的能力"：

- **键值存储（keyvalue）**：默认**不授**。用了它的插件在装载时就会被拦下。要模拟平台已授予，加 `--grant-keyvalue`。
- **lake 数据读取**：默认**拒绝**（和平台未配置该能力时一样）。要用你自己的测试数据应答，准备一个 fixture 目录：

```powershell
paas-plugin-host run --package ./dist/plg_my_plugin-0.1.0.paasplugin `
  --lake-fixture ./mydata `
  --grant-keyvalue
```

fixture 目录里按 `lake-summary\<投影名>.json` 放测试数据。只有清单里声明了对应权限的插件才拿得到。

## 7. 退出码速查

脚本里可以靠退出码判断结果：

| 码 | 含义 | 怎么办 |
|----|------|--------|
| 0 | 成功 | — |
| 2 | 命令用错了 | 核对命令和参数 |
| 3 | 包不合法（清单/wasm/格式） | 回第 5 章核对包 |
| 4 | 装载失败（含没授权的能力被拦） | 看是不是缺 `--grant-keyvalue`，或权限声明不对 |
| 5 | 插件 run/describe 报错或崩溃 | 插件自身的逻辑问题，看打印的错误 |
| 6 | 插件跑太久/太耗资源被打断 | 插件可能有死循环或效率问题 |
| 7 | 宿主自身出错 | 不太常见，排查输入文件是否损坏 |

## 8. 本地跑起来之后呢

本地三项检查（check / describe / run）都过了，说明**插件本身是对的**：格式平台认、`run`/`describe` 接口实现正确、权限边界对、逻辑输出对。

接下来才是平台流程：上传、审核、安装、真实数据下跑。这些在**开发沙箱企业**里验证——它能提供真实安装、真实调用链和日志，随平台后端能力上线后开放，本章届时补齐操作步骤。

> 记住这条边界：本地宿主验的是"插件对不对"，不是"上线流程通不通"。前者本地能闭环，后者必须上平台/沙箱。

## 9. 上传平台前核对包

保留即将交给管理员的 `.paasplugin` 原文件。用 `tar -tzf example.paasplugin` 查看归档中的 `plugin-manifest.json`、`plugin.wasm` 和可选的 `signature.json`。按[打包与签名](05-packaging-and-signing.md)核对组件文件头和整包 SHA-256。

进入目标企业和站点，从插件市场导入该文件。在「添加插件 → 打开已有插件包」中填回执的 `package_id`，点「预检插件包」，将 `package_digest` 与本地整包摘要对照。签名结果和安装请求各有独立回执，见[发布与安装](06-publish-and-install.md)。

以上操作可以核对上传的文件和平台读回的内容。验证插件调用网关或读写数据，还需要在具备相应权限的测试企业中安装并运行插件。
