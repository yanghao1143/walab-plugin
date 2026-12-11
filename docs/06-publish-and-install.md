# 发布与安装

先在自己的电脑或仓库流水线构建并打包 `.paasplugin`。企业管理员可以在插件市场导入 GitHub、Gitee 仓库中已构建的包，也可以直接拖入本地文件。两种方式都将包暂存为当前企业和站点的私有包。

## 1. 你需要准备什么

| 要件 | 说明 |
|---|---|
| 一个 `.paasplugin` 文件 | 按[打包与签名](05-packaging-and-signing.md)第 2 节生成 |
| 平台账号 | 能登录目标企业的插件市场 |
| 企业管理员的身份 | 上传要求企业管理员权限，见下 |
| 目标企业和站点 | 登录后进入你要保存插件的**那个企业**（顶部可以切换组织/企业） |

**怎么确认自己是企业管理员？** 请在目标企业核对账号角色。上传返回 `403 tenant_admin_required` 时，需要该企业的管理员操作。

## 2. 在插件市场添加插件

打开目标企业的插件市场，点击右上角的「添加插件」，按包所在的位置操作。

| 包在哪里 | 操作 |
|---|---|
| 本地文件 | 将构建好的 `.paasplugin` 拖入上传区域，或直接选择文件。 |
| GitHub 或 Gitee 仓库 | 填写仓库地址、包含已构建包的完整 40 位提交 SHA，以及包在这次提交中的相对路径。包在仓库根目录并命名为 `package.paasplugin` 时，路径可以留空。 |

提交 SHA 用来锁定仓库版本。仓库导入表单中的 SHA-256 摘要是整个 `.paasplugin` 文件的校验值，可以留空。如果作者公布了摘要，可以填写 `sha256:` 加 64 位小写十六进制字符，让平台在保存前核对下载内容。

> **顺手签名**：两条路径共用同一套网页在线签名，全程在浏览器本地进行，私钥永不上传，不用装任何工具。
> - **本地文件**：拖入后页面出现「上传前对插件包签名」区块，生成密钥、登记公钥并签名。
> - **制品地址导入**：粘贴 `.paasplugin` 直链后点「**在浏览器中在线签名**」——平台把制品拉进浏览器内存，用你已登记的密钥签名后再上传，和拖拽上传是同一套密钥、同一套运算。
>
> 细节见[第 5 章](05-packaging-and-signing.md)第 5.2 节。

导入成功后，请保存回执中的 `package_id`。在回执上点「登记外网访问」，可以查看或填写这个包的外部域名声明。

关闭窗口后，可在原企业、原站点再次点「添加插件 → 打开已有插件包」，填入 `package_id`。点「预检插件包」可核对摘要、签名和权限，点「查看声明」可继续登记外网访问。如果遗失了 ID，可以用原来的仓库提交和包路径再次导入，或拖入同一份文件后点「上传插件包」，重新取得原包回执。

## 3. 使用 API

接口（正式入口，经平台网关）：

```http
POST /api-gateway/plugin-registry/v1/market/packages
Content-Type: multipart/form-data; boundary=<客户端自动生成>
```

表单只有两个字段：

| 字段 | 是否必需 | 填什么 |
|---|---|---|
| `plug` | 必需 | 你的 `.paasplugin` 文件，**只能出现一次** |
| `visibility` | 可选 | 私有导入使用 `private`，省略时默认也是 `private` |

### 3.1 用 curl 的完整写法

将 `WALAB_ORIGIN` 设为你登录插件市场时所用的网址，只含 `https://` 和主机名。将 `WALAB_ACCESS_TOKEN` 设为当前企业授权的访问令牌。

macOS / Linux：

```sh
curl -X POST "$WALAB_ORIGIN/api-gateway/plugin-registry/v1/market/packages" \
  -H "Authorization: Bearer $WALAB_ACCESS_TOKEN" \
  -F "plug=@example.paasplugin" \
  -F "visibility=private"
```

Windows PowerShell（注意 PowerShell 5.1 的 `curl` 是 `Invoke-WebRequest` 的别名，先换用 `curl.exe`）：

```powershell
curl.exe -X POST "$env:WALAB_ORIGIN/api-gateway/plugin-registry/v1/market/packages" `
  -H "Authorization: Bearer $env:WALAB_ACCESS_TOKEN" `
  -F "plug=@example.paasplugin" `
  -F "visibility=private"
```

在网页操作时，插件市场会使用当前登录会话。

### 3.2 从仓库导入与预检

将下面的请求发到登录企业使用的同一网关。示例中的仓库、提交和包路径请替换为自己的值。

```http
POST /api-gateway/plugin-registry/v1/market/packages/from-url
Content-Type: application/json

{"source":"https://gitee.com/example/weather#0123456789abcdef0123456789abcdef01234567&path:dist/weather.paasplugin"}
```

GitHub 地址也可以写成 `github:example/weather#<完整提交SHA>&path:dist/weather.paasplugin`。要核对作者公布的整包摘要，在同一 JSON 里加入 `expected_digest`。首次导入返回 201，相同内容重试返回 200。两次都返回同一个 `package_id`。

```http
POST /api-gateway/plugin-registry/v1/market/inspect
Content-Type: application/json

{"package_id":"plg_weather@0.1.0"}
```

把示例 ID 换成导入回执中的值。预检成功时，`fetched` 为 `true`，`probe.status` 为 `stored`，`package.package_digest` 与导入回执中的 `package_digest` 一致。

## 4. 看懂返回：逐字段解释

第一次上传成功返回 HTTP **201**，响应是一个 JSON，每个字段的意思：

