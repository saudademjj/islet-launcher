#!/usr/bin/env python3
"""Regenerate docs/THIRD-PARTY.md from Cargo metadata and package-lock.json.

Lists every normal Rust crate linked into the Windows, macOS, and Linux builds
plus every production frontend npm dependency, along with runtime-downloaded
and embedded resources.

    python3 scripts/third-party.py
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGETS = [
    ("Windows", "x86_64-pc-windows-msvc"),
    ("macOS", "aarch64-apple-darwin"),
    ("Linux", "x86_64-unknown-linux-gnu"),
]


def collect_rust_crates() -> list[tuple[str, str, str, str]]:
    by_pkg: dict[tuple[str, str], tuple[str, set[str]]] = {}
    for label, target in TARGETS:
        meta = json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
                cwd=ROOT,
            )
        )
        packages = {p["id"]: p for p in meta["packages"]}
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        workspace = set(meta["workspace_members"])
        seen, stack = set(), list(workspace)
        while stack:
            node = nodes[stack.pop()]
            for dep in node["deps"]:
                if any(kind["kind"] is None for kind in dep["dep_kinds"]) and dep["pkg"] not in seen:
                    seen.add(dep["pkg"])
                    stack.append(dep["pkg"])
        for pkg_id in seen - workspace:
            pkg = packages[pkg_id]
            key = (pkg["name"], pkg["version"])
            lic = (pkg.get("license") or "").strip() or "见源码仓库"
            if key not in by_pkg:
                by_pkg[key] = (lic, {label})
            else:
                by_pkg[key][1].add(label)

    all_labels = {label for label, _ in TARGETS}
    order = [label for label, _ in TARGETS]
    rows: list[tuple[str, str, str, str]] = []
    for (name, version), (lic, platforms) in sorted(by_pkg.items()):
        if platforms == all_labels:
            plat = "全平台"
        else:
            plat = " / ".join(p for p in order if p in platforms)
        rows.append((name, version, lic, plat))
    return rows


def collect_npm_packages() -> list[tuple[str, str, str]]:
    lock = json.loads((ROOT / "package-lock.json").read_text(encoding="utf-8"))
    seen: dict[tuple[str, str], str] = {}
    for pkg_path, info in lock.get("packages", {}).items():
        if not pkg_path or info.get("dev"):
            continue
        name = info.get("name") or pkg_path.split("node_modules/")[-1]
        version = str(info.get("version") or "").strip()
        lic = str(info.get("license") or "").strip()
        if lic.startswith("(") and lic.endswith(")"):
            lic = lic[1:-1].strip()
        seen[(name, version)] = lic or "见源码仓库"
    return [(name, version, lic) for (name, version), lic in sorted(seen.items())]


def main() -> None:
    rust_rows = collect_rust_crates()
    npm_rows = collect_npm_packages()
    lines = [
        "# 第三方组件与开源许可声明",
        "",
        "构建草岛（Islet）Windows、macOS、Linux 三端发行版时用到的第三方开源组件如下（含 Rust 编译期过程宏与打包进前端的生产级 npm 依赖），许可证信息来自各组件发布时的声明。",
        "完整许可证正文可在对应组件源码仓库（crates.io / npm）以及本发行包附带的 `licenses/` 目录或应用内「设置 → 关于 → 许可证」查看。",
        "",
        "NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT. 非 Minecraft 官方产品，未经 Mojang 或 Microsoft 批准，亦无关联；本启动器不包含任何游戏文件。",
        "",
        f"共 {len(rust_rows)} 个 Rust 组件、{len(npm_rows)} 个前端 npm 组件。此文件由 `python3 scripts/third-party.py` 生成。",
        "",
        "## Rust 组件（Windows / macOS / Linux）",
        "",
        "| 组件 | 版本 | 许可证 | 平台 |",
        "|---|---|---|---|",
    ]
    lines += [f"| {name} | {version} | {lic} | {plat} |" for name, version, lic, plat in rust_rows]
    lines += [
        "",
        "## 前端组件（npm 生产依赖）",
        "",
        "| 组件 | 版本 | 许可证 |",
        "|---|---|---|",
    ]
    lines += [f"| {name} | {version} | {lic} |" for name, version, lic in npm_rows]
    lines += [
        "",
        "## 运行时下载和内嵌的资源",
        "",
        "| 资源 | 许可证 | 说明 |",
        "|---|---|---|",
        "| [EasyTier](https://github.com/EasyTier/EasyTier) 2.6.4（easytier-core、easytier-cli） | LGPL-3.0 | 第一次联机时按平台下载到 `tools/easytier-2.6.4`（Windows 为 `tools/easytier-2.6.4-no-npcap`）并校验 SHA-256，以独立子进程在 `--no-tun` 模式下运行，不随安装包分发。macOS / Linux 使用上游官方发布包；Windows 使用由本仓库 `.github/workflows/easytier-windows.yml` 基于上游 v2.6.4 源码结合 `scripts/patch-easytier-no-npcap.py` 构建的无 Npcap（不含 `Packet.dll`）版本，完整 LGPL-3.0 许可证与补丁说明见 `easytier-v2.6.4` 发布页。用户可随时自行编译并替换同版本程序。 |",
        "| [Fusion Pixel](https://github.com/TakWolf/fusion-pixel-font) 12px 字体子集 | SIL OFL 1.1 | 内嵌在前端界面与官网中，仅含界面用到的字符，由 `scripts/subset-font.py` 生成；完整版权声明与 SIL OFL 1.1 正文见 `web/src/assets/fonts/OFL-fusion-pixel.txt`、`docs/assets/OFL-fusion-pixel.txt`、安装包 `licenses/OFL-fusion-pixel.txt` 及软件内「设置 → 关于 → 许可证」。 |",
        "| [Jersey 10](https://github.com/scfried/soft-type-jersey) | SIL OFL 1.1 | 官网标题字体，版权和许可全文见 `docs/assets/OFL-jersey10.txt`。 |",
        "| [DM Sans](https://github.com/googlefonts/dm-fonts) | SIL OFL 1.1 | 官网正文字体，版权和许可全文见 `docs/assets/OFL-dmsans.txt`。 |",
        "| [Eclipse Temurin](https://adoptium.net/) JRE | GPL-2.0 with Classpath Exception | 仅在本机缺少适配 Java 版本时按需从 Adoptium 官方接口下载，不随安装包分发。 |",
    ]
    (ROOT / "docs" / "THIRD-PARTY.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote docs/THIRD-PARTY.md ({len(rust_rows)} crates, {len(npm_rows)} npm packages)")


if __name__ == "__main__":
    main()
