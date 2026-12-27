<!-- Rules: docs/engineering-standards.md. Conventions: CONTRIBUTING.md. Never paste production logs, credentials or customer information. -->

Closes # (if there is an issue)

## Summary

What changed and why.

## Acceptance criteria

| Criterion (verbatim from the issue) | How it is met |
|---|---|
| | |

## Tests

Tests added or changed, and confirmation they were written first and seen failing where applicable. Name any test that could not be run and why.

## Quality gates

Mark only commands you actually ran.

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --locked`
- [ ] `cargo build --workspace --locked`
- [ ] `cargo run --locked -p arch-check -- tools/arch-check/allowed-dependencies.txt`
- [ ] `cargo run --locked -p licence-check -- tools/licence-check/licence-policy.txt`
- [ ] `cargo doc --workspace --no-deps` without warnings

## Dependencies

New or changed external dependencies, each with its licence and why std or an existing dependency was not enough. Write "None" if there are none.

## Documentation

Docs updated to match the code (How Logsy works, the user guide, glossary, README, CONTRIBUTING, decisions), or "None needed".

## Performance and security

Measured performance effects (with hardware and method), resource limits, unsafe code and its justification, and privacy implications. Write "None" where there are none.

## Known limitations
