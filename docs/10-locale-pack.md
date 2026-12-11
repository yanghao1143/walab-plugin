# 10 · 多语言：让插件菜单名和界面文案跟着平台语言走

这一章讲**带界面的插件**（`ui-iframe` 类的页面插件）怎么做多语言：用户把平台语言切成中文/英文时，你的插件**菜单里的名字**和**页面里的固定文字**都跟着变，而且**不刷新页面、不丢用户正在输入的内容**。

> 这一章是给**所有带界面插件的作者**看的，尤其适合**不是自己从头搭平台、而是拿来一个插件包要上传**的第三方作者——你不需要懂平台内部的协议细节，照着下面的模板把文件放进去就行。
>
> 纯后端 Wasm 插件没有界面，只有「菜单名」这一半跟它有关，看完第 2 节就可以走了。

## 1. 平台已经替你做了什么

你**不用**自己写任何「监听语言变化」的代码。平台已经做好了三件事：

- 用户一切换平台语言，平台就往你的插件页面里发一个「语言变了」的通知，而且**不会刷新你的页面**——用户正在输入的内容、光标、滚动位置都还在。
- 菜单里显示的插件名，平台会读你清单里的 `display_name_locales`，按当前语言挑中文还是英文来显示；哪个语言没填，就退回显示你原来的 `display_name`。
- 平台**永远不会**去翻译用户填的内容、后端返回的数据——这些永远保持原样。你要管的只有「固定的界面文字」（标题、按钮、提示语这种写死的字）。

所以你要做的只有两件事：**① 在清单里填好菜单的双语名字**；**② 让页面里的固定文字跟着语言变**。两件事都不大。

## 2. 第一半：菜单双语名（改清单）

打开你的 `plugin-manifest.json`，**保留**原来那个单语言 `display_name` 不动，再加一个 `display_name_locales`：

```json
{
  "plugin_id": "plg_example_i18n_demo",
  "plugin_type": "ui-page-plugin",
  "version": "0.1.0",
  "display_name": "Example i18n Demo",
  "display_name_locales": { "zh-CN": "示例多语言插件", "en": "Example i18n Demo" },
  "runtime": { "kind": "ui-iframe", "entry": "index.html" }
}
```

规矩（违反被拒）：

| 规矩 | 说明 |
|---|---|
| 两个键都要给 | 只要写了 `display_name_locales`，`zh-CN` 和 `en` **都得有**，缺一个就校验不过 |
| 每个名字 1～256 字符 | 超了被拒 |
| 只用于显示 | 这两个名字**只是给人看的**，绝不能拿来当身份、路由、授权、签名的依据 |
| 不改 `display_name` | 原来的单语言名保持不变，它是稳定标识 |

不写 `display_name_locales` 也行——那菜单在所有语言下都显示你那个单语言 `display_name`（不报错，但也不翻译）。

## 3. 第二半：页面里的固定文字（4 个文件）

这一半是 4 个小文件，放在你插件的界面目录里（通常叫 `ui/`）。这是平台官方插件用的同一套做法，照抄即可。

### `ui/messages.js` —— 固定文字对照表

只放**写死的界面文字**。用户填的内容、后端返回的数据**不要**放进来（那些不翻译）。`{{名字}}` 是占位符，显示时会被真实值替换。

```js
globalThis.ExampleMessages = {
  "zh-CN": {
    title: "示例多语言插件",
    greeting: "你好，{{name}}。",
    read: "读取"
  },
  en: {
    title: "Example i18n Demo",
    greeting: "Hello, {{name}}.",
    read: "Read"
  }
};
```

### `ui/index.html` —— 给要翻译的元素打标记

给每个要翻译的元素加 `data-i18n="键名"`，然后按顺序引入三个脚本（`uiLocale.js` 在最前）：

```html
<!doctype html>
<html lang="zh-CN">
<head>
  <meta charset="utf-8">
  <title data-i18n="title">示例多语言插件</title>
</head>
<body>
  <main>
    <h1 data-i18n="title">示例多语言插件</h1>
    <p data-i18n="greeting">你好。</p>
    <button type="button" data-i18n="read">读取</button>
  </main>
  <script src="uiLocale.js"></script>
  <script src="messages.js"></script>
  <script src="app.js"></script>
</body>
</html>
```

