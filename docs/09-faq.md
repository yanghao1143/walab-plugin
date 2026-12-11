# 09 · 常见错误码与排查 FAQ

按「你在哪一步、看到什么」查。每条给原因和怎么办。错误码是平台返回的结构化 `code` 字段；本地宿主排错看[第 7 章](07-debugging.md)的退出码表。

## 1. 上传阶段（`POST /market/packages`）

| 错误码 / 现象 | 原因 | 怎么办 |
|---|---|---|
| `401` / `gateway_context_rejected` | 没登录、会话失效，或走了匿名 | 先在浏览器登录你所在企业的插件市场（https://www.walab.ai/），登录态会随请求一起带上去上传 |
| `403 tenant_admin_required` | 你不是这个企业的管理员 | 换企业管理员账号，或请你的管理员操作 |
| `manifest_invalid` | 清单 JSON 解析失败或字段不符 schema | 对照[第 3 章](03-manifest.md)：多余逗号、中文引号、自造字段、`null`、必填缺失 |
| `wasm_not_component` | `plugin.wasm` 不是组件模型（是普通模块） | 用 `wasm32-wasip2` target 重新编译；分辨法见[第 5 章](05-packaging-and-signing.md) |
| `package_digest_mismatch` | 包里声明的指纹和平台算出来的不一致 | 包被改过或打包有误；用原始脚本重新打包，别手改包内文件 |
| 400，提到 `visibility` | 上传可见范围值不合法 | 市场上架开放前固定填 `private`（或不填） |
| 400，提到 multipart / `plug` | 表单字段不对：`plug` 缺、出现多次或带额外文件字段 | 表单只放 `plug`（一次）+ 可选 `visibility`，别加别的文件字段 |

**上传成功的返回要看懂**：`201` 是首次暂存成功；`200` 是「同一个包幂等重试」，不是错误。逐字段含义见[第 6 章](06-publish-and-install.md)。

## 2. 签名与来源

| 现象 | 原因 | 怎么办 |
|---|---|---|
| `signature.state = present_unverified` | 签名格式正确但作者公钥未登记 | **不是错误**。开放作者公钥登记后才会变 `verified` |
| `signature_invalid` / 验签失败 | 签名对不上：包被改、用错私钥、或 content_digest 不匹配 | 重新走[第 5 章](05-packaging-and-signing.md)签名流程，确认用同一把私钥、签名是对内容指纹算的 |
| `signing_key_unknown` | 平台不认识你声明的 `key_id` / 公钥 | 在插件市场「我的插件 → 签名密钥」生成并登记密钥（网页生成时公钥会自动登记）；确认签名用的 `key_id` 和列表里那把一致 |
| 地址安装被拒，提示 commit / 锁死 | 安装地址没锁到完整 40 位 commit | 把地址改成 `…#<完整40位commit>`，别用分支名或标签 |
| 提示来源不可信 / 不在白名单 | git 主机不在平台可信来源名单 | 用 GitHub / Gitee 公开仓，或确认你的自建 git 主机已被平台配置为可信 |

## 3. 安装阶段（`/market/install-requests`）

| 错误码 / 现象 | 原因 | 怎么办 |
|---|---|---|
| `inspect` 返回 422 `inspect_source_unreachable:…` | 安装前预检拉不到包（地址错、网络不通、HTTP 状态异常） | 核对地址和 commit；`failure_code` 里有传输类别（DNS/TCP/TLS/HTTP 状态）定位是哪一环 |
| `artifact_download_failed` | 安装时下载制品失败 | 看是否带传输类别细分；网络层问题重试或换网络 |
| `idempotency_key_invalid` | 幂等头用法不对：值为空/不安全、单头多值、两种拼写冲突 | **正确写法是 `Idempotency-Key` 头**（规范拼写）；不带头是合法的（走随机 id），别画蛇添足 |
| `capability_not_declared` | 插件用了清单里没声明的能力 | 回清单 `capabilities` 补上对应 capability id（带 `.vN` 后缀），重新打包 |
| 权限/越权被拒 | 清单声明了高危能力，或触发越权校验 | 对照[第 3 章](03-manifest.md)禁表；最小化权限申请 |
| `install_request_not_cancellable` | 取消一个已进入 fetching 及以后阶段的安装 | 取消只对 `pending`/`queued` 有效；已进入下载/构建就取消不了了 |
| `private_upload_tenant_review_required` | 私传包没走完审核：租户主审还没通过移交 | 先让本企业管理员做租户主审并移交，等平台终审批准后再装 |

## 4. 安装后 / 运行调用

| 现象 | 原因 | 怎么办 |
|---|---|---|
| 调插件返回 404 | 跨企业访问，或本企业里这个插件/版本不存在 | 确认你在正确的企业；跨企业本来就 404（设计如此，见[第 8 章](08-security-and-review.md)） |
| 插件装了但调用被拒（非 running） | 安装 ≠ 运行；还要启用、启动到 `running` | 走完 启用 → 启动 流程；只有 `running` 状态才会执行 |
| 键值存储组件装载失败 / instantiate 失败 | 用了 `plugin-keyvalue` 世界但 `grants.keyvalue` 未授权 | 平台键值授权持久化尚未生效（见[第 4 章](04-platform-capabilities.md)）；本地用 `--grant-keyvalue` 开发验证 |
| `lake_summary` 报 `unavailable` / 拒绝 | 未授权 `analytics.lake.read.v1`，或平台侧依赖未就绪 | 本地用 `--lake-fixture` 模拟；平台上先确认已授权该 capability |

## 5. 配置读写（`/installs/{id}/config`）

| 错误码 | 原因 | 怎么办 |
|---|---|---|
| `plugin_install_config_revision_conflict` | 配置版本冲突（并发改同一份配置） | 读取最新版本后基于它重试写入 |
| `plugin_install_config_instance_conflict` | 配置实例冲突 | 同上，按返回提示重试 |
| `plugin_install_config_data_gateway_endpoint_invalid` | 平台内部端点拼接问题（非你的操作问题） | 这是平台侧缺陷，反馈给平台，附 request_id |

## 6. 升级 / 回滚 / 卸载

- **升级只能往更新的版本升**，失败会自动回到原状——不用手动清理半成品。
- **卸载**会一并清理菜单、接口、配置和制品引用；**卸载后再调用该插件会被拒**（符合预期，不是 bug）。
- 升级/回滚的目标版本必须是真实存在、已发布的版本。

## 7. 还不行？这样提问题最有效

排队前先把这些信息凑齐，能省掉一大半来回：

1. **request_id（RID）**：平台每次响应都带，是定位你这一次调用的钥匙。
2. 你调的**接口**（方法 + 路径）和**关键入参**（隐去凭据）。
3. 返回的 **HTTP 状态码**和**完整错误体**。
4. 包的信息：`plugin_id`、`version`、`package_digest`。
5. 插件日志里 `host.log` 写的相关内容。

本地能复现的，先用本地宿主的三项检查（`check`/`describe`/`run`）把「插件本身对不对」和「平台流程通不通」分开——前者本地就能修，后者才需要平台介入。
