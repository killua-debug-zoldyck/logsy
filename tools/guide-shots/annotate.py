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
# A side is "left", "top" or "right".
PAGES = {
    "index": [
        ("tour", (-40, -8, 1290, 768),
         [((4, 4, 384, 30), 1), ((4, 38, 672, 64), 2), ((4, 72, 214, 330), 3),
          ((224, 68, 1264, 476), 4), ((4, 496, 1272, 724), 5)], "window", "left"),
    ],
    "open-logs": [
        ("01-welcome", (266, 104, 790, 334), [((320, 271, 460, 295), 1)], "open-folder-button", "left"),
        ("02-folder", (396, 250, 884, 510),
         [((509, 337, 769, 361), 2), ((722, 464, 795, 489), 3)], "open-folder-dialog", "left"),
        ("03-opened", (-24, 30, 640, 330), [((8, 40, 366, 62), 3)], "open-folder-tabs", "left"),
        ("04-goto", (446, 262, 834, 500), [((493, 356, 787, 380), 4)], "go-to-line", "left"),
        ("05-line", (222, 64, 1110, 126), [((226, 67, 1106, 85), None)], "go-to-line-267", "left"),
    ],
    "follow-a-log": [
        ("f1-following", (0, 6, 520, 136), [((150, 39, 220, 63), 1)], "follow-following", "top"),
        ("f2-paused", (0, 6, 520, 136),
         [((229, 39, 316, 63), 2), ((150, 39, 218, 63), 3)], "follow-paused", "top"),
        ("f3-truncated", (-8, 32, 560, 222),
         [((8, 39, 160, 63), None), ((4, 73, 374, 96), None)], "follow-notice", "left"),
    ],
    "search": [
        ("s1-typed", (-24, 488, 720, 534), [((8, 499, 307, 523), 1)], "search-typed", "left"),
        ("s2-found", (-24, 462, 920, 722),
         [((581, 500, 680, 522), 2), ((525, 499, 577, 523), 3), ((8, 558, 1256, 718), None)],
         "search-found", "top"),
    ],
    "highlight-lines": [
        ("h1-rule", (200, 6, 720, 96), [((480, 40, 553, 62), 1)], "highlight-button", "top"),
        ("h1-rule", (246, 248, 1034, 512),
         [((291, 372, 548, 396), 2), ((671, 372, 869, 396), 3, "top"), ((898, 468, 945, 492), 4)],
         "highlight-rule", "left"),
        ("h2-applied", (222, 158, 1110, 466), [], "highlight-result", "left"),
    ],
    "bookmarks": [
        ("b4-noted", (190, 62, 1110, 142), [((220, 67, 268, 84), 1)], "bookmark-marked", "left"),
        ("b2-list", (-24, 500, 1000, 640), [((80, 533, 160, 557), 2), ((8, 590, 990, 630), None)],
         "bookmark-list", "top"),
        ("b3-note", (-24, 520, 1290, 676),
         [((8, 590, 1272, 667), 3, "left"), ((126, 562, 205, 586), 4, "right")], "bookmark-note", "top"),
        ("b4-noted", (0, 586, 1090, 632), [], "bookmark-noted", "left"),
    ],
    "export-evidence": [
        ("b4-noted", (-24, 552, 520, 640), [((8, 562, 125, 586), 2)], "export-button", "left"),
        ("b7-preview", (396, 120, 884, 640),
         [((480, 263, 750, 283), 3), ((666, 314, 826, 338), 4), ((480, 460, 540, 484), 5),
          ((422, 535, 858, 559), 6)], "export-dialog", "left"),
        ("b8-exported", (396, 200, 884, 560), [((480, 426, 850, 476), None)], "export-done", "left"),
    ],
    "workspaces": [
        ("w1-path", (396, 282, 884, 478), [((422, 370, 769, 394), 2), ((754, 433, 796, 457), 3)],
         "workspace-path", "left"),
        ("w2-saved", (-24, 30, 620, 100), [((30, 40, 200, 62), None), ((8, 74, 480, 96), None)],
         "workspace-saved", "left"),
        ("w3-review", (396, 252, 884, 508), [((422, 365, 844, 423), 2), ((765, 462, 857, 487), 3)],
         "workspace-review", "left"),
    ],
    "set-up-a-source": [
        ("u1-sidebar", (-24, 70, 232, 330), [((8, 100, 211, 172), 1)], "source-sidebar", "left"),
        ("u3-chosen", (820, 70, 1280, 580), [((849, 184, 1204, 241), 2), ((849, 541, 898, 565), 3)],
         "source-drawer", "left"),
        ("u4-applied", (0, 70, 232, 330), [], "source-applied", "left"),
    ],
    "own-profile": [
        ("p1-drawer", (836, 160, 1272, 250), [((1212, 195, 1257, 219), 1, "top")], "profile-copy", "left"),
        ("p6-ready", (186, 380, 1272, 536),
         [((272, 391, 350, 415), 2, "right"), ((228, 441, 1262, 495), 3), ((228, 500, 592, 524), 4)],
         "profile-field", "left"),
        ("p7-path", (186, 576, 850, 724), [((228, 691, 588, 715), 5), ((672, 691, 774, 715), None)],
         "profile-save", "left"),
        ("p8-applied", (0, 70, 232, 180), [], "profile-applied", "left"),
    ],
    "timeline": [
        ("t2-filtered", (186, 66, 1280, 306),
         [((318, 75, 476, 93), None), ((228, 243, 704, 263), 2), ((228, 272, 455, 297), 3),
          ((691, 151, 775, 175), 4, "top")], "timeline-filters", "left"),
        ("t3-marked", (186, 96, 1280, 306),
         [((222, 274, 1266, 293), 1), ((228, 101, 446, 125), 2)], "timeline-marked", "left"),
        ("t4-moment", (-24, 530, 700, 690), [((8, 632, 600, 670), None)], "timeline-moment", "left"),
    ],
    "events-chart": [
        ("e1-strip", (190, 70, 1280, 206), [((866, 110, 998, 155), 2)], "events-strip", "left"),
        ("e2-chosen", (186, 70, 1280, 256),
         [((228, 180, 1080, 198), 3), ((228, 206, 275, 230), 4)], "events-chosen", "left"),
        ("e4-expanded", (220, 70, 1280, 532), [], "events-expanded", "left"),
    ],
    "metrics-chart": [
        ("m5-filled", (200, 70, 1280, 306),
         [((276, 134, 446, 158), 2, "top"), ((454, 134, 976, 158), 3, "top"),
          ((984, 134, 1177, 158), 4, "top"), ((228, 270, 275, 294), 5)], "metrics-form", "left"),
        ("m6-chart", (220, 340, 1280, 690), [], "metrics-chart", "left"),
        ("m7-p95", (200, 340, 1280, 690), [((738, 584, 772, 608), 6, "top")], "metrics-p95", "left"),
    ],
    "keyboard": [
        ("k1-menubar", (-24, 0, 420, 40), [((8, 5, 44, 31), 1)], "keyboard-menubar", "left"),
        ("k2-help", (-24, -20, 500, 196),
         [((259, 5, 338, 31), 2, "top"), ((261, 36, 466, 154), 3), ((263, 160, 374, 182), None)],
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
        if side == "top":
            cx, cy = (x0 + x1) / 2, y0 - 17
        elif side == "right":
            cx, cy = x1 + 19, (y0 + y1) / 2
        else:
            cx, cy = x0 - 19, (y0 + y1) / 2
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), fill=RING)
        draw.text((cx, cy), str(number), fill=(18, 18, 18), font=FONT, anchor="mm")
    out = IMAGES / f"{name}.png"
    dimmed.crop(shift(crop)).save(out, optimize=True)
    print(out.relative_to(ROOT))


for page in sys.argv[1:] or PAGES:
    for spec in PAGES[page]:
        make(*spec)
