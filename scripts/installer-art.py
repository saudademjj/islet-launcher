#!/usr/bin/env python3
"""Generates pixel-art installer graphics sharing the palette and island art
from scripts/app-icon.py:

  - src-tauri/icons/dmg-background.png   (600x380, macOS DMG Finder backdrop)
  - src-tauri/windows/nsis-header.bmp    (150x57, 24-bit BMP for NSIS header)
  - src-tauri/windows/nsis-sidebar.bmp   (164x314, 24-bit BMP for NSIS wizard)

Usage:
    python3 scripts/installer-art.py
"""
import importlib.util
import os
import shutil
import sys
from pathlib import Path

try:
    from PIL import Image, ImageDraw
except ImportError:
    uv = shutil.which("uv")
    if uv and os.environ.get("_ISLET_ART_UV") != "1":
        env = dict(os.environ, _ISLET_ART_UV="1")
        os.execve(
            uv,
            [uv, "run", "--with", "pillow", "python3", str(Path(__file__).resolve()), *sys.argv[1:]],
            env,
        )
    raise

ROOT = Path(__file__).resolve().parent.parent
ICONS_DIR = ROOT / "src-tauri" / "icons"
WINDOWS_DIR = ROOT / "src-tauri" / "windows"


def load_app_icon():
    spec = importlib.util.spec_from_file_location("app_icon", ROOT / "scripts" / "app-icon.py")
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def hex_rgb(value: str) -> tuple[int, int, int]:
    return (int(value[1:3], 16), int(value[3:5], 16), int(value[5:7], 16))


def rgb(app_icon, key: str) -> tuple[int, int, int]:
    return app_icon.RGBA[key][:3]


def draw_pixel_slot(draw: ImageDraw.ImageDraw, cx: int, cy: int, size: int, stroke: tuple[int, int, int], fill: tuple[int, int, int]) -> None:
    x0, y0, x1, y1 = cx - size // 2, cy - size // 2, cx + size // 2, cy + size // 2
    draw.rectangle([x0 + 4, y0 + 2, x1 - 4, y1 - 2], fill=fill)
    draw.rectangle([x0 + 2, y0 + 4, x1 - 2, y1 - 4], fill=fill)
    for x in range(x0 + 6, x1 - 6, 10):
        ex = min(x + 6, x1 - 6)
        draw.rectangle([x, y0, ex, y0 + 1], fill=stroke)
        draw.rectangle([x, y1 - 1, ex, y1], fill=stroke)
    for y in range(y0 + 6, y1 - 6, 10):
        ey = min(y + 6, y1 - 6)
        draw.rectangle([x0, y, x0 + 1, ey], fill=stroke)
        draw.rectangle([x1 - 1, y, x1, ey], fill=stroke)


