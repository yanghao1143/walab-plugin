# 打包与签名

这篇文档解决两个问题：**怎样从零做出一个可以上传的 `.paasplugin` 插件包**，以及**怎样给包签名**。

写给你的前提只有一个：会打开命令行、会复制粘贴。每个概念第一次出现时都会先用大白话解释；每条命令都给出可直接复制的完整版本。如果某一节暂时用不上（比如签名），可以先跳过，先完成第一次上传，再回来补。

> 本章以开发者自行构建的后端 Wasm 组件为例。打包后可以从固定的 GitHub、Gitee 提交导入，或在插件市场拖入本地文件。

## 0. 先弄懂四个概念

**插件包（`.paasplugin`）是什么？**
它就是一个改了扩展名的 `.tar.gz` 压缩包（习惯叫 tar 包），里面装着你的插件的一切：清单、程序文件、可选的签名。平台不挑扩展名背后的东西，只挑里面的内容是否合规。

**清单（manifest）是什么？**
`plugin-manifest.json`，一张"插件身份证 + 说明书"：插件叫什么、什么版本、需要哪些权限、入口在哪。平台用它来认识你的插件，所以格式要求很严格。

**Wasm 组件（`plugin.wasm`）是什么？**
你的插件的程序本体，一个编译好的 WebAssembly 文件。注意平台要的是 **Wasm 组件（Component Model）**，不是普通的 Wasm 模块——两者文件开头不同，普通的会被拒绝（后面教你一眼分辨）。

**摘要（digest）是什么？**
对一段内容算出的"指纹"（SHA-256），内容哪怕变一个字节，指纹就完全不同。平台用摘要判断"你这次上传的包和上次是不是同一个东西"。

## 1. 准备文件：一个最小的包长什么样

一个最小的后端插件包包含两个文件，放在同一个文件夹里：

```text
plugin-manifest.json   插件的"身份证 + 说明书"
plugin.wasm            插件程序本体（Wasm 组件）
```

`plugin.wasm` 来自第 2 章《快速开始》的构建步骤（那一章上线后会有从写代码到产出的完整流程）。本章先把它当作一个**已经存在**的文件。

### 1.1 清单：完整的最小示例

把下面整段保存为 `plugin-manifest.json`（用任何文本编辑器，不要用 Word，推荐 VS Code 或记事本）：

```json
{
  "manifest_schema_version": "paas.plugin-manifest.v1",
  "plugin_id": "plg_my_first_plugin",
  "plugin_type": "backend-wasm-plugin",
  "version": "0.1.0",
  "display_name": "我的第一个插件",
  "vendor_id": "my-company",
  "summary": "一句话介绍这个插件做什么",
  "runtime": {
    "kind": "wasm-component",
    "entry": "paas:plugin@0.1.0#plugin.run"
  },
  "wit_package": "paas:plugin@0.1.0",
  "wit_world": "plugin",
  "capabilities": {
    "required": ["platform.log"],
    "optional": []
  }
}
```

这个示例声明 `platform.log`，因为组件会在 `run` 入口调用宿主日志。使用 Rust 和本例的 `paas:plugin` WIT 绑定时，可以在处理输入前写入一条日志。

```rust
paas::plugin::host::log("info", "SDK lifecycle invoked");
```

请按组件实际使用的能力填写清单。当前市场会对 `required` 和 `optional` 都为空的后端组件返回 HTTP 400 `capability_declaration_required`。完全不调用宿主能力的组件目前会遇到这个限制。请保留其真实权限声明。

### 1.2 每个字段是什么意思、有什么规矩

