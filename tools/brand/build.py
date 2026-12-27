"""Rebuild Logsy's PNG, ICO and WiX files from the approved SVG artwork."""

from io import BytesIO
from pathlib import Path
import subprocess

from PIL import Image

BRAND = Path(__file__).resolve().parents[2] / "assets" / "brand"
PNG_SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)
ICO_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
RENDER = """
const { Resvg } = require('@resvg/resvg-js');
const source = require('node:fs').readFileSync(0);
const svg = new Resvg(source, {
    fitTo: { mode: 'width', value: Number(process.argv[1]) },
    font: { loadSystemFonts: false }
});
process.stdout.write(svg.render().asPng());
"""


def render(source, width, height):
    png = subprocess.run(
        ["node", "-e", RENDER, str(width)],
        cwd=Path(__file__).parent,
        input=source.encode("utf-8"),
        stdout=subprocess.PIPE,
        check=True,
    ).stdout
    with Image.open(BytesIO(png)) as image:
        if image.size != (width, height):
            raise ValueError(f"Expected {width} x {height}, got {image.size}")
        return image.convert("RGBA")


# WiX's dialogs draw black text in fixed places over these bitmaps: on the
# 493 x 312 dialog, to the right of a 164 px image panel; on the 493 x 58
# banner, from the left edge. The brand sits on a dark panel where WiX leaves
# room for an image, and the text falls on white.
DIALOG_PANEL = 164
BANNER_PANEL = 100


def installer_dialog():
    lockup = (BRAND / "wordmark/logsy-lockup.svg").read_text(encoding="utf-8")
    scale = 0.85
    x = (DIALOG_PANEL - 154 * scale) / 2
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="493" height="312">
      <rect width="493" height="312" fill="#FFFFFF"/>
      <rect width="{DIALOG_PANEL}" height="312" fill="#121212"/>
      <g transform="translate({x} 28) scale({scale})">{lockup}</g>
    </svg>"""
    return render(svg, 493, 312).convert("RGB")


def installer_banner():
    icon = (BRAND / "icon/logsy-40.svg").read_text(encoding="utf-8")
    left = 493 - BANNER_PANEL
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="493" height="58">
      <rect width="493" height="58" fill="#FFFFFF"/>
      <rect x="{left}" width="{BANNER_PANEL}" height="58" fill="#121212"/>
      <g transform="translate({left + (BANNER_PANEL - 40) / 2} 9)">{icon}</g>
    </svg>"""
    return render(svg, 493, 58).convert("RGB")


def main():
    icon = BRAND / "icon"
    frames = {}
    for size in sorted(set(PNG_SIZES + ICO_SIZES)):
        file = icon / (f"logsy-{size}.svg" if size < 64 else "logsy.svg")
        frames[size] = render(file.read_text(encoding="utf-8"), size, size)

    web = BRAND / "web"
    favicon = render((web / "favicon.svg").read_text(encoding="utf-8"), 32, 32)
    social = render((web / "social-preview.svg").read_text(encoding="utf-8"), 1280, 640)
    banner = installer_banner()
    dialog = installer_dialog()

    (icon / "png").mkdir(exist_ok=True)
    for size in PNG_SIZES:
        frames[size].save(icon / "png" / f"logsy-{size}.png")
    # Supply every optical drawing explicitly so Pillow never downsamples a frame.
    frames[256].save(
        icon / "logsy.ico",
        sizes=[(size, size) for size in ICO_SIZES],
        append_images=[frames[size] for size in ICO_SIZES if size != 256],
    )
    favicon.save(web / "favicon-32.png")
    social.convert("RGB").save(web / "social-preview.png")
    banner.save(BRAND / "installer/wix-banner.bmp")
    dialog.save(BRAND / "installer/wix-dialog.bmp")


if __name__ == "__main__":
    main()
