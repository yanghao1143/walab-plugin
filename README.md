# WALAB 插件开发者中心

> **两条上手路径，按需选一**：
> - 🚀 **不装任何环境**（GitHub Actions 云端替你编译，纯网页操作）→ [`template/` 图形化发版指南](template/README.md)
> - 🛠️ **本地开发**（装 Rust，改代码 + 本地快速验证）→ 从下面文档的 [第 2 章](docs/02-quickstart.md)开始

在自己的电脑或 GitHub、Gitee 流水线里构建插件，打好 `.paasplugin` 包。企业管理员在插件市场右上角点「添加插件」，可以拖入这个文件，也可以填写仓库地址、完整的 40 位提交 SHA 和包路径，从该提交导入同一份制品。

导入后，包归当前企业和站点私有。保存回执中的 `package_id`，用它预检签名和申请的权限、登记外网访问。安装进度可凭后续创建的安装请求编号查询。

> 状态：核心章节（01–09）已按平台当前已上线能力写全；键值存储等平台能力的授权生效状态在各章如实标注。联调所需的沙箱企业环境，待平台开放范围确定后补齐。

## 目录
| 章节 | 内容 |
|---|---|
| [docs/01-overview.md](docs/01-overview.md) | 插件是什么、能做什么、运行在哪里（后端 Wasm 组件）、生命周期 |
| [docs/02-quickstart.md](docs/02-quickstart.md) | 从零写出第一个插件：建仓、写代码、在本地跑起来、打包（约 30 分钟） |
| [docs/03-manifest.md](docs/03-manifest.md) | 插件清单 `plugin-manifest.json`（`paas.plugin-manifest.v1`）全部字段 |
| [docs/04-platform-capabilities.md](docs/04-platform-capabilities.md) | 怎么用平台能力：日志、身份、时钟、数据湖汇总、键值存储、身份与租户上下文。插件**不直连**任何中间件，一律经平台网关和数据网关，并按清单里声明的权限放行 |
| [docs/05-packaging-and-signing.md](docs/05-packaging-and-signing.md) | 把清单和 Wasm 组件打成私有包、签名并核对摘要 |
| [docs/06-publish-and-install.md](docs/06-publish-and-install.md) | 导入已构建的私有包，保存回执，预检并准备安装 |
| [docs/07-debugging.md](docs/07-debugging.md) | 本地核对制品，在目标企业读回包与诊断信息 |
| [docs/08-security-and-review.md](docs/08-security-and-review.md) | 安全模型：租户隔离、权限确认、签名与可信来源、上架审核 |
| [docs/09-faq.md](docs/09-faq.md) | 常见错误码和排查 |

## 目录结构
- `docs/`：开发文档
- `sdk/`：Rust 插件 SDK 的公开目录，当前只有说明
- `examples/`：可以编译运行的示例插件（含覆盖键值数据读写/配置/权限的 `kv-notes`）