| 字段 | 填什么 | 规矩（违反会被拒绝） |
|---|---|---|
| `manifest_schema_version` | 固定值 `paas.plugin-manifest.v1` | 必须一字不差 |
| `plugin_id` | 插件的唯一 ID | 必须以 `plg_` 开头，后面只能用**小写字母、数字、下划线**，最长 64 个字符。同一个企业里它必须唯一，装了以后改不得 |
| `plugin_type` | 当前固定填 `backend-wasm-plugin` | 后端 Wasm 插件目前是唯一可上传的类型 |
| `version` | 你的版本号 | 必须是三段数字，如 `0.1.0`；可以带预发布后缀如 `1.2.3-beta.1`；最长 64 字符；**不支持** `+build` 这类构建元数据 |
| `display_name` | 给人看的名字 | 1～256 个字符 |
| `vendor_id` | 你（作者/厂商）的标识 | 1～256 个字符。它只是"包里声明的作者署名"，**不会**把包的所有权转给别人；上传的企业才是发布者 |
| `summary` | 一句话介绍 | 可选 |
| `runtime.kind` | 固定值 `wasm-component` | 平台只运行 Wasm 组件 |
| `runtime.entry` | 插件入口 | 形如 `paas:plugin@0.1.0#plugin.run`，和 `wit_package`/`wit_world` 对应 |
| `wit_package` / `wit_world` | 插件接口包与世界名 | 与第 2 章构建时使用的保持一致 |
| `capabilities.required` | 必须拥有的权限列表 | 格式见示例；可用能力清单在第 4 章逐个说明（随能力上线补齐） |
| `capabilities.optional` | 可选权限列表 | 可以为空数组 `[]` |

两个容易踩的坑：

- JSON 里**不要出现多余的逗号**、不要把双引号写成中文引号；除菜单字段外**不允许 `null`**。
- 上表列出这个示例用到的字段。填写其他字段时，请对照插件清单的 schema。

### 1.3 检查 `plugin.wasm` 的文件头

读取前 8 个字节，核对组件格式。

macOS / Linux：

```sh
od -An -tx1 -N8 plugin.wasm
```

Windows PowerShell：

```powershell
$reader = [System.IO.BinaryReader]::new([System.IO.File]::OpenRead((Resolve-Path -LiteralPath .\plugin.wasm).Path))
try { [BitConverter]::ToString($reader.ReadBytes(8)).Replace('-', ' ') } finally { $reader.Dispose() }
```

WASI P2 组件的文件头如下，十六进制字母的大小写都可以。

```text
00 61 73 6d 0d 00 01 00
```

如果读到 `00 61 73 6d 01 00 00 00`，你构建的是普通 Wasm 模块。请按项目的组件目标重新构建，再检查一次文件头。上传普通模块会收到 `wasm_not_component`。

## 2. 打包并核对摘要

把 `plugin-manifest.json` 和 `plugin.wasm` 放在同一个文件夹，在**那个文件夹里**执行：

macOS / Linux：

```sh
tar -czf example.paasplugin plugin-manifest.json plugin.wasm
```

在 Linux 上运行 `sha256sum example.paasplugin` 核对摘要。在 macOS 上运行 `shasum -a 256 example.paasplugin`。

Windows PowerShell：

```powershell
tar -czf example.paasplugin plugin-manifest.json plugin.wasm
Get-FileHash example.paasplugin -Algorithm SHA256
```

> Windows 10/11 自带 `tar`，直接用即可；`sha256sum` 在 Git Bash 里可用。

得到的 `example.paasplugin` 就是成品。将哈希值转成小写并在前面加上 `sha256:`，即可和上传回执中的 `package_digest` 逐字对照。

**重要：同一个版本重试上传时，必须继续用第一次生成的这个文件。** 重新执行 `tar` 可能因为文件时间、压缩参数不同产出不同字节、指纹就变了，平台会当成"同一版本换了内容"拒绝（HTTP 409）。如果内容确实要改，请递增 `version` 再打包。

## 3. 包的硬性限制（上传前自己先查一遍）

| 项目 | 限制 | 超了会收到 |
|---|---:|---|
| 整个压缩包大小 | ≤ 32 MiB | `package_too_large` |
| 单个文件大小 | ≤ 16 MiB | `member_too_large` |
| 解压后所有文件加起来 | ≤ 48 MiB | `unpacked_too_large` |
| 文件个数 | ≤ 512 个 | `too_many_members` |
| `plugin-manifest.json` 大小 | ≤ 256 KiB | `member_too_large` |
| `signature.json` 大小 | ≤ 16 KiB | `member_too_large` |

