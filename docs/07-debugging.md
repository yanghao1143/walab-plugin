# 插件包联调

在本地保留即将交给管理员的 `.paasplugin` 原文件。用 `tar -tzf example.paasplugin` 查看归档中的 `plugin-manifest.json`、`plugin.wasm` 和可选的 `signature.json`。按[打包与签名](05-packaging-and-signing.md)核对组件文件头和整包 SHA-256。

进入目标企业和站点，从插件市场导入该文件。在「添加插件 → 打开已有插件包」中填回执的 `package_id`，点「预检插件包」，将 `package_digest` 与本地整包摘要对照。签名结果和安装请求各有独立回执，见[发布与安装](06-publish-and-install.md)。

以上操作可以核对上传的文件和平台读回的内容。验证插件调用网关或读写数据，还需要在具备相应权限的测试企业中安装并运行插件。
