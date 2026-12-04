# paas-plugin-template —— 从零开始，每一步点哪里都写清楚了

> 这份说明假设你**从来没用过 git、没建过 GitHub 仓库**。照着点鼠标就行。
> 如果你已经会 git，直接看每步开头的命令行版本，跳过鼠标步骤。

你要做的事只有一句话：**把这个模板复制到你自己的仓库里，推一个 tag，拿到插件包直链，粘到插件市场安装**。平台不帮你构建，构建由你自己的 GitHub Actions 自动完成——所以你不用装 Rust、不用装编译环境，全部在网页上完成。

---

## 第 0 步：准备（5 分钟，只做一次）

你需要三样东西：

1. **一个 GitHub 账号**。没有就去 https://github.com/signup 注册（填邮箱、设密码、验证邮箱）。
2. **一个能打开 GitHub 的浏览器**。Chrome / Edge 都行。
3. **这个模板仓库的网址**：https://github.com/yanghao1143/walab-plugin

> 不需要：装 git、装 Rust、装 Python。全部在网页上操作。

---

## 第 1 步：建一个属于你自己的空仓（2 分钟）

你的插件要放在**你自己的仓库**里，不是放在模板仓库里。所以现在去 GitHub 建一个空仓。

**鼠标操作：**

1. 打开 https://github.com，确认右上角已经登录（能看到你的头像）。
2. 点页面**右上角的头像左边那个 "+"号**（在搜索框右边、头像左边），会弹出一个下拉菜单。
3. 在下拉菜单里点 **"New repository"**（新建仓库）。
4. 进入 "Create a new repository" 页面，按下面填：

   | 页面上的项 | 你填什么 | 说明 |
   |---|---|---|
   | **Repository name**（仓库名） | 比如 `my-first-walab-plugin` | 只能用小写字母、数字、连字符 `-`。这就是你的插件仓库名，记下来 |
   | Description（描述） | 可以不填 | |
   | **Public / Private** | 选 **Public**（公开） | 必须公开，否则平台拉不到你的插件包 |
   | **Add a README file** | **不要勾** ❌ | 保持空仓，否则会多一个提交 |
   | **Add .gitignore** | 选 **None** | 不要选任何模板 |
   | **Choose a license** | 选 **None** | 不要选 |

5. 拉到底部，点绿色按钮 **"Create repository"**。
6. 建好后浏览器会跳转到一个页面，网址长这样：
   ```
   https://github.com/你的用户名/my-first-walab-plugin
   ```
   **把这个网址复制下来，后面要用。** 页面会显示一串 git 命令（"Quick setup"），**不用管它们**，我们用网页操作，不用命令行。

> ✅ **做完检查**：你的仓库页面应该显示 "This repository is empty" 或者只有一行说明，**没有任何文件**。这就对了。

---

## 第 2 步：把模板文件复制到你的仓库（10 分钟，全在网页上）

现在要把模板仓库里的文件，一个一个上传到你的空仓里。GitHub 网页版可以上传文件，所以不用装 git。

### 2.1 先看看模板里有什么

打开模板目录：https://github.com/yanghao1143/walab-plugin/tree/main/template

你会看到这些文件和文件夹：

```
template/
├── plugin/                  ← 插件代码（要改里面的两个文件）
│   ├── Cargo.toml
│   ├── rust-toolchain.toml
│   ├── plugin-manifest.json    ← ⭐ 必改
│   ├── src/
│   │   └── lib.rs              ← ⭐ 写你的逻辑的地方
│   └── wit/
│       └── plugin.wit
├── scripts/
│   ├── build-plugin.sh
│   └── paasplugin.py
├── .github/
│   └── workflows/
│       └── build.yml          ← GitHub 自动构建的配置（很重要，别漏）
├── .workflow/
│   └── build.yml              ← Gitee 用的（用 GitHub 的话可以不管，但建议也传）
├── .gitattributes
├── .gitignore
├── LICENSE
└── README.md                  ← 你正在看的这个文件（可以不上传，或上传后自己改）
```

### 2.2 在你的仓库里上传这些文件

