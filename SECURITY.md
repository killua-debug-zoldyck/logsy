# Security policy

## Supported versions

Logsy has not been released. Only the `main` branch is maintained; there are no supported release versions yet.

## Reporting a vulnerability

Do not report a vulnerability in a public issue, pull request or discussion.

Report it privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability**. Only the maintainer sees the report until an advisory is published.

Include:

- the affected commit or branch;
- the component (for example file reading, decoding, search, parser profiles, archive handling);
- steps to reproduce, using a **synthetic** input file; the `log-gen` tool in `benchmarks/datasets/log-gen` can generate many malformed inputs;
- the impact you observed or expect (crash, hang, unbounded memory or disk use, a file opened for writing, network access).

Never attach production logs, credentials, tokens or customer information, even to a private report. If a real log is needed to reproduce the problem, describe its shape instead and reduce it to a synthetic example.

## Scope

Logsy reads log files that it does not control. Treat the following as security issues:

- malformed or hostile log content, file names or parser profiles that crash Logsy, hang it, or exhaust memory, disk or CPU beyond the configured limits;
- any write, rename, truncation or deletion of a source file that Logsy opened for investigation (sources are read-only);
- Logsy preventing a log writer from appending, rotating or deleting its file;
- path traversal or expansion limits bypassed when handling archives (once archive adapters exist);
- network access that the user did not explicitly request (Logsy is offline-first and has no telemetry);
- raw log content written to diagnostics, crash reports or logs of Logsy itself by default;
- `unsafe` code whose documented safety invariant does not hold.

The engineering rules behind these expectations are in the [engineering standards](docs/engineering-standards.md), §7, §8 and §12; the dependency inventory, unsafe policy and trust boundaries are in [How Logsy works: Security and privacy](docs/how-it-works/security.html).