查大小：macOS/Linux 用 `ls -l`，Windows 用 `Get-Item <文件> | Select-Object Length`（单位字节，32 MiB = 33554432）。

包内路径的规矩：只允许**普通的相对路径文件**。绝对路径（`/tmp/...`）、`..`、重复的同名成员、符号链接、硬链接、目录条目都会被拒绝。所以打包命令里**只写文件名、不要写文件夹**，就天然合规。

### 随后端组件附带页面文件

如果组件需要随包交付页面，可以把 `ui/index.html` 和 `ui/asset-manifest.json` 放入私有归档。插件市场按原字节保存并核对这些文件。页面加载和独立 `ui-iframe` 插件有各自的运行要求。

保存好 `ui/index.html` 后，将下面的脚本保存为 `make-ui-manifest.py`，从插件根目录运行 `python make-ui-manifest.py`。它读取当前插件的 ID 和版本，按 HTML 文件的实际字节计算摘要和大小。

```python
import hashlib
import json
from pathlib import Path

manifest = json.loads(Path("plugin-manifest.json").read_text(encoding="utf-8"))
html = Path("ui/index.html").read_bytes()
assets = {
    "schema_version": "plugin-artifact-manifest.v1",
    "plugin_id": manifest["plugin_id"], "version": manifest["version"],
    "entry": "index.html",
    "files": [{"path": "index.html", "size_bytes": len(html),
               "digest": "sha256:" + hashlib.sha256(html).hexdigest()}],
}
Path("ui/asset-manifest.json").write_text(json.dumps(assets), encoding="utf-8")
```

打包时逐个列出文件。如果资源清单和 HTML 内容不一致，上传会返回 HTTP 400 `ui_file_digest_mismatch`。

```sh
tar --format=ustar -czf example.paasplugin plugin-manifest.json plugin.wasm ui/asset-manifest.json ui/index.html
```

## 4. 三种指纹分别是什么、拿来干什么

| 字段 | 对什么计算 | 用来做什么 |
|---|---|---|
| `package_digest` | 整个 `.paasplugin` 文件的原始字节 | 暂存、回读、判断"同一版本是否传了不同内容" |
| `artifact_digest` | 只对 `plugin.wasm` 的字节 | 单独标识后端组件，运行时校验的就是它 |
| `content_digest` | 包内（除 `signature.json` 外）每个文件的指纹清单，再整体算一次指纹 | 把签名和包内容绑定在一起 |

上传回执的 `package_digest` 对应整个压缩包。在 `files` 里找到 `path` 为 `plugin.wasm` 的一项，其 `digest` 对应组件本身。按 `package_id` 预检时，这个组件摘要会出现在 `package.artifact_digest`。

`content_digest` 的计算规则（第 5 节的脚本会替你做，这里写给想核对的人）：

1. 对包里**除 `signature.json` 外**的每个文件算 SHA-256，得到小写十六进制；
2. 每个文件写成一行：`<指纹> <文件路径>`，注意中间**恰好一个空格**，行尾**必须有换行符**；
3. 所有行按**文件路径**排序后拼接成一段文本；
4. 对这段文本再算一次 SHA-256，前缀 `sha256:`，就是 `content_digest`。

## 5. 签名：证明这个包是你发的

> 可以先上传无签名包来验证打包和私有导入，回执中的 `signature.state` 为 `absent`。要正式发布、让平台确认作者身份时，再签名。

### 5.1 白话解释

Ed25519 是一种「一对钥匙」的数字签名方案：

- **私钥**：只有你有的一份密钥，用来签名，**绝不给任何人、也绝不上传到平台**；
- **公钥**：从私钥算出来的一串字符，可以公开。平台登记你的公钥后，用它验证「这个包确实是你私钥签过的、而且签完没被改过」。

签名覆盖的是 `content_digest`——也就是包里所有内容。改了包里任何一个字节，签名就失效。所以**签名要在包内容定稿后做**。