**鼠标操作：**

1. 打开你自己的仓库页面（第 1 步建的那个，网址类似 `https://github.com/你的用户名/my-first-walab-plugin`）。
2. 因为你的仓库是空的，页面中间会有一个蓝色链接 **"uploading an existing file"**（或者如果页面显示的是 git 命令，找这个链接点它）。
   - 如果找不到这个链接：点仓库名下面的 **"Add file"** 按钮 → **"Upload files"**。
3. 进入上传页面后，**不要关这个页面**。现在去下载模板文件。

### 2.3 下载模板文件到本地

**鼠标操作：**

1. 新开一个浏览器标签，打开 https://github.com/yanghao1143/walab-plugin
2. 点绿色按钮 **"<> Code"**（在页面右上方，仓库文件列表上面）。
3. 在弹出的菜单里点 **"Download ZIP"**。
4. 浏览器会下载一个 `walab-plugin-main.zip` 文件到你的"下载"文件夹。
5. 找到这个 zip，**解压**它（Windows：右键 → 全部解压缩）。
6. 解压后进入 `walab-plugin-main` 文件夹，再进入里面的 `template` 文件夹。你看到的所有文件就是你要上传的。

### 2.4 把文件传上去

**鼠标操作（分几批传，因为网页上传一次不能传太多）：**

**第一批：传 `.github` 文件夹（最容易漏，先传它）**

1. 回到你的仓库的 "Upload files" 页面。
2. 在 Windows 文件管理器里，进入解压出来的 `template` 文件夹。
3. **注意：`.github` 是隐藏文件夹！** 如果看不到它：
   - Windows 11：文件管理器顶部点 **"查看"** → 勾选 **"隐藏的项目"**
   - Windows 10：文件管理器顶部点 **"查看"** 选项卡 → 勾选 **"隐藏的项目"**
4. 把 `.github` 文件夹**整个拖**到网页的上传区域（写着 "Drag files here" 的那个框）。
5. 页面会显示 `.github/workflows/build.yml` 被加入列表。
6. 拉到底部，点绿色按钮 **"Commit changes"**（不用改任何文字）。
7. 等页面跳转回仓库首页。

**第二批：传 `plugin` 文件夹**

1. 再次点 **"Add file"** → **"Upload files"**。
2. 把 `template/plugin` 文件夹整个拖进上传框。
3. 点 **"Commit changes"**。

**第三批：传剩下的文件**

1. 再次 **"Add file"** → **"Upload files"**。
2. 把 `template` 文件夹里剩下的东西全选拖进去：
   - `scripts` 文件夹
   - `.workflow` 文件夹
   - `.gitattributes` 文件
   - `.gitignore` 文件
   - `LICENSE` 文件
   - （`README.md` 可以传也可以不传，传了之后建议自己改掉）
3. 点 **"Commit changes"**。

### 2.5 检查结构对不对

**鼠标操作：**

打开你的仓库首页 `https://github.com/你的用户名/my-first-walab-plugin`，看文件列表。

✅ **正确的结构**——仓库第一层直接看到这些：

```
my-first-walab-plugin/
├── .github/          ← 有这个，点进去应该有 workflows/build.yml
├── .workflow/
├── plugin/
├── scripts/
├── .gitattributes
├── .gitignore
├── LICENSE
└── README.md
```

❌ **错误的结构**——如果你看到一个 `template/` 文件夹套在外面，说明多传了一层，要重新传。

> 🔍 **特别检查 `.github`**：点进 `.github` → `workflows`，确认里面有 `build.yml`。这个文件是让 GitHub 自动帮你打包的关键，**漏了它后面什么都不会发生**。

---

## 第 3 步：改三个必须改的字段（5 分钟，直接在网页上编辑）

### 3.1 改 plugin-manifest.json（必改）

**鼠标操作：**

