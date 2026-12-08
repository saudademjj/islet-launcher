#!/usr/bin/env python3
"""Writes a deterministic macOS Finder `.DS_Store` for a mounted DMG volume
without invoking Finder or Apple Events (immune to headless CI and macOS TCC
Automation prompts).

Usage:
    python3 scripts/dmg-layout.py /Volumes/Islet Islet.app

Needs `ds-store` and `mac-alias`; if missing and `uv` is installed on PATH,
automatically delegates to `uv run --with ds-store --with mac-alias`.
"""
import os
import shutil
import sys
from pathlib import Path

try:
    from ds_store import DSStore  # type: ignore
    from mac_alias import Alias  # type: ignore
except ImportError:
    uv = shutil.which("uv")
    if uv and os.environ.get("_ISLET_DMG_UV") != "1":
        env = dict(os.environ, _ISLET_DMG_UV="1")
        os.execve(
            uv,
            [
                uv,
                "run",
                "--with",
                "ds-store",
                "--with",
                "mac-alias",
                "python3",
                str(Path(__file__).resolve()),
                *sys.argv[1:],
            ],
            env,
        )
    print(
        "note: ds-store / mac-alias unavailable; skipping Finder .DS_Store layout",
        file=sys.stderr,
    )
    sys.exit(2)


def main() -> int:
    if len(sys.argv) < 3:
        print(f"usage: {sys.argv[0]} <mount_dir> <app_bundle_name>", file=sys.stderr)
        return 1

    mount = Path(sys.argv[1]).resolve()
    app_name = sys.argv[2]
    ds_store_path = mount / ".DS_Store"
    bg_path = mount / ".background" / "background.png"

    icvp: dict[str, object] = {
        "viewOptionsVersion": 1,
        "arrangeBy": "none",
        "gridSpacing": 100.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "iconSize": 104.0,
        "textSize": 13.0,
        "labelOnBottom": True,
        "showIconPreview": True,
        "showItemInfo": False,
    }
    if bg_path.is_file():
        icvp["backgroundType"] = 2
        icvp["backgroundImageAlias"] = Alias.for_file(str(bg_path)).to_bytes()
    else:
        icvp["backgroundType"] = 0

    bwsp = {
        "ContainerShowSidebar": False,
        "ShowPathbar": False,
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "SidebarWidth": 0,
        "WindowBounds": "{{200, 120}, {600, 380}}",
    }

    with DSStore.open(str(ds_store_path), "w+") as d:
        d["."]["vSrn"] = ("long", 1)
        d["."]["icvl"] = ("type", b"icnv")
        d["."]["bwsp"] = bwsp
        d["."]["icvp"] = icvp
        # Aligned with src-tauri/icons/dmg-background.png slots & arrow.
        d[app_name]["Iloc"] = (165, 185)
        d["Applications"]["Iloc"] = (435, 185)

    print(f"wrote Finder layout to {ds_store_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
