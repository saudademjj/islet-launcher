#!/usr/bin/env python3
"""Writes, signs, or verifies the update manifest that MC_LAUNCHER_UPDATE_URL points to.

Each run adds packages for one or more platforms, with their SHA-256, so the
macOS, Windows and Linux builds can each add theirs to the same file:

    scripts/update-manifest.py build/latest.json --version 0.5.7 \\
        --page https://example.com/releases/0.5.7 --notes "What's new" \\
        --base-url https://example.com/download/0.5.7/ \\
        --sign-key-env UPDATE_SIGNING_KEY \\
        macos-aarch64=build/Islet-0.5.7-arm64.dmg

When signing is enabled, a detached Ed25519 signature is written to
`<manifest>.sig` (base64-encoded 64-byte signature over
`b"islet-update-v1\\n" + raw_manifest_bytes`).

Standalone modes:
    scripts/update-manifest.py --keygen
    scripts/update-manifest.py --verify release/latest.json --pubkey <base64>
    scripts/update-manifest.py --self-test
"""
import argparse
import base64
import hashlib
import json
import os
import re
import secrets
import sys
import time
from pathlib import Path

PLATFORM = re.compile(r"^(?:(?:macos|windows|linux)-(?:aarch64|x86_64|universal)|windows-(?:aarch64|x86_64)-portable)$")
# The launcher only downloads packages whose names are plain (update.rs).
PLAIN_NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._+-]{0,119}$")
KNOWN = (".dmg", ".exe", ".msi", ".appimage", ".deb", ".rpm", ".zip")
SIGNATURE_DOMAIN = b"islet-update-v1\n"

# ----- Pure-stdlib RFC 8032 Ed25519 (zero external dependencies) -------------