1. 在你的仓库页面，点 `plugin` 文件夹。
2. 点 `plugin-manifest.json` 文件。
3. 点文件右上角的 **✏️ 铅笔图标**（"Edit this file"）。
4. 你会看到一段 JSON。找到下面三行，改引号里的内容：

   | 字段 | 改成什么 | 规则 |
   |---|---|---|
   | `"plugin_id": "plg_hello_paas"` | 改成你自己的 ID，比如 `"plg_zhangsan_hello"` | **必须 `plg_` 开头**，只能小写字母、数字、下划线。全平台不能和别人重复，建议加上你的名字 |
   | `"display_name": "Hello WALAB 插件"` | 改成给人看的名字，比如 `"张三的第一个插件"` | 随便写，中文英文都行 |
   | `"vendor_id": "your-vendor-id"` | 改成你或公司的标识，比如 `"zhangsan"` 或 `"my-company"` | 小写字母数字连字符 |

5. 改完拉到底部，点绿色按钮 **"Commit changes"**（弹窗里不用改任何东西，直接再点 **"Commit changes"**）。

### 3.2 改 Cargo.toml 里的插件名（必改）

**鼠标操作：**

1. 回到 `plugin` 文件夹，点 `Cargo.toml`。
2. 点 **✏️ 铅笔图标**。
3. 找到 `name = "hello_paas_plugin"` 这一行（在前几行），把引号里的名字改成你自己的，比如 `name = "zhangsan_hello_plugin"`。
   - **规则**：只能小写字母、数字、下划线。
   - **建议**：和你的 `plugin_id` 去掉 `plg_` 后保持一致，好记。
4. 拉到底部 **"Commit changes"**。

### 3.3 同步改 build-plugin.sh 里的产物文件名（必改，最容易漏！）

因为你改了 Cargo.toml 的 `name`，编译出来的 wasm 文件名也会变，所以构建脚本里引用的文件名要同步改。

**鼠标操作：**

1. 回到仓库首页，点 `scripts` 文件夹。
2. 点 `build-plugin.sh`。
3. 点 **✏️ 铅笔图标**。
4. 找到第 29 行左右这一行：

   ```bash
   WASM_SRC="plugin/target/wasm32-wasip2/release/hello_paas_plugin.wasm"
   ```

5. 把最后的 `hello_paas_plugin.wasm` 改成你的新名字，比如：

   ```bash
   WASM_SRC="plugin/target/wasm32-wasip2/release/zhangsan_hello_plugin.wasm"
   ```

   > ⚠️ 这个名字 = Cargo.toml 里 `name` 的值 + `.wasm`。**必须完全一致**，一个字符都不能差，否则构建会失败报"没找到构建产物"。

6. **"Commit changes"**。

---

## 第 4 步：写你自己的插件逻辑（可选，先跳过也能跑通）

> **第一次做建议先跳过这一步**，用模板自带的示例逻辑把流程跑通。跑通之后再回来改。

如果你想改：在仓库里点 `plugin/src/lib.rs` → ✏️ 编辑。里面有一个 `match req.op.as_str()`，自带三个示例操作：

- `"echo"` —— 原样返回输入
- `"add"` —— 加法示例
- `"host"` —— 演示调用平台能力

输入输出都是字节数组（`Vec<u8>`），你和调用方自己约定格式（一般就是 JSON 字符串的字节）。加你自己的 op 就行。改完记得 Commit。

> 这个文件改不改**不影响**后面的打包安装流程——模板自带的内容就能编译出合法的插件包。

---

## 第 5 步：发一个版本，让 GitHub 自动打包（3 分钟 + 等 3 分钟）

现在是最关键的一步：**推一个 tag**。tag 就是版本号，GitHub 检测到你推了 `v` 开头的 tag，就会自动开始构建。

> 这一步开始需要用到 git 命令了。如果你实在不想装 git，看 5.2 的"纯网页替代方案"。

### 5.1 有 git 的做法（推荐）

如果你电脑上装了 git（没有的话去 https://git-scm.com/download/win 下载安装，一路下一步）：

打开终端（Windows：按 `Win + R`，输入 `cmd`，回车），执行：