| 字段 | 是什么 | 你拿它做什么 |
|---|---|---|
| `package_id` | 形如 `plg_my_first_plugin@0.1.0`，插件 ID + 版本 | 记下来，后续安装/管理都用它指代这个包 |
| `state` | 固定 `uploaded`：已暂存 | 提醒自己——只是暂存成功，可进入审核与安装流程 |
| `visibility` | `private`：只有你这个企业能看见 | 使用同一企业和站点的会话按 `package_id` 读回 |
| `package_digest` | 整个压缩包的 SHA-256 指纹 | 和你本地算的对照，一致说明传输无损 |
| `content_digest` | 包内容的指纹（签名绑定用的那个） | 签名时平台据此核对包内容 |
| `manifest_preview` | 平台读到的清单摘要：插件 ID、类型、版本、显示名、运行类型 | 逐项和你写的清单对一遍，防手滑 |
| `requested_permissions` | 清单里声明的权限（`required` + `optional`） | 安装前逐项核对插件申请的权限 |
| `files` | 包内每个文件的路径、大小、指纹（`signature.json` 不列出） | 逐个核对，确认包里没有多余东西 |
| `signature` | 签名状态，见下一节 | 决定要不要回头补第 5 章的签名流程 |

**同一个文件再传一次**：返回 HTTP **200**，平台识别出同一插件、版本和文件内容，返回原包回执。

**同一版本换了内容**：返回 HTTP **409**（`package_version_conflict`）。哪怕你只是重新格式化了清单或重新 `tar` 了一次，只要整包字节变了就算"换了内容"。处理办法二选一：用**第一次生成的那个文件**重试；或递增 `version` 上传新版本。

## 5. `signature.state` 三个值分别代表什么

| 值 | 含义 | 你要做什么 |
|---|---|---|
| `absent` | 包里没有 `signature.json` | 当前版本允许；想成为可信作者就回第 5 章补签名 |
| `present_unverified` | 包带有签名，平台未能确认它与作者公钥匹配 | 核对 `signature.reason` 和作者登记的公钥 |
| `verified` | 签名与平台登记的作者公钥对上了 | 确认签名作者和预期一致 |

`signature.state` 描述作者签名的验证结果。`vendor_id` 是包内的作者标识，暂存记录归上传的企业与站点。插件安装进度要看后续安装单的状态。

## 6. 出错怎么办：逐条自查表

所有错误响应都长这样：HTTP 状态码 + JSON 里的 `code`（机器码）和 `details`（人话）+ `request_id`（这次请求的编号）。先对表自查：

| HTTP | `code` | 含义与自查 |
|---|---|---|
| 400 | `install_spec.commit_not_full` | 打开包含插件包的那次仓库提交，复制完整的 40 位 SHA。 |
| 400 | `artifact_digest_mismatch` | 对该提交中的整个 `.paasplugin` 重新计算 SHA-256，并和作者提供的值核对。 |
| 400 | `plug_missing` / `multipart_invalid` | 表单里没有文件或格式不对：字段名必须是 `plug`，只出现一次，用 `-F "plug=@文件"` 的写法 |
| 400 | `visibility_unsupported` | 这个导入入口只接收 `private`，可以省略 `visibility` |
| 400 | `package_not_gzip_tar` | 这不是 gzip 的 tar 包：确认扩展名背后真的是 `.tar.gz`（打包命令见第 5 章第 2 节） |
| 400 | `member_path_unsafe` / `duplicate_member` / `member_not_regular_file` | 检查归档中是否有绝对路径、`..`、重复成员、链接或目录条目。重新打包时只列普通文件。 |
| 400 | `package_kind_unsupported` | 包里有 `ui/` 文件，或清单 `plugin_type`/`runtime.kind` 不是后端 Wasm 组件 |
| 400 | `manifest_invalid` | 清单不合规矩：对照第 5 章 1.2 的字段表逐项检查（最常见：多余逗号、中文引号、自造字段、`plugin_id` 大写） |
| 400 | `wasm_missing` / `wasm_not_component` | 核对包内的 `plugin.wasm`，按第 5 章 1.3 检查完整的 8 字节组件文件头 |
| 400 | `signature_invalid` / `signature_content_mismatch` | 核对信封格式、内容摘要和登记的作者公钥。如果签名与已登记的公钥不匹配，请用对应私钥对定稿内容重新签名 |
| 400 | `accept_permissions_required` | 请先核对预检列出的权限。愿意授予时在安装页明确确认，再发起安装。 |
| 403 | `tenant_admin_required` | 当前身份不是该企业的管理员：换管理员账号或找企业管理员 |
| 409 | `package_version_conflict` | 同一版本已存在不同内容：用原文件重试，或递增版本号 |
| 413 | `package_too_large` / `member_too_large` / `unpacked_too_large` | 超出第 5 章第 3 节的大小限制：裁剪资源或拆分功能 |
| 415 | `unsupported_media_type` | 请求体不是 multipart：不要手写 JSON 上传，用 `-F` |
| 503 | `network_review_store_unavailable` | 暂时无法读取外网声明或审核记录。保留 `package_id` 和本次 `request_id`，稍后在同一企业和站点重试登记或发起安装。 |
| 424 | `package_store_unavailable` | 平台暂存依赖暂不可用：稍等几分钟重试；仍失败就带着 `request_id` 找平台 |

**自查两轮还没头绪时再求助**，求助时提供四样东西：请求的接口路径、HTTP 状态码、`code`、`request_id`。**永远不要**把会话 Cookie、密码或令牌发给任何人（包括平台工作人员——他们不需要这些就能凭 `request_id` 查到请求）。

## 7. 导入之后

导入回执显示 `uploaded` 时，包已保存。可以按第 3.2 节用 `package_id` 核对同一份私有包。在私有包上完成外网访问声明和审核后，再发起安装。有了安装请求编号，才能查询安装进度和结果。
