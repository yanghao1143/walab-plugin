# paas-plugin-template

> WALAB 后端 wasm 插件的**官方模板**(本目录 `template/` 即模板全部内容)。它不是让你 fork 的仓 —— 是让你**复制**到你自己的 GitHub / Gitee 仓**根目录**的一整套文件。复制完推到你的仓,CI 就会**自动打出 `.paasplugin` 包**,你拿着直链去插件市场按地址安装即可。
>
> 平台**不构建**你的插件 —— 它只负责拉取、校验、安装。构建由你自己的 Git 平台 CI 完成,这条边界刻意画得很死:源码归你、密钥归你、构建归你的 CI、安装归平台。

---

## 这个模板给你什么

- 一个可编译的 Rust 插件示例(echo / add / host 三个操作),实现 `paas:plugin@0.1.0` 世界;
- 一份合规的 `plugin-manifest.json`(`paas.plugin-manifest.v1`);
- **GitHub Actions** 工作流:推 `v*` tag → 构建 → 作为 release asset 发布 → 拿到**永久直链**;
- **Gitee Go** 流水线:同样触发 → 构建 → 归档为流水线产物(需要自己再放一份到可公开访问的直链);
- 一个 Python 脚本 `scripts/paasplugin.py`(打包/签名/验指纹/keygen),只依赖标准库 + `cryptography`;
- 完整的版本号/签名/直链使用说明(本文档)。

---

## 十分钟跑通(GitHub 路径)

### 1. 在你自己账号下建一个空仓

GitHub 页面右上 **+ → New repository**,选 Public,**不勾**任何初始化(不要 README/license/.gitignore),Create。

克隆到本地:

```bash
git clone https://github.com/<你的账号>/<你的插件仓>.git
cd <你的插件仓>
```

### 2. 把 template/ 全部内容复制到仓根

```bash
# 在模板所在仓的目录里(这里假设你已经克隆了 walab-plugin)
cp -r template/. /path/to/你的插件仓/
# 注意上面那个 /. 很关键 —— 连 .github / .workflow / .gitignore 这些隐藏文件一起拷
```

或者手动复制:把 `template/` 里面的**所有东西**(含 `.github`、`.workflow`、`.gitignore`)拖进你仓的根目录。

**结构对不对的判据**:你仓根应该直接看到 `plugin/`、`scripts/`、`.github/`、`.workflow/`、`.gitignore`、`LICENSE`、`README.md`,**而不是**多了一层 `template/`。

### 3. 改三处(必改)

打开 `plugin/plugin-manifest.json`:

| 字段 | 改成什么 |
|---|---|
| `plugin_id` | 你的插件唯一 ID,`plg_` 开头,小写字母/数字/下划线,全企业唯一 |
| `display_name` | 给人看的名字 |
| `vendor_id` | 你或你公司的标识 |

打开 `plugin/Cargo.toml` 把 `name` 改成和你插件一致的英文名(只用字母数字连字符;编译产物文件名会跟着变,把 `scripts/build-plugin.sh` 里 `WASM_SRC` 一行同步改掉)。

### 4. 写你的逻辑

打开 `plugin/src/lib.rs`,在 `match req.op.as_str()` 里加自己的 op。输入输出都是 `Vec<u8>`,序列化格式由你和调用方自己约定。

### 5. 推一个 tag 触发构建

```bash
git add -A && git commit -m "feat: my first plugin"
git tag v0.1.0
git push origin main
git push origin v0.1.0
```

等 1~3 分钟,GitHub Actions 跑完,仓库首页 **Releases** 那一栏会出现 `v0.1.0`,附件里就有 `<id>-0.1.0.paasplugin`。

### 6. 复制直链 → 按地址安装

release asset 的永久直链形如:

```
https://github.com/<你的账号>/<你的插件仓>/releases/download/v0.1.0/<id>-0.1.0.paasplugin
```

进 WALAB 插件市场 → **按地址安装** → 粘贴这条 URL,再填**推送这个 tag 的 commit hash**(40 位 hex,`git rev-parse v0.1.0^{}`),提交。

> 平台要求**地址必须锁到 commit**,防止"同一个 URL 之后换了内容"的供应链攻击。这就是为什么不能用 `master` 分支的 raw 链接。

---

## 签名(强烈建议,尤其对外分发)

无签名包平台默认**拒绝**安装(错误 `signature_absent`)。两种签名方式:

### 方式 A:让 CI 替你签(推荐,密钥不进本地)

1. 本地生成一对密钥(一次性):

   ```bash
   pip install cryptography
   python3 scripts/paasplugin.py keygen
   ```

   终端会打印一串 base64 —— 这是**公钥**,抄下来。同目录出现的 `author-private-key.b64` 是私钥,**别提交**(.gitignore 已经帮你挡了)。

