#!/usr/bin/env python3
"""Bump or verify the launcher version across every manifest, lockfile and doc.

Examples:
    python3 scripts/bump-version.py --check
    python3 scripts/bump-version.py 0.5.7
    python3 scripts/bump-version.py 0.5.7 --date 2026-12-20 --dry-run
    python3 scripts/bump-version.py --sync-sizes v0.5.6
"""
import argparse
import datetime as dt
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

SITE_PACKAGE_ASSETS = {
    "win-x64-setup": "Islet-{v}-x64-setup.exe",
    "win-x64-portable": "Islet-{v}-x64-portable.exe",
    "win-arm64-setup": "Islet-{v}-arm64-setup.exe",
    "win-arm64-portable": "Islet-{v}-arm64-portable.exe",
    "mac-arm64-dmg": "Islet-{v}-arm64.dmg",
    "mac-x64-dmg": "Islet-{v}-x86_64.dmg",
    "linux-x64-appimage": "Islet-{v}-x86_64.AppImage",
    "linux-x64-deb": "Islet-{v}-amd64.deb",
    "linux-arm64-appimage": "Islet-{v}-aarch64.AppImage",
    "linux-arm64-deb": "Islet-{v}-arm64.deb",
}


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


def replace_docs_index(text: str, new_version: str) -> str:
    text, c1 = re.subn(r'("softwareVersion":\s*")[^"]+(")', rf"\g<1>{new_version}\g<2>", text)
    text, c2 = re.subn(r'(data-version-tag>v)[^<]+(<)', rf"\g<1>{new_version}\g<2>", text)
    text, c3 = re.subn(r'(/releases/download/v)[^/]+(/)', rf"\g<1>{new_version}\g<2>", text)
    text, c4 = ASSET_VERSION.subn(rf"\g<1>{new_version}\g<3>", text)
    if min(c1, c2, c3, c4) < 1:
        sys.exit(f"unexpected replacements in docs/index.html ({c1}, {c2}, {c3}, {c4})")
    return text


def replace_site_js(text: str, new_version: str, release_date: str | None) -> str:
    text, c1 = re.subn(
        r'(static v)\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?( release fallback| fallback)',
        rf"\g<1>{new_version}\g<2>",
        text,
        flags=re.IGNORECASE,
    )
    text, c2 = re.subn(r'(with v)\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?( static fallback)', rf"\g<1>{new_version}\g<2>", text)
    text, c3 = re.subn(r'(tag:\s*"v)[^"]+(")', rf"\g<1>{new_version}\g<2>", text, count=1)
    text, c4 = re.subn(r'(version:\s*")[^"]+(")', rf"\g<1>{new_version}\g<2>", text, count=1)
    text, c5 = re.subn(r'(/releases/tag/v)[^`" \']+([`" \'])', rf"\g<1>{new_version}\g<2>", text)
    text, c6 = re.subn(r'(/releases/download/v)[^/]+(/)', rf"\g<1>{new_version}\g<2>", text)
    text, c7 = ASSET_VERSION.subn(rf"\g<1>{new_version}\g<3>", text)
    if release_date:
        text, cd = re.subn(r'(date:\s*")\d{4}-\d{2}-\d{2}(")', rf"\g<1>{release_date}\g<2>", text, count=1)
        if cd != 1:
            sys.exit("failed to update date in docs/site.js")
    if min(c1, c2, c3, c4, c5, c6, c7) < 1:
        sys.exit(f"unexpected replacements in docs/site.js ({c1}, {c2}, {c3}, {c4}, {c5}, {c6}, {c7})")
    return text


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

    index_html = read_text("docs/index.html")
    for label, pattern in (
        ("docs/index.html (softwareVersion)", r'"softwareVersion":\s*"([^"]+)"'),
        ("docs/index.html (data-version-tag)", r'data-version-tag>v([^<]+)<'),
        ("docs/index.html (download tag)", r'/releases/download/v([^/]+)/'),
    ):
        found = set(re.findall(pattern, index_html))
        if found != {expected}:
            mismatches.append(f"{label}: expected {{{expected!r}}}, found {sorted(found)}")
    found_assets = {m.group(2) for m in ASSET_VERSION.finditer(index_html)}
    if found_assets != {expected}:
        mismatches.append(f"docs/index.html (asset filename): expected {{{expected!r}}}, found {sorted(found_assets)}")

    site_js = read_text("docs/site.js")
    for label, pattern in (
        ("docs/site.js (tag)", r'tag:\s*"v([^"]+)"'),
        ("docs/site.js (version)", r'version:\s*"([^"]+)"'),
        ("docs/site.js (download tag)", r'/releases/download/v([^/]+)/'),
    ):
        found = set(re.findall(pattern, site_js))
        if found != {expected}:
            mismatches.append(f"{label}: expected {{{expected!r}}}, found {sorted(found)}")
    found_site_assets = {m.group(2) for m in ASSET_VERSION.finditer(site_js)}
    if found_site_assets != {expected}:
        mismatches.append(f"docs/site.js (asset filename): expected {{{expected!r}}}, found {sorted(found_site_assets)}")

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

    print(f"OK: all 12 versioned files match {expected}")
    return 0


