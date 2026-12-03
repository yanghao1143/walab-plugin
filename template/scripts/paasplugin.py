#!/usr/bin/env python3
"""WALAB `.paasplugin` 打包与签名工具(零第三方依赖,Python 3.8+)。

四个子命令:

    python3 paasplugin.py keygen
        生成 Ed25519 密钥对。私钥(原始 32 字节种子)写 author-private-key.b64,
        公钥写 author-public-key.b64(基64,登记到平台时用这串)。
        两文件都不要提交进 git。

    python3 paasplugin.py pack <out.paasplugin> [--sign KEY_ID]
        把当前目录的 plugin-manifest.json / plugin.wasm 打成 `.paasplugin`。
        --sign 需要存在 author-private-key.b64,会把 signature.json 一并打进包。

    python3 paasplugin.py verify <pkg.paasplugin>
        只打印包的 package_digest / artifact_digest / 成员清单,不做任何签名校验,
        用来在发版后核对平台返回值。

    python3 paasplugin.py pubkey
        从 author-private-key.b64 推公钥并打印(基64)。

设计要点(和平台侧校验规则一一对应):
  * 归档只放普通文件,相对路径,无符号链接/目录/绝对路径;
  * content_digest = sha256 over 排序后的 "<hex-sha256> <path>\\n" 行,
    明确排除 signature.json;
  * 签名是对 content_digest 字符串(含 "sha256:" 前缀)的字节做 Ed25519;
  * 重打包不会改变 content_digest,但会改变 package_digest(整包指纹)。

依赖:仅标准库 + `cryptography`(仅 keygen/sign/pubkey 用)。
零依赖极简版把密钥操作单独放在 `keygen`/`sign` 两个子命令里,只有用到它们
才需要 `pip install cryptography`。
"""
import argparse
import base64
import hashlib
import io
import json
import os
import sys
import tarfile

KEY_FILE = "author-private-key.b64"
PUB_FILE = "author-public-key.b64"


def sha256_hex(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def load_seed(path: str = KEY_FILE) -> bytes:
    with open(path, "rb") as f:
        return base64.b64decode(f.read().strip())


def ed25519_priv_from_seed(seed: bytes):
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    return Ed25519PrivateKey.from_private_bytes(seed)


def keygen() -> None:
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    key = Ed25519PrivateKey.generate()
    seed = key.private_bytes(
        serialization.Encoding.Raw,
        serialization.PrivateFormat.Raw,
        serialization.NoEncryption(),
    )
    pub = key.public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    with open(KEY_FILE, "wb") as f:
        f.write(base64.b64encode(seed) + b"\n")
    with open(PUB_FILE, "wb") as f:
        f.write(base64.b64encode(pub) + b"\n")
    print(f"私钥已写入 {KEY_FILE}  —— 保密,绝不提交进 git")
    print(f"公钥已写入 {PUB_FILE}")
    print("公钥 base64(登记到平台时用这一串):")
    print(base64.b64encode(pub).decode())


def pubkey() -> None:
    from cryptography.hazmat.primitives import serialization

    key = ed25519_priv_from_seed(load_seed())
    raw = key.public_key().public_bytes(
        serialization.Encoding.Raw, serialization.PublicFormat.Raw
    )
    print(base64.b64encode(raw).decode())


def read_member_bytes(tar: tarfile.TarFile, name: str) -> bytes:
    fh = tar.extractfile(name)
    if fh is None:
        raise RuntimeError(f"成员 {name} 读不出来")
    return fh.read()


def members_of(path: str) -> dict:
    members = {}
    with tarfile.open(path, "r:gz") as tar:
        for m in tar.getmembers():
            if not m.isfile():
                raise RuntimeError(f"包里有不支持的成员: {m.name}(只允许普通文件)")
            members[m.name] = read_member_bytes(tar, m.name)
    return members


def content_digest(members: dict) -> str:
    lines = []
    for name in sorted(k for k in members if k != "signature.json"):
        lines.append(f"{sha256_hex(members[name])} {name}\n")
    return "sha256:" + sha256_hex("".join(lines).encode())


def make_envelope(members: dict, key_id: str) -> dict:
    seed = load_seed()
    key = ed25519_priv_from_seed(seed)
    digest = content_digest(members)
    sig = key.sign(digest.encode())
    return {
        "alg": "ed25519",
        "key_id": key_id,
        "content_digest": digest,
        "signature": base64.b64encode(sig).decode(),
    }


def pack(out_path: str, sign_key_id: str = None) -> None:
    members = {}
    for fname in ("plugin-manifest.json", "plugin.wasm"):
        if not os.path.isfile(fname):
            sys.exit(f"缺少必需文件: {fname}")
        with open(fname, "rb") as f:
            members[fname] = f.read()

    if sign_key_id:
        members["signature.json"] = json.dumps(
            make_envelope(members, sign_key_id), separators=(",", ":")
        ).encode()

    # 排序后逐个 add,保证字节级可复现(tar 头部不含 mtime 差异更稳,
    # 但平台只按整包字节判等,重打包本来就应该换 package_digest)。
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        for name in sorted(members):
            payload = members[name]
            info = tarfile.TarInfo(name)
            info.size = len(payload)
            info.mode = 0o644
            tar.addfile(info, io.BytesIO(payload))
    data = buf.getvalue()
    with open(out_path, "wb") as f:
        f.write(data)
    print(f"wrote {out_path} ({len(data)} bytes)")
    print(f"package_digest  sha256:{sha256_hex(data)}")
    print(f"artifact_digest sha256:{sha256_hex(members['plugin.wasm'])}")
    print(f"content_digest  {content_digest(members)}")


def verify(path: str) -> None:
    members = members_of(path)
    with open(path, "rb") as f:
        whole = f.read()
    print(f"package_digest  sha256:{sha256_hex(whole)}")
    if "plugin.wasm" in members:
        print(f"artifact_digest sha256:{sha256_hex(members['plugin.wasm'])}")
    print(f"content_digest  {content_digest(members)}")
    print("members:")
    for name in sorted(members):
        print(f"  {name}  ({len(members[name])} bytes)")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)

    sub.add_parser("keygen", help="生成 Ed25519 密钥对")
    sub.add_parser("pubkey", help="打印当前私钥对应的公钥(base64)")

    pk = sub.add_parser("pack", help="打包当前目录的 plugin-manifest.json + plugin.wasm")
    pk.add_argument("out", help="输出文件,例如 hello-0.1.0.paasplugin")
    pk.add_argument("--sign", metavar="KEY_ID", default=None,
                    help="用 author-private-key.b64 给包签名,KEY_ID 例:author-key-1")

    vf = sub.add_parser("verify", help="打印包指纹和成员清单")
    vf.add_argument("pkg", help=".paasplugin 文件路径")

    args = p.parse_args()
    if args.cmd == "keygen":
        keygen()
    elif args.cmd == "pubkey":
        pubkey()
    elif args.cmd == "pack":
        pack(args.out, sign_key_id=args.sign)
    elif args.cmd == "verify":
        verify(args.pkg)


if __name__ == "__main__":
    main()