def draw_pixel_arrow(img: Image.Image, app_icon, cx: int, cy: int, unit: int = 4) -> None:
    pattern = [
        "........OO......",
        "........OAO.....",
        "........OAAO....",
        ".OOOOOOOOAAAO...",
        "OAAAAAAAAAAABO..",
        "OAAAAAAAAAAAABO.",
        "OAAAAAAAAAAABO..",
        ".OOOOOOOOAAAO...",
        "........OAAO....",
        "........OAO.....",
        "........OO......",
    ]
    colors = {"O": rgb(app_icon, "K"), "A": hex_rgb("#eef4e4"), "B": rgb(app_icon, "h")}
    shadow = hex_rgb("#5a6f57")
    ox = cx - (len(pattern[0]) * unit) // 2
    oy = cy - (len(pattern) * unit) // 2
    px = img.load()
    for dy_off, col_for in ((unit // 2, lambda _: shadow), (0, lambda ch: colors[ch])):
        for r, row in enumerate(pattern):
            for c, ch in enumerate(row):
                if ch != ".":
                    col = col_for(ch)
                    for dy in range(unit):
                        for dx in range(unit):
                            px[ox + c * unit + dx, oy + r * unit + dy + dy_off] = col


def make_dmg_background(app_icon) -> Image.Image:
    """600x380 Finder backdrop readable in both macOS Light and Dark modes."""
    w, h = 600, 380
    forest, grass, grass_dark = rgb(app_icon, "K"), rgb(app_icon, "g"), rgb(app_icon, "G")
    img = Image.new("RGB", (w, h), hex_rgb("#7c9178"))
    draw = ImageDraw.Draw(img)

    draw.rectangle([0, 0, w, 34], fill=forest)
    draw.rectangle([0, 28, w, 34], fill=hex_rgb("#1f3f28"))
    draw.rectangle([0, 34, w, 38], fill=grass)
    draw.rectangle([0, 38, w, 40], fill=grass_dark)
    draw.rectangle([0, h - 14, w, h - 10], fill=grass)
    draw.rectangle([0, h - 10, w, h], fill=forest)

    for sx, sy, key in (
        (28, 12, "o"), (84, 18, "O"), (168, 10, "O"), (260, 16, "o"),
        (344, 10, "O"), (440, 18, "O"), (518, 12, "o"), (566, 16, "O"),
    ):
        draw.rectangle([sx, sy, sx + 3, sy + 3], fill=rgb(app_icon, key))

    # Aligned with scripts/dmg-layout.py icon coordinates: (165, 185) and (435, 185).
    draw_pixel_slot(draw, 165, 185, 132, hex_rgb("#d6e2d0"), hex_rgb("#73876f"))
    draw_pixel_slot(draw, 435, 185, 132, hex_rgb("#d6e2d0"), hex_rgb("#73876f"))
    draw_pixel_arrow(img, app_icon, 300, 185, unit=4)
    return img


def make_nsis_header(app_icon) -> Image.Image:
    """150x57 24-bit BMP for the NSIS wizard header."""
    w, h = 150, 57
    img = Image.new("RGB", (w, h), (255, 255, 255))
    ImageDraw.Draw(img).rectangle([0, h - 2, w, h], fill=rgb(app_icon, "g"))
    badge = app_icon.render(app_icon.island_32(), 1, 32)
    rgba = img.convert("RGBA")
    rgba.alpha_composite(badge, dest=(w - 32 - 14, (h - 2 - 32) // 2))
    return rgba.convert("RGB")


def make_nsis_sidebar(app_icon) -> Image.Image:
    """164x314 24-bit BMP for NSIS Welcome/Finish pages on one pixel grid."""
    w, h, scale = 164, 314, 4
    ex, ey = (w - 32 * scale) // 2, 88

    img = Image.new("RGB", (w, h), rgb(app_icon, "K"))
    draw = ImageDraw.Draw(img)

    # Align horizon bands exactly with island_32() rows 16, 22, and 25.
    draw.rectangle([0, ey + 16 * scale, w, ey + 22 * scale], fill=rgb(app_icon, "k"))
    draw.rectangle([0, ey + 22 * scale, w, ey + 25 * scale], fill=rgb(app_icon, "b"))
    draw.rectangle([0, ey + 25 * scale, w, h - 18], fill=rgb(app_icon, "a"))

    for sx, sy, key in (
        (22, 24, "o"), (54, 42, "O"), (126, 28, "o"), (144, 58, "O"),
        (34, 70, "O"), (96, 18, "O"), (146, 114, "O"), (10, 124, "O"),
    ):
        draw.rectangle([sx, sy, sx + 3, sy + 3], fill=rgb(app_icon, key))

    px = img.load()
    for r, row in enumerate(app_icon.island_32()):
        for c, ch in enumerate(row):
            if ch is not None:
                col = rgb(app_icon, ch)
                for dy in range(scale):
                    for dx in range(scale):
                        px[ex + c * scale + dx, ey + r * scale + dy] = col

    for wx, wy, ww, key in (
        (22, 232, 36, "b"), (104, 236, 40, "b"), (46, 252, 48, "b"),
        (18, 268, 32, "b"), (92, 276, 52, "b"), (106, 224, 12, "R"),
        (6, 180, 12, "c"), (146, 180, 12, "c"),
    ):
        draw.rectangle([wx, wy, wx + ww, wy + 3], fill=rgb(app_icon, key))

    draw.rectangle([0, h - 18, w, h - 10], fill=rgb(app_icon, "g"))
    draw.rectangle([0, h - 10, w, h - 6], fill=rgb(app_icon, "G"))
    draw.rectangle([0, h - 6, w, h], fill=rgb(app_icon, "w"))
    draw.rectangle([w - 1, 0, w, h], fill=hex_rgb("#26472f"))
    return img


def main() -> int:
    app_icon = load_app_icon()
    ICONS_DIR.mkdir(parents=True, exist_ok=True)
    WINDOWS_DIR.mkdir(parents=True, exist_ok=True)

    outputs = [
        (ICONS_DIR / "dmg-background.png", make_dmg_background(app_icon), "PNG", {"optimize": True}),
        (WINDOWS_DIR / "nsis-header.bmp", make_nsis_header(app_icon), "BMP", {}),
        (WINDOWS_DIR / "nsis-sidebar.bmp", make_nsis_sidebar(app_icon), "BMP", {}),
    ]
    for path, image, fmt, opts in outputs:
        image.save(path, fmt, **opts)
        print(f"wrote {path.relative_to(ROOT)} ({image.size[0]}x{image.size[1]}, {path.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
