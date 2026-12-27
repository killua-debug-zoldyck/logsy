# Logsy · Confluence

Two grey streams converge on a continuous violet line. The line extends beyond the streams so it stays distinct in monochrome.

Open [review.html](review.html) offline to inspect the final artwork, switch to greyscale, compare sizes on the three backgrounds and see the glyphs in context. The page embeds a snapshot of the approved assets. The large exports expand below the size grid.

## Asset map

| Path | Use |
| --- | --- |
| `icon/logsy.svg` | Master on a 64 px grid for 64 px and larger exports |
| `icon/logsy-{16,20,24,32,40,48}.svg` | Individual optical drawings with a one-pixel outline and grid-aligned centre line |
| `icon/logsy.ico` | Windows icon with PNG frames at 16, 20, 24, 32, 40, 48, 64 and 256 px |
| `icon/png/logsy-*.png` | RGBA icons at 16, 24, 32, 48, 64, 128, 256, 512 and 1024 px |
| `icon/logsy-mono-{light,dark}.svg` | Single-colour streams on transparent backgrounds |
| `wordmark/logsy-wordmark.svg`, `wordmark/logsy-lockup.svg` | Outlined lowercase wordmark and horizontal icon pairing |
| `glyphs/*.svg` | 33 original 24 px interface symbols with 1.5 px strokes. Inline each SVG to inherit the surrounding `currentColor` |
| `installer/wix-banner.bmp`, `installer/wix-dialog.bmp` | Setup bitmaps in WiX's layout, 24-bit RGB: the dialog (493 × 312) has the lockup on a dark 164 px panel at the left, the banner (493 × 58) the icon on a dark 100 px panel at the right; WiX draws its black text on the white rest |
| `web/favicon.svg`, `web/favicon-32.png` | Guide icon using the 32 px drawing |
| `web/social-preview.svg`, `web/social-preview.png` | Outlined source and 1280 × 640 export: the lockup and tagline over a window with the three user-guide sample logs, their Events chart in 30 s buckets with the error spike of 10:18 to 10:22 UTC chosen (602 events, 259 errors, as in the README screenshot), and two gateway timeouts on the search match colour. The bars are counted from the sample logs, in the severity colours and fill patterns of DESIGN.md |
| `readme/banner.svg` | README header with the outlined lockup and tagline from the social preview. The streams converge into a single violet pulse on a dark background for both GitHub themes. |
| `readme/checkout.svg` | Illustration of the [sample logs](../../docs/user-guide/samples/) from 10:16 to 10:24 UTC. The bars count checkout 502s and gateway timeouts in separate 10-second buckets. The line connects worker queue depth samples. Update the chart and README line links if the logs change. |
| `readme/window-events.png` | README screenshot: the three user-guide sample logs with the suggested profiles applied, the Events chart taller and its error spike (10:18 to 10:22 UTC) selected, and a search for `gateway timeout`, captured without callouts |
| `readme/performance.svg` | README infographic of the 2026-12-26 resource profile (docs/how-it-works/performance.html, Resource profile) on the same dark card: four headline tiles and bar charts of search speed and peak memory, in the accent. Redraw it when those figures are measured again |
| [LICENSES.md](LICENSES.md) | Artwork and lettering credits |

## Where Logsy uses them

- `icon/logsy.ico` is compiled into `logsy.exe` (`crates/logsy-app/logsy.rc`), for Explorer, the Start menu and a pinned taskbar button.
- `icon/png/logsy-256.png` is the open window's icon (`crates/logsy-app/src/ui/app_icon.rs`).
- A rebuilt icon reaches the program at its next build; the tests in `app_icon.rs` and `tests/ui/executable.rs` check both.
- `icon/logsy.ico` is also the Add or Remove Programs icon, and the two installer bitmaps are the MSI's setup screens (`tools/package/logsy.wxs`); `build-package.ps1` fails if the MSI lacks them.
- The glyphs and the web files are not used by the program or the installer yet.
- The `readme/` files are used only by the repository README. Take the screenshot again when the window changes, and redraw the infographic when its figures change.

## Neutral violet

The tile is `#121212`. The centre line and wordmark stop use `#B09CFF`, the streams use `#A6A6A8` and the wordmark uses `#E6E6E6`. The `#929292` outline stays one pixel wide through 64 px, then scales with the master. It separates the tile from Logsy and the taskbar. On light Explorer backgrounds the dark tile provides the stronger edge.

The log sample uses sidebar `#171718`, surface `#1B1B1C`, decorative divider `#2F2F31`, muted numbers `#929292` and selection `#3A3160`. The taskbar `#202020` and Explorer `#F3F3F3` backgrounds are for review.

## Rebuild the rasters

Run from the repository root with Python, Pillow, Node.js and an existing installation of `@resvg/resvg-js`. This build used Pillow 13.0.0 and resvg-js 2.6.2. The SVG sources include all lettering as paths.

If Node already resolves the renderer, run `python tools/brand/build.py`. On the original Windows workstation the renderer is in LearnHarness. To use that installation in PowerShell, run the following in a new session.

```powershell
$env:NODE_PATH = "$env:USERPROFILE/AppData/Local/Programs/learnharness/resources/server/standalone/node_modules"
python tools/brand/build.py
```

On another machine, set `NODE_PATH` to the directory containing the installed `@resvg` folder. The script renders each icon size directly from its SVG, assembles the ICO with Pillow, places the lockup and the icon on the installer canvases and renders both web SVGs. It writes the nine icon PNGs, ICO, two BMPs and two web PNGs. The standalone review snapshot is maintained separately.
