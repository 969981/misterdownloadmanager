"""Builds every app icon size from art/Mister Download Manager.png (made with ChatGPT).

- 48 px and up: the full artwork (globe, hat, moustache, arrow and pixel trail).
- 16-32 px: a tighter crop on the globe, hat and moustache; the fine trail and thin arrow
  tail turn to noise at small sizes.
- The source's solid areas are ~1 % transparent (alpha 252-253); they are made opaque so
  the taskbar never shows through.

Writes the original desktop assets and builds browser extension icons from the workspace logo.
Run from the repository root: python -I tools/icon/build_icon.py
"""

from base64 import b64encode
from pathlib import Path
import re

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "art" / "Mister Download Manager.png"
APP = ROOT / "crates" / "app" / "assets" / "icons" / "app"
EXT = ROOT / "extension" / "icons"
VIDEO = EXT.parent / "video.js"
SIZES = [16, 20, 24, 32, 48, 64, 128, 256]
# The globe + hat + moustache, in source pixels (left, top, right, bottom).
TIGHT = (330, 60, 1160, 1110)


def opaque(im: Image.Image) -> Image.Image:
    r, g, b, a = im.split()
    return Image.merge("RGBA", (r, g, b, a.point(lambda v: 255 if v >= 240 else v)))


def square(im: Image.Image, box, pad: float) -> Image.Image:
    c = im.crop(box)
    w, h = c.size
    s = int(max(w, h) * (1 + 2 * pad))
    out = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    out.paste(c, ((s - w) // 2, (s - h) // 2), c)
    return out


def build_extension_icons() -> None:
    with Image.open(APP / "workspace.png") as workspace:
        source = workspace.convert("RGBA")
        for size in (16, 32, 48, 128):
            source.resize((size, size), Image.Resampling.LANCZOS).save(EXT / f"icon-{size}.png")
    logo = b64encode((EXT / "icon-48.png").read_bytes()).decode("ascii")
    lines = [f'    "{logo[i:i + 120]}",' for i in range(0, len(logo), 120)]
    prefix = '  const LOGO = "data:image/png;base64," + ['
    suffix = '  ].join("");'
    replacement = "\n".join([prefix, *lines, suffix])
    pattern = re.escape(prefix) + r'\n(?:    "[A-Za-z0-9+/=]+",\n)+' + re.escape(suffix)
    updated, count = re.subn(pattern, replacement, VIDEO.read_text(encoding="utf-8"))
    if count != 1:
        raise ValueError("expected one embedded video logo")
    VIDEO.write_text(updated, encoding="utf-8", newline="\n")


def main() -> None:
    src = opaque(Image.open(SRC).convert("RGBA"))
    bbox = src.split()[3].point(lambda v: 255 if v > 16 else 0).getbbox()
    full = square(src, bbox, 0.02)
    tight = square(src, TIGHT, 0.0)
    icons = {}
    for size in SIZES:
        base = tight if size <= 32 else full
        icons[size] = base.resize((size, size), Image.LANCZOS)
        icons[size].save(APP / f"mdm-{size}.png")
    big = icons[256]
    big.save(
        APP / "mdm.ico",
        sizes=[(s, s) for s in SIZES],
        append_images=[icons[s] for s in SIZES if s != 256],
    )
    build_extension_icons()
    print("wrote", ", ".join(str(s) for s in SIZES), "+ mdm.ico + extension icons")


if __name__ == "__main__":
    main()
