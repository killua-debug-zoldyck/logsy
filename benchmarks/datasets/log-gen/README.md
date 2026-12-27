# log-gen: synthetic log generator

Generates deterministic synthetic logs for Logsy tests and benchmarks. Large datasets are never committed: record the command line instead, and anyone can regenerate byte-identical files.

## Usage

```powershell
cargo run --release -p log-gen -- file target\datasets\app-1g.log --size 1G
cargo run --release -p log-gen -- rotation target\datasets\rotation --rotated-files 3 --size 10M
cargo run --release -p log-gen -- truncation target\datasets\truncation
cargo run --release -p log-gen -- replacement target\datasets\replacement
```

Run `log-gen` with no arguments for every option. Output paths must not exist; nothing is overwritten. The `file` command prints a summary of ground-truth counts (bytes, records, physical lines, malformed and out-of-order records, last timestamp) for tests and benchmarks to check against.

## Format

Generic timestamped text, matching the example in [How Logsy works: Parser profiles](../../../docs/how-it-works/parser-profiles.html):

```text
2026-01-01 00:00:00.000 INFO  [worker-5] CorrelationId=09bc585a244823f2 ProcessingTime=1062ms Payment authorised
```

Timestamps are UTC, written without a zone. Some messages contain non-ASCII text (`Zürich`, `東京`).

## What can be varied

| Option | Effect |
|---|---|
| `--size` | Generation stops at the first record boundary at or after the target, so files are slightly larger than the target. The size counts encoded bytes, including any byte order mark. |
| `--encoding` | UTF-8, UTF-8 with BOM, UTF-16 LE or BE (with BOM). The text is the same in every encoding. |
| `--line-ending` | LF, CRLF or a per-line mix. |
| `--start-unix-ms`, `--interval-ms` | Timestamps advance by a fixed interval, across midnight, month, year and leap-day boundaries. |
| `--multiline-per-mille` | `ERROR` records followed by a .NET-style stack trace of 3 to 9 lines. |
| `--long-line-per-mille`, `--long-line-bytes` | Records padded to a minimum line length. |
| `--malformed-per-mille` | Records with no timestamp, an impossible date (month 13), invalid encoding (a lone `0xFF` byte in UTF-8, an unpaired surrogate in UTF-16) or an embedded NUL. |
| `--out-of-order-per-mille`, `--out-of-order-max-ms` | Records whose timestamp is moved back by up to the maximum shift. |
| `--partial-final-record` | The last line has no terminator. |

Rates are per mille (0–1000), not floating point, so a configuration means the same thing on every machine.

## Scenarios

Each scenario writes `before/` and `after/` snapshots of a directory. All files form one continuous timeline, oldest first; the active file is `app.log`.

| Scenario | `before/` | `after/` |
|---|---|---|
| `rotation` | `app.log`, `app.log.1` … `app.log.(N-1)` | every file shifted up one suffix (`app.log` → `app.log.1`), plus a new `app.log` with later events |
| `truncation` | `app.log` | `app.log` emptied in place and regrown to about half its former size with later events |
| `replacement` | `app.log` | a different `app.log` of the same target size with later events |

These are static end states. A writer that appends, rotates and truncates while Logsy is reading is planned with the live-monitoring stress tests.

## Determinism

The same arguments produce the same bytes on any machine. The pseudo-random generator (SplitMix64), the order in which values are drawn and the word lists are all part of the output format: changing any of them changes every dataset and invalidates recorded benchmark baselines. The `output_is_stable_across_versions` test pins one output to catch accidental changes.

## Performance

Output is streamed one record at a time, so memory is bounded by the largest record, not the file size. One indicative measurement (release build, a single warm run on an AMD Ryzen 7 5800X with an Intel 660p NVMe SSD, Windows 11): `--size 1G` with default options wrote 1,073,741,856 bytes in 2.66 s with a peak working set of 5.1 MB. This is not a benchmark baseline.

## Limitations

- One format: generic timestamped text. Other formats (JSONL, Serilog, Log4j, IIS, Nginx) come with their parser profiles.
- Timestamps carry no zone or offset, and there is no DST behaviour; time-zone fixtures live with the parser tests.
- No live writer (see Scenarios).
