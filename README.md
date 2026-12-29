<p align="center">
  <img src="assets/brand/readme/banner.svg" width="100%" alt="Logsy. Less noise. More signal.">
</p>

<p align="center">
  <strong>Offline log viewer for Windows</strong><br>
  Search large logs, align services on one timeline and trace spikes back to individual lines.
</p>

<p align="center">
  <a href="#four-minutes-at-checkout">Incident</a> &nbsp;·&nbsp;
  <a href="#keyboard-shortcuts">Shortcuts</a> &nbsp;·&nbsp;
  <a href="#performance">Performance</a> &nbsp;·&nbsp;
  <a href="https://killua-debug-zoldyck.github.io/logsy/user-guide/">User guide</a>
</p>

<p align="center">
  <a href="assets/brand/readme/window-events.png"><img src="assets/brand/readme/window-events.png" width="100%" alt="Logsy with three sample logs open. The Events chart selects 602 events, including 259 errors. Below it, the first of 231 gateway timeouts is highlighted in payments.log."></a>
</p>

**Logsy reads files in place.** Its Rust engine uses a sparse index to navigate large logs without loading them in full. It follows live files through rotation and truncation, opens sources read-only and [never uploads logs or sends telemetry](https://killua-debug-zoldyck.github.io/logsy/how-it-works/security.html#offline).

## Four minutes at checkout

In the [sample shop logs](docs/user-guide/samples/), **259 errors** appear between **10:18 and 10:22 UTC**. The API returns [28 HTTP 502s at checkout](docs/user-guide/samples/shop-api.log#L1125) while the payment service reports [231 gateway timeouts](docs/user-guide/samples/payments.log#L267).

![The top two rows count checkout 502s and gateway timeouts in ten-second intervals. Both stop at 10:22. The worker queue grows from 6 to 318 jobs and drains slowly.](assets/brand/readme/checkout.svg)

**The errors stop before the queue clears.** At 10:22 the worker reports [318 queued jobs](docs/user-guide/samples/worker.log#L213). A second later, checkout [returns `200` in 40 ms](docs/user-guide/samples/shop-api.log#L1384). Almost two minutes later, [248 jobs remain](docs/user-guide/samples/worker.log#L232).

Select the spike in **Events** and choose **Show this time in the timeline**. Highlight a failed payment with the arrow keys, then use **Same moment** to jump to the nearest entry in each of the other logs.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| <kbd>Ctrl</kbd> <kbd>O</kbd> | **Open file…**, or <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd> for a whole folder. Type the path or use **Browse…**. |
| <kbd>Ctrl</kbd> <kbd>F</kbd> | **Find…** text or a regex. <kbd>F3</kbd> goes to the next match, <kbd>Shift</kbd> <kbd>F3</kbd> to the one before. |
| <kbd>Ctrl</kbd> <kbd>G</kbd> | **Go to…** a line or a byte offset. |
| <kbd>Ctrl</kbd> <kbd>E</kbd> | Show the **Events chart**: counts by level over time. <kbd>Enter</kbd> lists the chosen buckets' records under **Chart records**. |
| <kbd>Ctrl</kbd> <kbd>T</kbd> | Merge the open files in UTC order on the **Timeline**. |
| <kbd>Ctrl</kbd> <kbd>M</kbd> | **Same moment in other files**: show the marked event's time in every other log. |
| <kbd>Ctrl</kbd> <kbd>L</kbd> | Chart a number in each event, such as queue depth or p95 response time, on the **Metrics chart**. |
| <kbd>Ctrl</kbd> <kbd>F2</kbd> | Set or remove a bookmark. <kbd>Ctrl</kbd> <kbd>B</kbd> shows the **Bookmark list** with its notes. |
| <kbd>F1</kbd> | Open the **User guide**. **Help ▸ Keyboard shortcuts** lists every key, grouped by menu. |

Save the investigation in a `.logsy` workspace with <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>S</kbd>. To share a smaller excerpt, export bookmarked records and preview what your redaction rules will replace.

## Performance

On a **1 GiB log** with 6.4 million lines, the search engine found 3,366,786 matches for `INFO` in **205 ms**. The desktop app finished the same search **311 ms** after pressing Enter. With the file open, its idle working set was **98 MiB**.

<details>
<summary><strong>Search throughput, startup time and memory use</strong></summary>

![Benchmark breakdown for a 1 GiB log. Literal INFO search reached 4.9 GiB/s, the first frame appeared in 0.42 seconds and the desktop app peaked at 155 MiB while searching.](assets/brand/readme/performance.svg)

</details>

These are medians of three warm-cache runs on one Windows 11 machine with a Ryzen 7 5800X and an NVMe SSD. [See the benchmark method and full results.](https://killua-debug-zoldyck.github.io/logsy/how-it-works/performance.html#method)

## Project

The [user guide](https://killua-debug-zoldyck.github.io/logsy/user-guide/) opens offline with <kbd>F1</kbd>. It covers custom parser profiles, highlight rules and evidence export.

[Architecture](https://killua-debug-zoldyck.github.io/logsy/how-it-works/architecture.html) · [Design system](DESIGN.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

<a name="install"></a>
<details>
<summary><strong>Windows packaging and removal</strong></summary>

Download both Windows x64 packages from [Releases](https://github.com/killua-debug-zoldyck/logsy/releases), or build them with the [packaging script](CONTRIBUTING.md#packaging). Neither requires administrator rights. Both are unsigned for now, so SmartScreen may warn; the [code signing policy](docs/code-signing-policy.md) says how they will be signed.

- **Portable ZIP** — Extract the archive and run `logsy.exe`. Logsy writes nothing to that folder. Delete it to remove the app.
- **Per-user MSI** — Installs to `%LOCALAPPDATA%\Programs\Logsy` and adds a Start menu shortcut. It leaves file associations, PATH and startup settings alone. Remove it in Settings → Apps → Installed apps.

Settings in `%APPDATA%\Logsy` and recent files in `%LOCALAPPDATA%\Logsy` survive removal. Delete those folders to clear them too.

</details>

---

<p align="center">
  <strong>Support Logsy</strong><br>
  <a href="https://github.com/sponsors/killua-debug-zoldyck">GitHub Sponsors</a> &nbsp;·&nbsp;
  <a href="https://ko-fi.com/killuadebugzoldyck">Ko-fi</a> &nbsp;·&nbsp;
  <a href="https://buymeacoffee.com/killuadebugzoldyck">Buy Me a Coffee</a>
</p>

<p align="center">
  <a href="LICENSE">MIT licence</a> &nbsp;·&nbsp; <a href="THIRD-PARTY-NOTICES.txt">Third-party notices</a>
</p>
