"""Crop the pictures that shoot.ps1 took and ring the controls each step uses.

The style is the user guide's: a tight crop, the rest of the window dimmed,
each control ringed in yellow and numbered as the step that uses it.

    python tools/guide-shots/annotate.py            every page
    python tools/guide-shots/annotate.py search     one page

Coordinates are in the 1280 x 760 window that the scripts set; a crop may
reach past its edge, which is filled with the window's background.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageEnhance, ImageFont

ROOT = Path(__file__).resolve().parents[2]
SHOTS = ROOT / "target" / "guide-shots" / "out"
IMAGES = ROOT / "docs" / "user-guide" / "images"
RING = (255, 214, 10)
FONT = ImageFont.truetype(r"C:\Windows\Fonts\segoeuib.ttf", 15)
PAD = 32

# Page: [(picture taken, crop, [(ring, number or None[, side])], file, badge side)].
PAGES = {
    "open-logs": [
        ("01-welcome", (206, 36, 700, 176), [((240, 123, 380, 147), 1)], "open-folder-button", "left"),
        ("02-folder", (374, 200, 888, 560),
         [((409, 285, 871, 310), 2), ((741, 518, 813, 545), 3)], "open-folder-dialog", "left"),
        ("03-opened", (-24, 30, 640, 330), [((8, 38, 352, 63), 3)], "open-folder-tabs", "left"),
        ("04-goto", (446, 300, 818, 462), [((479, 388, 801, 414), 4)], "go-to-line", "left"),
        ("05-line", (222, 64, 916, 126), [((226, 67, 911, 85), None)], "go-to-line-267", "left"),
    ],
    "follow-a-log": [
        ("f1-following", (0, 6, 520, 136), [((131, 39, 202, 63), 1)], "follow-following", "top"),
        ("f2-paused", (0, 6, 520, 136),
         [((188, 39, 278, 63), 2), ((131, 39, 184, 63), 3)], "follow-paused", "top"),
        ("f3-truncated", (-8, 32, 560, 222),
         [((8, 39, 160, 63), None), ((4, 73, 374, 96), None)], "follow-notice", "left"),
    ],
    "search": [
        ("s1-typed", (-24, 656, 720, 702), [((8, 667, 307, 691), 1)], "search-typed", "left"),
        ("s2-found", (-24, 462, 920, 722),
         [((599, 500, 690, 522), 2), ((485, 499, 598, 523), 3), ((8, 558, 1256, 718), None)],
         "search-found", "top"),
    ],
    "highlight-lines": [
        ("h1-rule", (0, 6, 520, 96), [((188, 40, 263, 62), 1)], "highlight-button", "top"),
        ("h1-rule", (230, 240, 1044, 506),
         [((275, 347, 573, 371), 2), ((813, 347, 986, 371), 3, "top"), ((912, 468, 962, 492), 4)],
         "highlight-rule", "left"),
        ("h2-applied", (222, 158, 1110, 466), [], "highlight-result", "left"),
    ],
    "bookmarks": [
        ("b4-noted", (190, 62, 1110, 142), [((220, 67, 268, 84), 1)], "bookmark-marked", "left"),
        ("b2-list", (-24, 508, 1000, 640), [((76, 534, 156, 557), 2), ((8, 590, 990, 630), None)],
         "bookmark-list", "top"),
        ("b3-note", (-24, 536, 760, 672),
         [((8, 591, 750, 666), 3, "left"), ((118, 562, 197, 587), 4)], "bookmark-note", "top"),
        ("b4-noted", (0, 586, 1090, 632), [], "bookmark-noted", "left"),
    ],
    "export-evidence": [
        ("b4-noted", (-24, 552, 520, 640), [((8, 562, 125, 586), 2)], "export-button", "left"),
        ("b7-preview", (380, 170, 884, 596),
         [((410, 269, 680, 289), 3), ((588, 316, 748, 340), 4), ((410, 462, 470, 486), 5),
          ((410, 533, 826, 557), 6)], "export-dialog", "left"),
        ("b8-exported", (398, 254, 884, 512), [((408, 425, 810, 478), None)], "export-done", "left"),
    ],
    "workspaces": [
        ("w1-path", (-24, 6, 620, 96), [((132, 64, 492, 88), 2), ((497, 64, 546, 88), 3)],
         "workspace-path", "top"),
        ("w2-saved", (-24, 30, 620, 100), [((40, 40, 200, 62), None), ((8, 74, 478, 96), None)],
         "workspace-saved", "left"),
        ("w3-review", (380, 306, 884, 460), [((410, 397, 856, 418), 2), ((777, 426, 869, 451), 3)],
         "workspace-review", "left"),
    ],
    "set-up-a-source": [
        ("u1-sidebar", (-24, 70, 232, 330), [((8, 100, 211, 172), 1)], "source-sidebar", "left"),
        ("u3-chosen", (820, 70, 1280, 644), [((849, 366, 1198, 423), 2), ((849, 610, 897, 634), 3)],
         "source-drawer", "left"),
        ("u4-applied", (0, 70, 232, 330), [], "source-applied", "left"),
    ],
    "own-profile": [
        ("p1-drawer", (840, 356, 1264, 432), [((1202, 378, 1248, 401), 1)], "profile-copy", "left"),
        ("p6-ready", (200, 380, 1270, 590),
         [((226, 387, 343, 411), 2), ((226, 437, 1262, 491), 3), ((226, 496, 576, 520), 4)],
         "profile-field", "left"),
        ("p7-path", (200, 576, 800, 722), [((228, 690, 588, 715), 5), ((666, 690, 760, 715), None)],
         "profile-save", "left"),
        ("p8-applied", (0, 70, 232, 180), [], "profile-applied", "left"),
    ],
    "timeline": [
        ("t2-filtered", (200, 66, 1280, 352),
         [((226, 74, 472, 94), None), ((226, 181, 714, 201), 2), ((228, 207, 398, 231), 3),
          ((1023, 207, 1107, 231), 4)], "timeline-filters", "left"),
        ("t4-moment", (200, 96, 1280, 300),
         [((222, 277, 1266, 296), 1), ((228, 101, 446, 125), 2)], "timeline-marked", "left"),
        ("t4-moment", (-24, 534, 700, 676), [((8, 630, 620, 672), None)], "timeline-moment", "left"),
    ],
    "events-chart": [
        ("e1-strip", (200, 70, 1280, 222), [((866, 126, 1006, 174), 2)], "events-strip", "left"),
        ("e2-chosen", (200, 70, 1280, 254),
         [((228, 199, 1098, 218), 3), ((228, 226, 277, 249), 4)], "events-chosen", "left"),
        ("e4-expanded", (220, 70, 1280, 504), [], "events-expanded", "left"),
    ],
    "metrics-chart": [
        ("m5-filled", (200, 70, 1280, 218),
         [((282, 101, 452, 125), 2, "top"), ((456, 101, 968, 125), 3, "top"), ((975, 101, 1188, 125), 4, "top"),
          ((576, 187, 623, 211), 5)], "metrics-form", "left"),
        ("m6-chart", (220, 264, 1280, 632), [], "metrics-chart", "left"),
        ("m7-p95", (200, 264, 1280, 660), [((692, 584, 730, 608), 6)], "metrics-p95", "left"),
    ],
    "keyboard": [
        ("k1-menubar", (-24, 0, 420, 40), [((7, 5, 33, 31), 1)], "keyboard-menubar", "left"),
        ("k2-help", (-24, -20, 440, 186),
         [((199, 5, 268, 31), 2, "top"), ((201, 35, 406, 145), 3), ((203, 147, 316, 172), None)],
         "keyboard-menu", "left"),
    ],
}


def make(taken, crop, rings, name, badge):
    raw = Image.open(SHOTS / f"{taken}.bmp").convert("RGB")
    # Pad with the window's own background, so that a badge beside a control
    # at the window's edge is not cut off.
    image = Image.new("RGB", (raw.width + 2 * PAD, raw.height + 2 * PAD),
                      raw.getpixel((raw.width - 2, raw.height // 2)))
    image.paste(raw, (PAD, PAD))
    shift = lambda box: tuple(value + PAD for value in box)
    # A ring may name its own badge side as a third item.
    rings = [(shift(ring[0]), ring[1], ring[2] if len(ring) > 2 else badge) for ring in rings]
    # A picture of a result, with no rings, is shown as it is.
    dimmed = ImageEnhance.Brightness(image).enhance(0.45) if rings else image.copy()
    for box, _, _ in rings:
        dimmed.paste(image.crop(box), box[:2])
    draw = ImageDraw.Draw(dimmed)
    for (x0, y0, x1, y1), number, side in rings:
        draw.rounded_rectangle((x0 - 3, y0 - 3, x1 + 3, y1 + 3), radius=5, outline=RING, width=3)
        if number is None:
            continue
        r = 11
        cx, cy = ((x0 + x1) / 2, y0 - 17) if side == "top" else (x0 - 19, (y0 + y1) / 2)
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=RING)
        draw.text((cx, cy), str(number), fill=(18, 18, 18), font=FONT, anchor="mm")
    out = IMAGES / f"{name}.png"
    dimmed.crop(shift(crop)).save(out, optimize=True)
    print(out.relative_to(ROOT))


for page in sys.argv[1:] or PAGES:
    for spec in PAGES[page]:
        make(*spec)