```bash
# 1. 把仓库克隆到本地（把网址换成你自己的）
git clone https://github.com/你的用户名/my-first-walab-plugin.git
cd my-first-walab-plugin

# 2. 打一个版本 tag
git tag v0.1.0

# 3. 推送 tag 到 GitHub（会要求登录，按提示在浏览器里授权）
git push origin v0.1.0
```

### 5.2 纯网页替代方案（不用装 git）

GitHub 网页版可以直接创建 Release，创建时会顺带打 tag：

**鼠标操作：**

1. 打开你的仓库首页。
2. 看页面**右边栏**，找到 **"Releases"** 那一栏（在 "About" 下面）。
3. 点 **"Create a new release"**（或者如果已经有了会显示 "Releases" 点进去再点 "Draft a new release"）。
4. 进入 Release 创建页面：

   | 页面上的项 | 你填什么 |
   |---|---|
   | **Choose a tag**（选择标签） | 点这个输入框，输入 `v0.1.0`，然后点下面出现的 **"+ Create new tag: v0.1.0 on publish"** |
   | Target（目标分支） | 保持 `main` 不动 |
   | **Release title**（标题） | 填 `v0.1.0` 或 `第一个版本` |
   | Describe this release（描述） | 可以不填 |

5. 拉到底部，点绿色按钮 **"Publish release"**。

   > ⚠️ **重要**：用这种方式创建 tag 时，GitHub Actions 的 tag 触发器**会**被触发（因为 publish release 会创建 tag）。如果遇到没触发的情况，看下面 5.3 的手动触发方法。

### 5.3 等构建跑完，确认成功

**鼠标操作：**

1. 点仓库顶部的 **"Actions"** 选项卡（在 "Code" "Issues" "Pull requests" 那一排）。
2. 你会看到一个名为 **"build-plugin"** 的工作流正在跑（黄色圆点 🟡 = 正在跑）。
3. 等 1~3 分钟，变成绿色勾 ✅ = 成功；红色叉 ❌ = 失败。
4. 如果失败了：点进去看哪一步红了，把红色日志复制下来。最常见失败原因：
   - `WASM_SRC` 文件名和 Cargo.toml 的 `name` 不一致（回到第 3.3 步检查）
   - 漏传了 `.github/workflows/build.yml`（回到第 2 步检查）
5. **手动触发**：如果没有自动跑（比如用网页 Release 方式但 tag 时机不对），可以手动触发：进 **Actions** → 左边点 **"build-plugin"** → 右边 **"Run workflow"** 下拉 → 点绿色 **"Run workflow"** 按钮。

---

## 第 6 步：拿到插件包的下载直链（2 分钟）

构建成功后，插件包会作为 Release 的附件出现。

**鼠标操作：**

1. 回到仓库首页，看右边栏 **"Releases"**，点 **"v0.1.0"**。
2. 在 Release 页面，找到 **"Assets"**（资产/附件）区域，点开展开。
3. 你会看到一个文件，名字类似 `plg_zhangsan_hello-0.1.0.paasplugin`（`你的plugin_id-版本号.paasplugin`）。
4. **右键点这个文件** → **"复制链接地址"**（Copy link address）。
5. 复制到的链接长这样：

   ```
   https://github.com/你的用户名/my-first-walab-plugin/releases/download/v0.1.0/plg_zhangsan_hello-0.1.0.paasplugin
   ```

   **这条链接就是"直链"，复制好，马上要用。**

### 同时拿到 commit hash（40 位字符）

平台要求安装时填 commit hash（为了防止"同一个 URL 内容被偷偷换掉"的供应链攻击）。

**鼠标操作（网页上直接看）：**

1. 打开你的仓库首页。
2. 文件列表上方有一行显示最新的 commit，比如 "zhangsan committed 5 minutes ago"，**commit 信息左边有一串 7 位的短字符**（比如 `a1b2c3d`），点它。
3. 进入 commit 详情页，看浏览器地址栏，网址最后面就是**完整的 40 位 commit hash**，类似：
   ```
   https://github.com/你的用户名/my-first-walab-plugin/commit/a1b2c3d4e5f6...（共40位）
   ```
4. 把这 40 位完整复制下来。