def sync_sizes(tag: str, dry_run: bool) -> int:
    version = tag.removeprefix("v")
    raw = subprocess.check_output(
        ["gh", "release", "view", tag, "--json", "assets"],
        cwd=ROOT,
        text=True,
    )
    assets = {a["name"]: int(a["size"]) for a in json.loads(raw)["assets"]}
    site_js = read_text("docs/site.js")

    for pkg_key, template in SITE_PACKAGE_ASSETS.items():
        asset_name = template.format(v=version)
        if asset_name not in assets:
            sys.exit(f"missing asset {asset_name!r} in GitHub release {tag}")
        size = assets[asset_name]
        pattern = re.compile(
            rf'("{re.escape(pkg_key)}":\s*\{{\s*url:[^\n]*\n\s*size:\s*)\d+(,)'
        )
        site_js, count = pattern.subn(rf"\g<1>{size}\g<2>", site_js, count=1)
        if count != 1:
            sys.exit(f"failed to update size for {pkg_key} in docs/site.js")

    changed = write_text("docs/site.js", site_js, dry_run)
    action = "already up to date" if not changed else ("would update" if dry_run else "updated")
    print(f"docs/site.js package sizes ({tag}): {action}")
    return 0


def bump_version(new_version: str, release_date: str | None, dry_run: bool) -> int:
    if not SEMVER.match(new_version):
        sys.exit(f"invalid version {new_version!r}: expected X.Y.Z")
    if release_date and not ISO_DATE.match(release_date):
        sys.exit(f"invalid date {release_date!r}: expected YYYY-MM-DD")

    updates = [
        ("Cargo.toml", lambda s: replace_cargo_toml(s, new_version)),
        ("src-tauri/Cargo.toml", lambda s: replace_cargo_toml(s, new_version)),
        ("Cargo.lock", lambda s: replace_cargo_lock(s, new_version)),
        ("package.json", lambda s: replace_json_version(s, new_version)),
        ("package-lock.json", lambda s: replace_json_version(s, new_version, lockfile=True)),
        ("src-tauri/tauri.conf.json", lambda s: replace_json_version(s, new_version)),
        ("web/src/api/mock.ts", lambda s: replace_mock_ts(s, new_version)),
        ("docs/index.html", lambda s: replace_docs_index(s, new_version)),
        ("docs/site.js", lambda s: replace_site_js(s, new_version, release_date)),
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
    parser.add_argument("--check", action="store_true", help="verify all 12 versioned files match Cargo.toml")
    parser.add_argument("--date", default=None, help="release date YYYY-MM-DD for docs/site.js (default: today)")
    parser.add_argument("--sync-sizes", nargs="?", const="", metavar="TAG", help="sync docs/site.js package sizes from a GitHub release (default: v<Cargo.toml>)")
    parser.add_argument("--dry-run", action="store_true", help="report changes without writing files")
    args = parser.parse_args()

    if args.check:
        return check_versions()
    if args.sync_sizes is not None:
        tag = args.sync_sizes or f"v{read_cargo_version('Cargo.toml')}"
        return sync_sizes(tag, args.dry_run)
    if args.version:
        release_date = args.date or dt.date.today().isoformat()
        return bump_version(args.version, release_date, args.dry_run)

    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
