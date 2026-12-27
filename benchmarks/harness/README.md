# logsy-bench: engine benchmark harness

Measures Logsy's engine crates on datasets made by [`log-gen`](../datasets/log-gen/README.md). It is opt-in: `cargo test` and CI run only its tests, which check that each workload does the work it reports, never how fast. Results are **indicative for the one machine they ran on**; the recorded ones are in [How Logsy works: Performance](../../docs/how-it-works/performance.html#method).

## Run the engine baseline

```powershell
pwsh benchmarks\scenarios\run-engine-baseline.ps1
pwsh benchmarks\scenarios\run-engine-baseline.ps1 -Size 10G -Runs 3
```

The script checks free disk space (twice the dataset), builds in release mode, records the hardware, generates a 1 GiB dataset in a new folder under `target\`, runs every workload, writes the results to `target\bench-results\` and deletes the dataset. Close other programs first. It records the name of the active power plan: check the file before sharing it.

## Run one workload

```powershell
cargo run --release --locked -p log-gen -- file target\app-1g.log --size 1G
cargo run --release --locked -p logsy-bench -- index target\app-1g.log --interval 2048
cargo run --release --locked -p logsy-bench -- goto target\app-1g.log --cache cold
cargo run --release --locked -p logsy-bench -- search target\app-1g.log --regex "ProcessingTime=\d{4}ms"
```

Run `logsy-bench` with no arguments for every option. Each report lists its parameters and ground truth, then the minimum, median, 95th percentile (nearest rank) and maximum of each metric.

| Workload | Measures |
|---|---|
| `index` | Opening a file (encoding detection included), building its whole line index, and the index's heap size |
| `goto` | Finding a line's byte span, for lines spread over the file; one value per lookup |
| `search` | Compiling a query and searching the whole file in parallel segments on every thread (`--segment-len` sets their length; the report gives it and the logical processors); `--keep` also stores results as a view would |
| `aggregate` | Adding synthetic samples to time buckets with quantile sketches, making the samples included |
| `merge` | Merging synthetic events of several sources into one timeline |
| `external` | The wall time of another program |

## Cache state

- **warm** (default): the file is read once, untimed, before each run.
- **cold** (best effort): the file is opened once with `FILE_FLAG_NO_BUFFERING` before each run, which makes NTFS drop its cached pages when no other handle is open. Windows does not document this as a guarantee, and caches inside the drive are not cleared, so compare with the warm figures. For a certain cold start, restart the computer and use `--runs 1`.

## Peak working set

Reading it inside the process would need `unsafe` code. Instead `--hold` makes `logsy-bench` wait after its report, and the script reads the high-water mark Windows keeps for the process. It covers all runs of that process, the 1 MiB buffer that warms the cache included.

## Other programs

The harness never downloads or installs anything. Point it at a program you have installed, after `--`, on the same dataset:

```powershell
cargo run --release --locked -p logsy-bench -- external --file target\app-1g.log --runs 5 -- findstr /C:"no such text" target\app-1g.log
```

`--file` names the dataset, so each run starts from the chosen cache state. The wall time includes starting the program, and its output is discarded; exit codes are reported because search tools use them for "no match". This suits only programs that exit by themselves: one that opens a window has to be measured by hand. Compare it with the `search_ms` of a `logsy-bench search` run plus process start, or run `logsy-bench` itself through `external`. No figures for BareTail, BareGrep, klogg or Chipmunk have been recorded yet.

## Limitations

- No UI workload: there is no UI yet.
- Only fixed-format UTF-8 text with default options in the script; `log-gen`'s other options can be measured by hand.
- `aggregate` and `merge` use synthetic data in memory, not a file.
- Windows only, like Logsy.
