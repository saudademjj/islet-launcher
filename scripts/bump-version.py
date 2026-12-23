#!/usr/bin/env python3
"""Bump or verify the launcher version across every manifest, lockfile and doc.

Examples:
    python3 scripts/bump-version.py --check
    python3 scripts/bump-version.py 0.5.7
    python3 scripts/bump-version.py 0.5.7 --dry-run
    python3 scripts/bump-version.py --sync-sizes v0.5.7
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEMVER = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$")
ISO_DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
ASSET_VERSION = re.compile(
    r"(Islet-)(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)(-(?:x64|arm64|x86_64|amd64|aarch64)[.-])"
)
WORKSPACE_CRATES = ("islet", "islet-app")

REPOSITORY = "saudademjj/islet-launcher"
SITE_REPO = f"https://github.com/{REPOSITORY}"
SITE_PACKAGES = (
    "aarch64.AppImage", "amd64.deb", "arm64-portable.exe", "arm64-setup.exe",
    "arm64.deb", "arm64.dmg", "x64-portable.exe", "x64-setup.exe",
    "x86_64.AppImage", "x86_64.dmg",
)
SHA256 = re.compile(r"sha256:[0-9a-f]{64}")
JSON_LD = re.compile(r'<script type="application/ld\+json">(.*?)</script>', re.DOTALL)


def read_text(rel: str) -> str:
    return (ROOT / rel).read_text(encoding="utf-8")


def write_text(rel: str, text: str, dry_run: bool) -> bool:
    path = ROOT / rel
    old = path.read_text(encoding="utf-8")
    if old == text:
        return False
    if not dry_run:
        path.write_text(text, encoding="utf-8")
    return True


def read_cargo_version(rel: str) -> str:
    match = re.search(r'(?m)^version\s*=\s*"([^"]+)"', read_text(rel))
    if not match:
        sys.exit(f"could not find version in {rel}")
    return match.group(1)


def replace_cargo_toml(text: str, new_version: str) -> str:
    updated, count = re.subn(
        r'(?m)^(\[package\][^\[]*?^version\s*=\s*")[^"]+(")',
        rf"\g<1>{new_version}\g<2>",
        text,
        count=1,
        flags=re.DOTALL,
    )
    if count != 1:
        sys.exit("failed to update [package] version in Cargo.toml")
    return updated


def replace_cargo_lock(text: str, new_version: str) -> str:
    for pkg in WORKSPACE_CRATES:
        pattern = re.compile(
            rf'(\[\[package\]\]\r?\nname = "{re.escape(pkg)}"\r?\nversion = ")[^"]+(")'
        )
        text, count = pattern.subn(rf"\g<1>{new_version}\g<2>", text, count=1)
        if count != 1:
            sys.exit(f"failed to update {pkg} entry in Cargo.lock")
    return text


def replace_json_version(text: str, new_version: str, lockfile: bool = False) -> str:
    data = json.loads(text)
    data["version"] = new_version
    if lockfile and isinstance(data.get("packages"), dict) and "" in data["packages"]:
        data["packages"][""]["version"] = new_version
    return json.dumps(data, ensure_ascii=False, indent=2) + "\n"


def replace_mock_ts(text: str, new_version: str) -> str:
    text, c1 = re.subn(
        r'(appInfo:\s*\{\s*version:\s*")[^"]+(")',
        rf"\g<1>{new_version}\g<2>",
        text,
    )
    text, c2 = re.subn(
        r'(vendor:\s*"Islet )[^"]+(")',
        rf"\g<1>{new_version}\g<2>",
        text,
    )
    if c1 != 1 or c2 < 1:
        sys.exit(f"unexpected replacements in web/src/api/mock.ts ({c1}, {c2})")
    return text


def site_packages(tag: str) -> dict[str, str]:
    if not isinstance(tag, str) or not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError(f"expected a stable release tag, found {tag!r}")
    return {key: f"Islet-{tag[1:]}-{key}" for key in SITE_PACKAGES}


def site_schema(html: str) -> tuple[re.Match, dict]:
    matches = list(JSON_LD.finditer(html))
    if len(matches) != 1:
        raise ValueError("docs/index.html: expected one JSON-LD block")
    schema = json.loads(matches[0].group(1))
    if not isinstance(schema, dict) or schema.get("@type") != "SoftwareApplication":
        raise ValueError("docs/index.html: expected SoftwareApplication metadata")
    return matches[0], schema


def check_site(js: str, html: str) -> str:
    """Check the published snapshot offline. It may lag the development version."""
    match = re.fullmatch(r"const Release = (\{.*\});\s*", js, re.DOTALL)
    if not match:
        raise ValueError("docs/release.js: expected a Release snapshot")
    snapshot = json.loads(match.group(1))
    tag = snapshot.get("tag")
    expected = site_packages(tag)
    files = snapshot.get("files")
    if snapshot.get("repo") != SITE_REPO or not isinstance(files, dict) or files.keys() != expected.keys():
        raise ValueError("docs/release.js: unexpected repository or package list")
    for key, name in expected.items():
        file = files[key]
        if not isinstance(file, dict) or file.get("url") != f"{SITE_REPO}/releases/download/{tag}/{name}":
            raise ValueError(f"docs/release.js: wrong download URL for {name}")
        if not SHA256.fullmatch(str(file.get("digest"))):
            raise ValueError(f"docs/release.js: invalid SHA-256 for {name}")
        if not re.fullmatch(r"(?:[1-9][0-9]*\.[0-9]|0\.[1-9]) MB", str(file.get("size"))):
            raise ValueError(f"docs/release.js: invalid size for {name}")

    _, schema = site_schema(html)
    if schema.get("softwareVersion") != tag[1:] or schema.get("downloadUrl") != f"{SITE_REPO}/releases/tag/{tag}":
        raise ValueError(f"docs/index.html: softwareVersion and downloadUrl must match {tag}")
    return tag


def replace_install_doc(text: str, new_version: str, rel: str) -> str:
    text, count = ASSET_VERSION.subn(rf"\g<1>{new_version}\g<3>", text)
    if count < 2:
        sys.exit(f"unexpected replacements in {rel} ({count})")
    return text


def replace_bug_report(text: str, new_version: str) -> str:
    text, count = re.subn(
        r'(placeholder:\s*")\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(")',
        rf"\g<1>{new_version}\g<2>",
        text,
        count=1,
    )
    if count != 1:
        sys.exit("failed to update placeholder version in .github/ISSUE_TEMPLATE/bug_report.yml")
    return text


def check_versions() -> int:
    expected = read_cargo_version("Cargo.toml")
    mismatches: list[str] = []

    def expect(label: str, actual: str | None) -> None:
        if actual != expected:
            mismatches.append(f"{label}: expected {expected!r}, found {actual!r}")

    expect("src-tauri/Cargo.toml", read_cargo_version("src-tauri/Cargo.toml"))

    cargo_lock = read_text("Cargo.lock")
    for pkg in WORKSPACE_CRATES:
        m = re.search(rf'\[\[package\]\]\r?\nname = "{re.escape(pkg)}"\r?\nversion = "([^"]+)"', cargo_lock)
        expect(f"Cargo.lock ({pkg})", m.group(1) if m else None)

    for rel in ("package.json", "src-tauri/tauri.conf.json"):
        expect(rel, json.loads(read_text(rel)).get("version"))

    pkg_lock = json.loads(read_text("package-lock.json"))
    expect("package-lock.json (top)", pkg_lock.get("version"))
    expect("package-lock.json (root pkg)", pkg_lock.get("packages", {}).get("", {}).get("version"))

    mock_ts = read_text("web/src/api/mock.ts")
    m = re.search(r'appInfo:\s*\{\s*version:\s*"([^"]+)"', mock_ts)
    expect("web/src/api/mock.ts (appInfo)", m.group(1) if m else None)
    for i, m in enumerate(re.finditer(r'vendor:\s*"Islet ([^"]+)"', mock_ts), start=1):
        expect(f"web/src/api/mock.ts (vendor #{i})", m.group(1))

    try:
        published = check_site(read_text("docs/release.js"), read_text("docs/index.html"))
    except (ValueError, OSError) as exc:
        mismatches.append(f"website: {exc}")

    for rel in ("docs/INSTALL.md", "docs/INSTALL.en.md"):
        found = {m.group(2) for m in ASSET_VERSION.finditer(read_text(rel))}
        if found != {expected}:
            mismatches.append(f"{rel}: expected {{{expected!r}}}, found {sorted(found)}")

    bug_yml = read_text(".github/ISSUE_TEMPLATE/bug_report.yml")
    m = re.search(r'placeholder:\s*"(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)"', bug_yml)
    expect(".github/ISSUE_TEMPLATE/bug_report.yml", m.group(1) if m else None)

    if mismatches:
        print("Version mismatch detected:", file=sys.stderr)
        for item in mismatches:
            print(f"  - {item}", file=sys.stderr)
        return 1

    print(f"OK: launcher {expected}, website {published}")
    return 0


def sync_sizes(tag: str, dry_run: bool) -> int:
    """Replace the entire snapshot from one published release, never just sizes."""
    expected = site_packages(tag)
    raw = subprocess.check_output(
        ["gh", "api", "--hostname", "github.com", f"repos/{REPOSITORY}/releases/tags/{tag}"],
        cwd=ROOT, text=True,
    )
    release = json.loads(raw)
    url = f"{SITE_REPO}/releases/tag/{tag}"
    if (
        not isinstance(release, dict)
        or release.get("tag_name") != tag
        or release.get("html_url") != url
        or release.get("draft") is not False
        or release.get("prerelease") is not False
        or not release.get("published_at")
    ):
        raise ValueError(f"expected a published stable release at {url}")

    assets = {}
    for asset in release.get("assets") or []:
        if not isinstance(asset, dict) or not isinstance(asset.get("name"), str):
            raise ValueError(f"malformed asset in {tag}")
        name = asset["name"]
        if name.endswith((".AppImage", ".deb", ".exe", ".dmg")) and name not in expected.values():
            raise ValueError(f"unexpected package for {tag}: {name}")
        if name in assets:
            raise ValueError(f"duplicate release asset: {name}")
        assets[name] = asset

    # The verification instructions also link to this file.
    for name in (*expected.values(), "SHA256SUMS.txt"):
        asset = assets.get(name)
        if not asset or asset.get("state") != "uploaded":
            raise ValueError(f"missing or incomplete release asset: {name}")
        if asset.get("browser_download_url") != f"{SITE_REPO}/releases/download/{tag}/{name}":
            raise ValueError(f"unexpected download URL for {name}")

    files = {}
    for key, name in expected.items():
        asset = assets[name]
        size = asset.get("size")
        if type(size) is not int or size <= 0:
            raise ValueError(f"invalid byte count for {name}")
        files[key] = {
            "url": asset["browser_download_url"],
            "digest": asset.get("digest"),
            "size": f"{size / 1048576:.1f} MB",
        }
    snapshot = {"repo": SITE_REPO, "tag": tag, "files": files}
    js = "const Release = " + json.dumps(snapshot, indent=2) + ";\n"
    html = read_text("docs/index.html")
    match, schema = site_schema(html)
    schema.update(softwareVersion=tag[1:], downloadUrl=url)
    metadata = json.dumps(schema, ensure_ascii=False, indent=2).replace("\n", "\n  ")
    html = html[:match.start(1)] + "\n  " + metadata + "\n  " + html[match.end(1):]

    # Validate both outputs before touching either file.
    check_site(js, html)
    for path, content in (("docs/release.js", js), ("docs/index.html", html)):
        changed = write_text(path, content, dry_run)
        action = "already up to date" if not changed else ("would update" if dry_run else "updated")
        print(f"{path} ({tag}): {action}")
    return 0


def bump_version(new_version: str, release_date: str | None, dry_run: bool) -> int:
    if not SEMVER.match(new_version):
        sys.exit(f"invalid version {new_version!r}: expected X.Y.Z")
    if release_date and not ISO_DATE.match(release_date):
        sys.exit(f"invalid date {release_date!r}: expected YYYY-MM-DD")
    if release_date:
        print("warning: --date is deprecated and has no effect on the website", file=sys.stderr)

    updates = [
        ("Cargo.toml", lambda s: replace_cargo_toml(s, new_version)),
        ("src-tauri/Cargo.toml", lambda s: replace_cargo_toml(s, new_version)),
        ("Cargo.lock", lambda s: replace_cargo_lock(s, new_version)),
        ("package.json", lambda s: replace_json_version(s, new_version)),
        ("package-lock.json", lambda s: replace_json_version(s, new_version, lockfile=True)),
        ("src-tauri/tauri.conf.json", lambda s: replace_json_version(s, new_version)),
        ("web/src/api/mock.ts", lambda s: replace_mock_ts(s, new_version)),
        ("docs/INSTALL.md", lambda s: replace_install_doc(s, new_version, "docs/INSTALL.md")),
        ("docs/INSTALL.en.md", lambda s: replace_install_doc(s, new_version, "docs/INSTALL.en.md")),
        (".github/ISSUE_TEMPLATE/bug_report.yml", lambda s: replace_bug_report(s, new_version)),
    ]

    changed_files: list[str] = []
    for rel, transform in updates:
        updated = transform(read_text(rel))
        if write_text(rel, updated, dry_run):
            changed_files.append(rel)

    prefix = "Would update" if dry_run else "Updated"
    print(f"{prefix} {len(changed_files)} file(s) to {new_version}:")
    for rel in changed_files:
        print(f"  - {rel}")

    if not dry_run:
        return check_versions()
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("version", nargs="?", help="new semantic version (e.g. 0.5.7)")
    parser.add_argument("--check", action="store_true", help="verify launcher versions and the published website snapshot offline")
    parser.add_argument("--date", default=None, help="deprecated, retained for compatibility")
    parser.add_argument("--sync-sizes", nargs="?", const="", metavar="TAG", help="sync the website from a published stable release (default: v<Cargo.toml>)")
    parser.add_argument("--dry-run", action="store_true", help="report changes without writing files")
    args = parser.parse_args()

    if args.check:
        return check_versions()
    if args.sync_sizes is not None:
        tag = args.sync_sizes or f"v{read_cargo_version('Cargo.toml')}"
        try:
            return sync_sizes(tag, args.dry_run)
        except (ValueError, OSError, subprocess.CalledProcessError) as exc:
            sys.exit(f"website sync failed: {exc}")
    if args.version:
        return bump_version(args.version, args.date, args.dry_run)

    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