### 5.2 首选：在插件市场网页上签名（不用装任何东西）

**最省事的方式不需要你装 Python、不需要碰命令行**——平台网页在你上传插件时就能一条龙完成。全程在浏览器本地进行，私钥永不上传：

1. 进入插件市场，点「添加插件」，选好你打好的 `.paasplugin` 包。
2. 页面会出现「**上传前对插件包签名**」区块，说明原文是：

   > 签名全程在浏览器本地执行，私钥永不上传，重打包完成后立即从内存清除。

3. 在「密钥标识(Key ID)」框里填一个名字（或沿用系统预填的 `web-日期-序号`），点「**生成密钥、登记并签名**」。平台会在你的浏览器里**本地生成一对密钥**、把公钥登记到你的账号、并**当场给当前这个包签好名**。
4. 浏览器会**自动下载一份私钥备份**——**这份文件只下载得到这一次，务必妥善保存、别传进 git**。以后给新版本签名要用同一把私钥，密钥丢了就在「签名密钥」页重新生成一把。

> 你的私钥永远在你手上：平台只登记**公钥**，签名运算在你自己的浏览器里完成。这不是平台在替你保管密钥，所以「这个包是你签的」才成立。

已经登记过密钥的话，再次上传新包时用同一把密钥签名即可；密钥的统一管理在「插件市场 → 我的插件 → 签名密钥」。

### 5.3 备选：在本地或 CI 用脚本签名（要装 Python）

只有当你**不走网页上传**——比如在命令行/CI 流水线里批量签名、或用 API 直接上传——才需要在本地用脚本签名。这时才装 Python 3.9+ 和一个库：

```sh
pip install cryptography
```

### 5.3 一个脚本搞定全部

把下面整段保存为 `paasplugin-sign.py`，和你的包放同一个文件夹：

```python
#!/usr/bin/env python3
"""为 .paasplugin 包生成作者密钥对和 signature.json。

用法:
    python3 paasplugin-sign.py keygen
    python3 paasplugin-sign.py sign example.paasplugin author-key-1
"""
import base64
import hashlib
import json
import sys
import tarfile

from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

KEY_FILE = "author-private-key.pem"
PUB_FILE = "author-public-key.b64"


def keygen():
    key = Ed25519PrivateKey.generate()
    pem = key.private_bytes(
        serialization.Encoding.PEM,
        serialization.PrivateFormat.PKCS8,
        serialization.NoEncryption(),
    )
    with open(KEY_FILE, "xb") as f:
        f.write(pem)
    raw = key.public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    public_b64 = base64.b64encode(raw).decode("ascii")
    with open(PUB_FILE, "w", encoding="ascii") as f:
        f.write(public_b64 + "\n")
    print(f"私钥已写入 {KEY_FILE}（保密！绝不外发、绝不提交到 git 仓库）")
    print(f"公钥已写入 {PUB_FILE}")
    print("登记公钥时使用下面这行 Base64 文本：")
    print(public_b64)


def members_of(path):
    members = {}
    with tarfile.open(path, "r:gz") as tar:
        for member in tar.getmembers():
            if not member.isfile():
                sys.exit(f"包里有不支持的成员: {member.name}（只允许普通文件）")
            members[member.name] = tar.extractfile(member).read()
    return members


def content_digest(members):
    entries = [
        (name, hashlib.sha256(data).hexdigest())
        for name, data in members.items()
        if name != "signature.json"
    ]
    entries.sort(key=lambda entry: entry[0])
    text = "".join(f"{digest} {name}\n" for name, digest in entries).encode()
    return "sha256:" + hashlib.sha256(text).hexdigest()


def sign(package, key_id):
    digest = content_digest(members_of(package))
    with open(KEY_FILE, "rb") as f:
        key = serialization.load_pem_private_key(f.read(), password=None)
    if not isinstance(key, Ed25519PrivateKey):
        sys.exit(f"{KEY_FILE} 不是 Ed25519 私钥")
    envelope = {
        "alg": "ed25519",
        "key_id": key_id,
        "content_digest": digest,
        "signature": base64.b64encode(key.sign(digest.encode())).decode(),
    }
    with open("signature.json", "w", encoding="utf-8") as f:
        f.write(json.dumps(envelope, indent=2) + "\n")
    print(f"已生成 signature.json（content_digest = {digest}）")


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "keygen":
        keygen()
    elif len(sys.argv) >= 4 and sys.argv[1] == "sign":
        sign(sys.argv[2], sys.argv[3])
    else:
        print(__doc__)
```