2. 把 `author-private-key.b64` 的**内容**粘贴到仓库 `Settings → Secrets and variables → Actions → New repository secret`,名字 **`PLUGIN_SIGNING_KEY_B64`**。

3. 把**公钥**那串 base64 拿到 WALAB 平台,在企业「作者中心」登记(界面/接口随平台版本上线)。

之后推 tag,CI 会检测到密钥并自动产出带 `signature.json` 的包。

### 方式 B:本地签完再推上去(不依赖 CI secret)

```bash
python3 scripts/paasplugin.py keygen              # 一次性
bash scripts/build-plugin.sh --sign author-key-1 --version 0.1.0
# 产物在 dist/ 里,你自己传到任何能公开访问的直链(对象存储 / release asset / 另一个仓的 raw)
```

`author-key-1` 是你给这把钥匙起的名(`key_id`),平台和公钥登记时按它匹配。

---

## Gitee 路径

模板里附了 `.workflow/build.yml`(Gitee Go 配置)。推到 Gitee 后,在仓库 **流水线 → 新建流水线** 里选这个文件。tag 推送触发,产物在流水线详情页下载。

**注意**:Gitee Go 没有 release asset,产物直链**不能**直接拿去按地址安装。需要你:

1. 从流水线下载 zip,解压出 `.paasplugin`;
2. 传到一个**永久可访问**的直链(自己的对象存储、又或 push 到另一个仓库用 raw 链接);
3. 用那个直链 + 推送 tag 的 commit 去按地址安装。

如果这两步麻烦,直接用 GitHub Actions 那条路径。

---

## 包格式(你要核对或手打包时参考)

`.paasplugin` 就是 `.tar.gz`,里面至少两个文件:

```
plugin-manifest.json    插件身份证 + 说明书(必填,封闭清单校验)
plugin.wasm             Wasm 组件(必填,第 7 字节必须是 01 = component layer)
signature.json          签名(可选,但生产环境强烈建议带)
```

三条指纹的关系(发版后可以用 `python3 scripts/paasplugin.py verify <pkg>` 核对):

- `package_digest`:整包 sha256 —— 平台按它判"同版本不同字节";
- `artifact_digest`:`plugin.wasm` 的 sha256 —— 运行时校验用;
- `content_digest`:包内除 `signature.json` 外每个文件的 sha256 排序拼起来再 sha256 —— 签名覆盖的就是它,所以**重打包不改变 content_digest**,签名依然有效。

完整规则见本仓 [docs/05-packaging-and-signing.md](../docs/05-packaging-and-signing.md)。

---

## 仓库结构(template/ 目录内)

```
template/
├── plugin/                       插件 Rust 工程
│   ├── Cargo.toml                依赖 + release profile
│   ├── rust-toolchain.toml       钉 Rust 1.98.0 + wasm32-wasip2
│   ├── plugin-manifest.json      插件清单(改这里!)
│   ├── src/lib.rs                插件入口(改这里!)
│   └── wit/plugin.wit            组件接口(一般不用改)
├── scripts/
│   ├── build-plugin.sh           本地/CI 通用构建脚本
│   └── paasplugin.py             打包/签名/验指纹/keygen(零三方依赖除签名)
├── .github/workflows/build.yml   GitHub Actions(推 tag → release asset)
├── .workflow/build.yml           Gitee Go(推 tag → 流水线产物)
├── .gitignore                    排除 target/ dist/ 密钥
├── LICENSE                       MIT
└── README.md                     本文件
```

---

## 常见问题

**Q: 为什么平台不帮我构建?**
A: 供应链边界。平台只拉取**你签字/你 CI 签字**的产物并校验指纹,不碰你的源码。这样你不必担心平台篡改,平台也不必替你背构建环境的锅。

**Q: 我能在私有仓用吗?**
A: 可以。GitHub release asset 的 URL 即使仓私有也能访问 —— 但访问需要 token。建议插件包发 Public 仓(只放编译产物,源码仍可在私有仓),或把 asset 重新传一份到对象存储。

**Q: 插件能用什么系统调用?**
A: 它是 WebAssembly 组件,**不能**直接 socket/file/环境变量。能用的宿主能力都列在 `plugin/wit/plugin.wit` 里(目前是 log/identity/now-nanos),更多能力随平台版本开放。

**Q: `wasm_not_component` 报错?**
A: 你编出了普通 wasm 模块而不是组件。确认用的是 `wasm32-wasip2` target 和 `wit-bindgen` 0.61.x;`scripts/build-plugin.sh` 已经在打包前帮你挡了这一条。

**Q: 版本号怎么管理?**
A: tag 名就是版本号(`v0.1.0` → `0.1.0`)。同一 `plugin_id` + `version` 平台只接收一次,改了内容请递增版本号再发新 tag,**不要删 tag 重发**。

---

## License

MIT,随便用。
