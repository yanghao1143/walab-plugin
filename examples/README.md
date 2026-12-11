# 示例插件

本目录放**可以编译运行的完整示例插件**。每个示例都是独立的插件工程，自带清单、wit、源码和说明，覆盖不同能力面，可直接照抄改成你自己的插件。

## 示例清单

| 示例 | 覆盖能力 | 世界 | 说明 |
|---|---|---|---|
| [`kv-notes/`](./kv-notes/) | 键值存储读写 + 配置项声明 + 权限声明 | `plugin-keyvalue` | 一个「便签」插件，演示用 `wasi:keyvalue` 做数据持久化，含 `config_schema` 配置声明 |

> 如果你只要一个最小骨架（不含数据读写），用仓根的 [`template/`](../template/)——它是 `plugin` 基础世界的 echo/add/host 三操作模板，配套图形化发版指南。

## 怎么用这些示例

1. 进入示例的 `plugin/` 目录，按它的 README 编译：`cargo build --release --target wasm32-wasip2`。
2. 用本地宿主做三项检查（`check` / `describe` / `run`），数据读写类示例要加 `--grant-keyvalue`。
3. 照[第 5 章](../docs/05-packaging-and-signing.md)打包签名，[第 6 章](../docs/06-publish-and-install.md)上传安装。

每个示例的 README 都写清了前置、编译命令、本地验证输入和预期输出。