### 5.4 用脚本签名的三步（密钥优先用网页生成的）

**第一步：拿到私钥**

正常情况走第 5.2 节——在插件市场网页生成密钥时，浏览器会自动下载私钥备份。把它保存为 `author-private-key.pem` 放到你的打包目录。**密钥的统一来源是平台网页**，这样公钥也已自动登记好，省去手动登记。

> 只有完全离线、连平台网页都打不开时，才用脚本自带的方式现成一对：`python3 paasplugin-sign.py keygen`。但这样生成的密钥**公钥没在平台登记**，你还要手动向 `POST /api-gateway/plugin-registry/v1/market/signing-keys` 登记公钥（`public_key_b64` 用 `author-public-key.b64` 文件里的一行文本，`algorithm` 填 `ed25519`），并把回执的 `key.author_id` 填进清单 `vendor_id`。能上网就别走这条，直接用网页生成省事得多。

**第二步：对未签名的包签名**

```sh
python3 paasplugin-sign.py sign example.paasplugin author-key-1
```

`author-key-1` 是你这把密钥的 `key_id`——**用网页生成密钥时填的那个标识**（比如 `web-20261211-1f8d` 或你自己起的名），要和平台「签名密钥」列表里那把一致。当前文件夹里会出现 `signature.json`，内容形如：

```json
{
  "alg": "ed25519",
  "key_id": "author-key-1",
  "content_digest": "sha256:9f86d0818...共64位十六进制",
  "signature": "标准 base64 的 64 字节签名"
}
```

**第三步：把签名放进包里，重新打包**

```sh
tar -czf example-signed.paasplugin plugin-manifest.json plugin.wasm signature.json
```

如果签名时的包还包含第 3 节的两个页面文件，请用下面的命令保留它们。

```sh
tar --format=ustar -czf example-signed.paasplugin plugin-manifest.json plugin.wasm ui/asset-manifest.json ui/index.html signature.json
```

注意：加进 `signature.json` 再打包，`package_digest` 会变（整包字节变了），但 `content_digest` 不变（规则明确排除 `signature.json`），所以第二步算出的签名依然有效——这正是设计意图。

### 5.5 签名之后会看到什么

在上传回执或「预检插件包」中查看 `signature.state`。签名通过有效的登记公钥校验后显示 `verified`。如果显示 `present_unverified`，请查看 `signature.reason`。例如，`signing_key_unknown` 表示在当前企业和站点内，平台没有查到与清单 `vendor_id` 和签名 `key_id` 对应的公钥。先向作者核对这两个标识和公钥登记记录。

## 6. 上传前自查清单

逐条打勾再上传，能避掉绝大多数 400 错误：

- [ ] `plugin-manifest.json` 能被 JSON 解析（无多余逗号、无中文引号、无 `null`）
- [ ] `plugin_id` 以 `plg_` 开头且只有小写字母/数字/下划线
- [ ] `version` 是三段数字（要发新内容时已递增）
- [ ] `plugin.wasm` 的前 8 个字节与第 1.3 节的组件文件头一致
- [ ] 包含清单和 Wasm 组件。可选页面文件逐一列在 `ui/asset-manifest.json` 中，签名时已覆盖这些文件，归档只含普通文件
- [ ] 各项大小都在第 3 节的限制内
- [ ] 保留了第一次打包生成的那个 `.paasplugin` 文件（重试上传要用它）

下一步：按[发布与安装](06-publish-and-install.md)把包传上去。