### `ui/app.js` —— 接线

`pluginId` 和 `pluginVersion` 必须和清单里**一字不差**。`applyLocale` 只负责「重新画一遍界面」——**不许**在这里重新请求业务数据、不许重建状态。

```js
"use strict";
(() => {
  const locale = PaasUiLocale.createHostLocale({
    pluginId: "plg_example_i18n_demo",   // 必须等于清单里的 plugin_id
    pluginVersion: "0.1.0",               // 必须等于清单里的 version
    catalog: ExampleMessages,
    applyLocale: () => render(),
  });

  function render() {
    document.documentElement.lang = locale.locale();
    for (const node of document.querySelectorAll("[data-i18n]")) {
      node.textContent = locale.t(node.dataset.i18n);
    }
  }

  render();
  window.addEventListener("pagehide", () => locale.dispose(), { once: true });
})();
```

### `ui/uiLocale.js` —— 平台提供的助手（别改它）

`uiLocale.js` 是平台统一提供的「语言变化监听+安全校验」助手。它会先校验通知确实来自平台宿主（协议版本、插件 id、会话号、序号递增、防重放都查一遍）才切换语言，并把各种语言写法统一归一到 `zh-CN` 或 `en`。

- 你**不要自己写**这个文件，也**不要改**它——把它当成平台 SDK 的一部分。
- 从平台官方插件仓 / SDK 里**原样拷贝** `shared/uiLocale.js` 这一份放进你的包（它就是个普通脚本，不用编译）。
- **不要**自己另写一套监听语言变化的代码，也别监听别的事件名——平台只保证发 `paas.ui.locale.changed.v1` 这一个通知，用这个助手消费它是唯一受支持的做法。

## 4. 几条不能踩的红线

1. **切语言只是「重新画一遍界面」**。不许刷新页面、不许重新发业务请求、不许丢用户正在输入的内容/光标/选区/滚动位置。如果重绘会冲掉输入，用 `PaasUiLocale.preserveRender(root, render)`（或等效做法）保住现场；用户正在用输入法拼字（IME）时延后重绘。
2. **缺键是「不过审」，不是「悄悄跳过」**。`display_name_locales` 缺一个键，校验直接拒；页面里某个键没翻译，`t()` 会原样返回键名——这是个醒目的「没翻译」标记，平台自检就是靠它抓漏。**不要**为了凑数把一种语言复制到另一种语言里充数。
3. **不要自造语言协议**。初始语言从平台给的上下文里拿，之后的切换只听 `paas.ui.locale.changed.v1`，别自己发明一套。
4. **嵌了带自己多语言的第三方组件**（比如某个自己有 `langCode` 设置的编辑器）：在 `applyLocale` 里把 `locale.locale()` 桥接进那个组件自己的语言设置，而不是绕开平台通知或刷新页面。
5. **纯后端 Wasm 插件没有页面**，第 3 节不适用，只做第 2 节的菜单双语名就够了。混合型插件（Wasm + 一个页面入口）只对页面那一半做。

## 5. 上线前自己先验一遍

切平台语言 中文 → 英文 → 中文，确认：

- 菜单里的插件名跟着变；
- 页面里的固定文字跟着变；
- 整个过程**页面没刷新、你提前输入的内容还在**。

如果你的插件是在平台官方插件仓里开发的，还可以跑两条命令做机器自检（第三方脱仓开发的没有这两条，以人工上面验证为准）：

```bash
npm run sync:ui-locale   # 把最新的 uiLocale.js 同步进你的插件，并校验确实用上了
npm run test:ui-locale   # 校验清单双 language 配对 + 语言事件消费行为 + 缺键
```

## 6. 一份能直接抄的完整例子

平台官方插件仓里有个最小的合成示例插件 `gva175-synthetic`，它的 `ui/` 目录（`index.html` + `messages.js` + `app.js` + `uiLocale.js`）就是这份模板的完整实现。把这 4 个文件拷过来，换掉对照表里的键、`pluginId`、`pluginVersion` 就是你的了。

---

**相关章节**：菜单名的字段规则见 [03 · 插件清单](03-manifest.md)；上传安装流程见 [06 · 发布与安装](06-publish-and-install.md)。
