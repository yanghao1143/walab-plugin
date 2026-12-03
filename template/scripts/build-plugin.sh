#!/usr/bin/env bash
# WALAB 插件本地/CI 通用构建脚本。
# 用法:
#   bash scripts/build-plugin.sh [--sign KEY_ID] [--version X.Y.Z]
#
# 产物写在 dist/:
#   dist/plugin.wasm                    编出来的组件
#   dist/<id>-<ver>.paasplugin          打好的包(文件名按 manifest 的 id/version 命名)
#   dist/package-digest.txt             整包 sha256,用于发版后核对
#
# 幂等:重复跑同样输入得到同样的包(tar 成员排序固定)。

set -euo pipefail
cd "$(dirname "$0")/.."

VERSION_OVERRIDE=""
SIGN_KEY_ID=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --sign) SIGN_KEY_ID="$2"; shift 2;;
    --version) VERSION_OVERRIDE="$2"; shift 2;;
    *) echo "未知参数: $1" >&2; exit 2;;
  esac
done

echo "== 1. 构建 wasm 组件 (wasm32-wasip2) =="
(cd plugin && cargo build --release --target wasm32-wasip2)

WASM_SRC="plugin/target/wasm32-wasip2/release/hello_paas_plugin.wasm"
if [[ ! -f "$WASM_SRC" ]]; then
  echo "没找到构建产物: $WASM_SRC" >&2
  exit 1
fi

echo "== 2. 校验组件头(第 7 字节必须是 01 = component layer;第 8 字节是版本低位) =="
# 组件头:00 61 73 6d 0d 00 01 00  —— 0-indexed byte[6]=0x01 表示 component
byte7=$(python3 -c "import sys;print(open('$WASM_SRC','rb').read()[6])")
if [[ "$byte7" != "1" ]]; then
  echo "❌ 这不是组件模型 wasm(byte[6]=$byte7,应为 1),上传会被平台拒绝 (wasm_not_component)" >&2
  exit 1
fi
echo "   组件头 OK"

echo "== 3. 准备打包目录 =="
rm -rf dist
mkdir -p dist
cp "$WASM_SRC" dist/plugin.wasm
cp plugin/plugin-manifest.json dist/plugin-manifest.json

# 如果命令行显式给了版本号,把它改写进 manifest 的 version 字段。
if [[ -n "$VERSION_OVERRIDE" ]]; then
  python3 - <<PYEOF
import json
with open("dist/plugin-manifest.json", encoding="utf-8") as f:
    m = json.load(f)
m["version"] = "$VERSION_OVERRIDE"
with open("dist/plugin-manifest.json", "w", encoding="utf-8") as f:
    json.dump(m, f, ensure_ascii=False, indent=2)
    f.write("\n")
PYEOF
  echo "   version 覆写为 $VERSION_OVERRIDE"
fi

PLUGIN_ID=$(python3 -c "import json;print(json.load(open('dist/plugin-manifest.json',encoding='utf-8'))['plugin_id'])")
VERSION=$(python3 -c "import json;print(json.load(open('dist/plugin-manifest.json',encoding='utf-8'))['version'])")
PKG_NAME="${PLUGIN_ID}-${VERSION}.paasplugin"

echo "== 4. 打包 $PKG_NAME =="
if [[ -n "$SIGN_KEY_ID" ]]; then
  if [[ ! -f author-private-key.b64 ]]; then
    echo "--sign 需要当前目录有 author-private-key.b64(见 scripts/paasplugin.py keygen)" >&2
    exit 1
  fi
  cp scripts/paasplugin.py dist/
  (cd dist && python3 paasplugin.py pack "$PKG_NAME" --sign "$SIGN_KEY_ID")
else
  cp scripts/paasplugin.py dist/
  (cd dist && python3 paasplugin.py pack "$PKG_NAME")
fi

echo "== 5. 校验产物 =="
(cd dist && python3 paasplugin.py verify "$PKG_NAME")
sha256sum "dist/$PKG_NAME" | awk '{print $1}' > dist/package-digest.txt
echo "包指纹已写 dist/package-digest.txt"
echo "✅ 完成: dist/$PKG_NAME"