> 如果你有 git，更简单：在仓库目录里运行 `git rev-parse HEAD`，输出的就是那 40 位。
>
> ⚠️ 注意：tag `v0.1.0` 指向的那个 commit 才是对的。一般就是你最新的 commit。

---

## 第 7 步：到 WALAB 插件市场安装（3 分钟）

**鼠标操作：**

1. 打开 WALAB 开发者中心（测试环境：https://developer.walab.ai），登录你的账号。
2. 进入 **插件市场**。
3. 找到 **"按地址安装"**（或"从 URL 安装"）的入口，点进去。
4. 填表：

   | 字段 | 填什么 |
   |---|---|
   | 包地址 / URL | 粘贴第 6 步复制的直链 `https://github.com/.../plg_xxx-0.1.0.paasplugin` |
   | commit hash | 粘贴第 6 步复制的 40 位 hash |

5. 提交，等平台拉取、校验、安装。

> ⚠️ 如果报 `signature_absent`（缺少签名）：说明你的包没有签名。平台默认拒绝无签名包。解决办法看下面"第 8 步：签名"。第一次测试如果你的环境允许无签名包，可以先用着。

---

## 第 8 步：签名（正式发布前必须做，测试可先跳过）

无签名包平台默认**拒绝**安装（错误 `signature_absent`）。签名就是证明"这个包确实是你发的，没被篡改"。

### 方式 A：让 GitHub 替你签（推荐，密钥不进本地仓库）

**鼠标 + 少量命令操作：**

1. **生成密钥对**（这一步需要在本地跑一次 Python，只做一次）：

   如果你电脑有 Python（没有就去 https://www.python.org/downloads/ 装一个）：

   ```bash
   pip install cryptography
   # 克隆或下载你的仓库到本地，进入仓库目录，然后：
   python scripts/paasplugin.py keygen
   ```

   运行后当前目录会出现两个文件：
   - `author-private-key.b64` —— **私钥，保密！**
   - `author-public-key.b64` —— 公钥

   用记事本打开这两个文件，里面各是一串 base64 字符。

2. **把私钥存进 GitHub 仓库的 Secrets**（鼠标操作）：

   1. 打开你的仓库页面。
   2. 点顶部 **"Settings"** 选项卡（仓库名下面那一排最后一个）。
   3. 左边栏找到 **"Secrets and variables"** → 展开 → 点 **"Actions"**。
   4. 点绿色按钮 **"New repository secret"**。
   5. 填：
      - **Name**：`PLUGIN_SIGNING_KEY_B64`（必须一字不差）
      - **Secret**：把 `author-private-key.b64` 文件里的**整串内容**粘贴进去
   6. 点 **"Add secret"**。

3. **把公钥登记到 WALAB 平台**：在 WALAB 的"作者中心"登记公钥（`author-public-key.b64` 的内容）。界面入口随平台版本上线，找平台运营协助。

4. **删掉本地私钥文件**：`author-private-key.b64` 不要提交进 git（`.gitignore` 已经帮你排除了，但自己注意别手动 Add）。私钥只在 GitHub Secrets 里存一份就够。

5. **重新发一个版本**：回到第 5 步，把版本号+1（比如 `v0.1.1`），重新推 tag / 发 Release。这次 CI 检测到密钥存在，会自动产出**带签名**的包。

### 方式 B：本地签完再传上去

```bash
python scripts/paasplugin.py keygen
bash scripts/build-plugin.sh --sign author-key-1 --version 0.1.0
# 产物在 dist/ 里，你自己传到任何能公开访问的直链（对象存储 / release asset）
```

---

## 第 9 步：以后每次改插件怎么发新版（重要！）

> ⚠️ **版本号是不可变的**：同一个 `plugin_id` + `version` 平台只接收一次。内容哪怕改了一个字节，也必须**递增版本号**重新发，**不能删了 tag 重发**。

每次改完代码发新版的流程：

1. 改代码，commit。
2. **把 tag 版本号 +1**：比如上次是 `v0.1.0`，这次就 `v0.1.1`。
   - 有 git：`git tag v0.1.1 && git push origin v0.1.1`
   - 纯网页：Releases → Create a new release → 新 tag 填 `v0.1.1`