_P = (1 << 255) - 19
_L = (1 << 252) + 27742317777372353535851937790883648493
_D = (-121665 * pow(121666, _P - 2, _P)) % _P
_I = pow(2, (_P - 1) // 4, _P)


def _xrecover(y: int) -> int:
    xx = (y * y - 1) * pow(_D * y * y + 1, _P - 2, _P) % _P
    x = pow(xx, (_P + 3) // 8, _P)
    if (x * x - xx) % _P != 0:
        x = (x * _I) % _P
    if (x * x - xx) % _P != 0:
        raise ValueError("point is not on edwards25519 curve")
    if x & 1:
        x = _P - x
    return x


_BY = (4 * pow(5, _P - 2, _P)) % _P
_BX = _xrecover(_BY)
_B = (_BX, _BY, 1, (_BX * _BY) % _P)
_IDENTITY = (0, 1, 1, 0)


def _point_add(p1: tuple[int, int, int, int], p2: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    x1, y1, z1, t1 = p1
    x2, y2, z2, t2 = p2
    a = ((y1 - x1) * (y2 - x2)) % _P
    b = ((y1 + x1) * (y2 + x2)) % _P
    c = (2 * _D * t1 * t2) % _P
    d = (2 * z1 * z2) % _P
    e = (b - a) % _P
    f = (d - c) % _P
    g = (d + c) % _P
    h = (b + a) % _P
    return ((e * f) % _P, (g * h) % _P, (f * g) % _P, (e * h) % _P)


def _scalar_mult(s: int, point: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    acc = _IDENTITY
    addend = point
    while s > 0:
        if s & 1:
            acc = _point_add(acc, addend)
        addend = _point_add(addend, addend)
        s >>= 1
    return acc


def _encode_point(point: tuple[int, int, int, int]) -> bytes:
    x, y, z, _ = point
    zi = pow(z, _P - 2, _P)
    x = (x * zi) % _P
    y = (y * zi) % _P
    encoded = y | ((x & 1) << 255)
    return encoded.to_bytes(32, "little")


def _decode_point(raw: bytes) -> tuple[int, int, int, int]:
    if len(raw) != 32:
        raise ValueError("point must be 32 bytes")
    bits = int.from_bytes(raw, "little")
    sign = (bits >> 255) & 1
    y = bits & ((1 << 255) - 1)
    if y >= _P:
        raise ValueError("non-canonical y coordinate")
    x = _xrecover(y)
    if x == 0 and sign == 1:
        raise ValueError("non-canonical zero x with sign bit")
    if (x & 1) != sign:
        x = _P - x
    return (x, y, 1, (x * y) % _P)


def _expand_seed(seed: bytes) -> tuple[int, bytes, bytes]:
    if len(seed) != 32:
        raise ValueError(f"Ed25519 seed must be 32 bytes, got {len(seed)}")
    h = hashlib.sha512(seed).digest()
    a = int.from_bytes(h[:32], "little")
    a &= (1 << 254) - 8
    a |= 1 << 254
    pubkey = _encode_point(_scalar_mult(a, _B))
    return a, h[32:], pubkey


def ed25519_public_key(seed: bytes) -> bytes:
    _, _, pubkey = _expand_seed(seed)
    return pubkey


def ed25519_sign(seed: bytes, message: bytes) -> bytes:
    a, prefix, pubkey = _expand_seed(seed)
    r = int.from_bytes(hashlib.sha512(prefix + message).digest(), "little") % _L
    r_bytes = _encode_point(_scalar_mult(r, _B))
    k = int.from_bytes(hashlib.sha512(r_bytes + pubkey + message).digest(), "little") % _L
    s = (r + k * a) % _L
    return r_bytes + s.to_bytes(32, "little")


def ed25519_verify(pubkey: bytes, message: bytes, signature: bytes) -> bool:
    if len(pubkey) != 32 or len(signature) != 64:
        return False
    r_bytes = signature[:32]
    s = int.from_bytes(signature[32:], "little")
    if s >= _L:
        return False
    try:
        a_point = _decode_point(pubkey)
        r_point = _decode_point(r_bytes)
    except ValueError:
        return False
    k = int.from_bytes(hashlib.sha512(r_bytes + pubkey + message).digest(), "little") % _L
    lhs = _encode_point(_scalar_mult(s, _B))
    rhs = _encode_point(_point_add(r_point, _scalar_mult(k, a_point)))
    return lhs == rhs


def decode_b64_exact(text: str, expected_len: int, label: str) -> bytes:
    try:
        raw = base64.b64decode(text.strip(), validate=True)
    except Exception as exc:
        sys.exit(f"invalid base64 {label}: {exc}")
    if len(raw) != expected_len:
        sys.exit(f"invalid {label}: expected {expected_len} bytes, got {len(raw)}")
    return raw


def sign_manifest(manifest_path: Path, seed: bytes, expected_pubkey_b64: str | None = None) -> Path:
    pubkey = ed25519_public_key(seed)
    pubkey_b64 = base64.b64encode(pubkey).decode("ascii")
    if expected_pubkey_b64:
        expected = decode_b64_exact(expected_pubkey_b64, 32, "public key")
        if pubkey != expected:
            sys.exit(
                f"signing key mismatch: derived public key {pubkey_b64} does not match expected {expected_pubkey_b64.strip()}"
            )
    raw = manifest_path.read_bytes()
    sig = ed25519_sign(seed, SIGNATURE_DOMAIN + raw)
    assert ed25519_verify(pubkey, SIGNATURE_DOMAIN + raw, sig), "self-verification of signature failed"
    sig_path = manifest_path.with_name(manifest_path.name + ".sig")
    sig_path.write_text(base64.b64encode(sig).decode("ascii") + "\n", encoding="utf-8")
    return sig_path


def verify_manifest(manifest_path: Path, pubkey_b64: str, sig_path: Path | None = None) -> bool:
    pubkey = decode_b64_exact(pubkey_b64, 32, "public key")
    sig_file = sig_path or manifest_path.with_name(manifest_path.name + ".sig")
    if not manifest_path.is_file():
        sys.exit(f"manifest not found: {manifest_path}")
    if not sig_file.is_file():
        sys.exit(f"signature not found: {sig_file}")
    sig = decode_b64_exact(sig_file.read_text(encoding="utf-8"), 64, "signature")
    return ed25519_verify(pubkey, SIGNATURE_DOMAIN + manifest_path.read_bytes(), sig)


def self_test() -> int:
    # RFC 8032 §7.1 official Ed25519 test vectors 1, 2, and 3.
    vectors = [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
            "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da"
            "085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
        (
            "c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7",
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
            "af82",
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac"
            "18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        ),
    ]
    for i, (seed_hex, pub_hex, msg_hex, sig_hex) in enumerate(vectors, start=1):
        seed = bytes.fromhex(seed_hex)
        pub = bytes.fromhex(pub_hex)
        msg = bytes.fromhex(msg_hex)
        expected_sig = bytes.fromhex(sig_hex)
        assert ed25519_public_key(seed) == pub, f"vector {i} pubkey mismatch"
        got_sig = ed25519_sign(seed, msg)
        assert got_sig == expected_sig, f"vector {i} signature mismatch"
        assert ed25519_verify(pub, msg, got_sig), f"vector {i} verify failed"
        tampered = bytes([got_sig[0] ^ 1]) + got_sig[1:]
        assert not ed25519_verify(pub, msg, tampered), f"vector {i} accepted tampered sig"
        assert not ed25519_verify(pub, msg + b"!", got_sig), f"vector {i} accepted tampered msg"
    # Verify interleaved CLI flags + positional packages parsing (used by release.yml).
    parser = build_parser()
    parsed = parser.parse_intermixed_args([
        "release/latest.json",
        "--version", "0.5.7",
        "--page", "https://example.com/releases/tag/v0.5.7",
        "--base-url", "https://example.com/releases/download/v0.5.7/",
        "--sign-key-env", "UPDATE_SIGNING_KEY",
        "--verify-pubkey", "11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=",
        "windows-x86_64=release/Islet-0.5.7-x64-setup.exe",
        "windows-x86_64-portable=release/Islet-0.5.7-x64-portable.exe",
        "macos-aarch64=release/Islet-0.5.7-arm64.dmg",
    ])
    assert parsed.manifest == Path("release/latest.json")
    assert len(parsed.packages) == 3
    assert PLATFORM.match("windows-x86_64-portable")
    assert PLATFORM.match("windows-aarch64-portable")
    assert not PLATFORM.match("macos-aarch64-portable")

    print("OK: RFC 8032 Ed25519 vectors 1..3, tamper checks, and CLI parsing passed")
    return 0


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def load_signing_seed(args: argparse.Namespace) -> bytes | None:
    if args.sign_key_file and args.sign_key_env:
        sys.exit("specify at most one of --sign-key-file and --sign-key-env")
    if args.sign_key_file:
        return decode_b64_exact(args.sign_key_file.read_text(encoding="utf-8"), 32, "signing key")
    if args.sign_key_env:
        raw = os.environ.get(args.sign_key_env, "").strip()
        if not raw:
            sys.exit(f"signing key env var {args.sign_key_env} is empty or unset")
        return decode_b64_exact(raw, 32, f"signing key ({args.sign_key_env})")
    return None


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("manifest", nargs="?", type=Path)
    parser.add_argument("--version")
    parser.add_argument("--page", help="the release page (https)")
    parser.add_argument("--base-url", help="where the packages are uploaded (https)")
    parser.add_argument("--notes", default="")
    parser.add_argument("--sign-key-env", help="environment variable holding base64 32-byte Ed25519 seed")
    parser.add_argument("--sign-key-file", type=Path, help="file holding base64 32-byte Ed25519 seed")
    parser.add_argument("--verify-pubkey", help="expected base64 32-byte Ed25519 public key when signing")
    parser.add_argument("--verify", type=Path, metavar="MANIFEST", help="verify MANIFEST against MANIFEST.sig")
    parser.add_argument("--pubkey", help="base64 32-byte Ed25519 public key for --verify")
    parser.add_argument("--keygen", action="store_true", help="generate a fresh Ed25519 signing keypair")
    parser.add_argument("--self-test", action="store_true", help="run RFC 8032 Ed25519 self-tests")
    parser.add_argument("packages", nargs="*", metavar="platform=file")
    return parser


def main() -> int:
    parser = build_parser()
    args = parser.parse_intermixed_args()

    if args.self_test:
        return self_test()

    if args.keygen:
        seed = secrets.token_bytes(32)
        pub = ed25519_public_key(seed)
        print("UPDATE_SIGNING_KEY (keep secret, store in GitHub Secrets):")
        print(base64.b64encode(seed).decode("ascii"))
        print("\nMC_LAUNCHER_UPDATE_PUBKEY (public, embed in launcher):")
        print(base64.b64encode(pub).decode("ascii"))
        return 0

    if args.verify:
        if not args.pubkey:
            sys.exit("--verify requires --pubkey")
        if not verify_manifest(args.verify, args.pubkey):
            sys.exit(f"signature verification FAILED for {args.verify}")
        print(f"OK: valid Ed25519 signature for {args.verify}")
        return 0

    if not args.manifest or not args.version or not args.page or not args.base_url or not args.packages:
        parser.error("manifest, --version, --page, --base-url, and at least one platform=file package are required")

    for url in (args.page, args.base_url):
        if not url.startswith("https://"):
            sys.exit(f"not an https address: {url}")
    base = args.base_url if args.base_url.endswith("/") else args.base_url + "/"

    manifest = {}
    if args.manifest.exists():
        manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
        if manifest.get("version") != args.version:
            manifest = {}
    issued = int(time.time())
    manifest.update({"version": args.version, "url": args.page, "issuedAt": issued, "expiresAt": issued + 89 * 86400})
    if args.notes or "notes" not in manifest:
        manifest["notes"] = args.notes
    downloads = manifest.setdefault("downloads", {})

    for item in args.packages:
        platform, _, file = item.partition("=")
        path = Path(file)
        if not PLATFORM.match(platform):
            sys.exit(f"unknown platform {platform!r}: use e.g. macos-aarch64, windows-x86_64, linux-x86_64")
        if not path.is_file():
            sys.exit(f"no such package: {path}")
        if not PLAIN_NAME.match(path.name) or not path.name.lower().endswith(KNOWN):
            sys.exit(f"the launcher won't download {path.name!r}: use letters, digits and . _ - + and a package extension")
        size = path.stat().st_size
        if not 0 < size <= 128 * 1024 * 1024:
            sys.exit(f"update packages must be between 1 byte and 128 MiB: {path}")
        downloads[platform] = {"url": base + path.name, "sha256": sha256(path), "size": size}
        print(f"{platform}: {path.name} {downloads[platform]['sha256']}")

    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    args.manifest.write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {args.manifest}")

    seed = load_signing_seed(args)
    if seed is not None:
        sig_path = sign_manifest(args.manifest, seed, args.verify_pubkey)
        print(f"wrote {sig_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