3. 等 Actions 跑完，拿到新直链（注意链接里的版本号变了）。
4. 到插件市场用新直链 + 新 commit 安装/升级。

> 💡 如果你遇到 `409 package_version_conflict` 错误，就是这个原因：同一个 `plugin_id@version` 已经传过一次内容不同的包了。解决办法就是版本号 +1 重新发。

---

## 参考：包格式与指纹（排错时用，平时不用看）

`.paasplugin` 就是一个 `.tar.gz` 压缩包，里面至少两个文件：

```
plugin-manifest.json    插件身份证（必填）
plugin.wasm             Wasm 组件（必填）
signature.json          签名（可选，生产强烈建议带）
```

三条指纹（发版后可用 `python scripts/paasplugin.py verify <pkg>` 核对）：

| 指纹 | 是什么 | 用途 |
|---|---|---|
| `package_digest` | 整包 sha256 | 平台按它判"同版本不同字节" |
| `artifact_digest` | `plugin.wasm` 的 sha256 | 运行时校验 |
| `content_digest` | 除 signature.json 外每个文件 sha256 排序拼接再 sha256 | 签名覆盖的就是它，重打包不变，签名仍有效 |

完整规则见 [docs/05-packaging-and-signing.md](../docs/05-packaging-and-signing.md)。

---

## 参考：仓库结构

```
template/
├── plugin/                       插件 Rust 工程
│   ├── Cargo.toml                ⭐ 改 name
│   ├── rust-toolchain.toml       钉 Rust 1.98.0 + wasm32-wasip2（不用改）
│   ├── plugin-manifest.json      ⭐ 改 plugin_id / display_name / vendor_id
│   ├── src/lib.rs                ⭐ 写你的逻辑（第一次可不改）
│   └── wit/plugin.wit            组件接口（一般不用改）
├── scripts/
│   ├── build-plugin.sh           ⭐ 改 WASM_SRC 文件名
│   └── paasplugin.py             打包/签名/验指纹/keygen
├── .github/workflows/build.yml   GitHub 自动构建（别漏传！）
├── .workflow/build.yml           Gitee Go（用 GitHub 可不管）
├── .gitignore                    排除 target/ dist/ 密钥
├── LICENSE                       MIT
└── README.md                     本文件
```

---

## 常见问题

**Q：为什么平台不帮我构建？**
A：供应链边界。平台只拉取**你的 CI 签字**的产物并校验指纹，不碰你的源码。源码归你、密钥归你、构建归你的 CI、安装归平台。

**Q：可以用私有仓吗？**
A：可以但麻烦。GitHub 私有仓的 release asset 需要 token 才能访问，平台拿不到。建议插件包发 Public 仓（只放编译产物，源码仍可在私有仓），或把产物传到对象存储拿公开直链。

**Q：插件能用什么系统调用？**
A：它是 WebAssembly 组件，**不能**直接 socket/file/环境变量。能用的宿主能力都列在 `plugin/wit/plugin.wit` 里（目前是 log/identity/now-nanos），更多能力随平台版本开放。

**Q：报 `wasm_not_component`？**
A：编出来的是普通 wasm 模块而不是组件。确认用 `wasm32-wasip2` target；`scripts/build-plugin.sh` 打包前已经帮你挡了这条。

**Q：报 `signature_absent`？**
A：包没签名。看第 8 步。

**Q：报 `409 package_version_conflict`？**
A：同一个 `plugin_id@version` 已经传过内容不同的包。版本号 +1 重新发，别删 tag 重发。

**Q：用 Gitee 不用 GitHub 行不行？**
A：行。模板附了 `.workflow/build.yml`（Gitee Go 配置）。推到 Gitee 后在仓库 **流水线 → 新建流水线** 里选这个文件。注意 Gitee Go 没有 release asset，产物要从流水线下载后自己传到公开直链（对象存储或另一个仓的 raw），再用那个直链 + commit 安装。如果嫌麻烦，用 GitHub 路径。

---

## License

MIT，随便用。
