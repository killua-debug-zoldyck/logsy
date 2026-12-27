# Logsy engineering standards

## 1. Mandatory Engineering Principles

All code written for Logsy must adhere to the following principles:

- Test-Driven Development (TDD).

- Single Responsibility Principle (SRP).

- Separation of Concerns (SoC).

- Don't Repeat Yourself (DRY).

- Keep It Simple, Stupid (KISS).

- You Aren't Gonna Need It (YAGNI).

- Explicit over implicit behaviour.

- Composition over unnecessary abstraction.

- Memory safety by default.

- Performance backed by measurable evidence.

These are engineering requirements, not optional recommendations.

## 2. Test-Driven Development

Follow the Red–Green–Refactor methodology for every testable behavioural change.

1. **Red:** Write a failing test that defines the expected behaviour.

2. **Green:** Implement the minimum code required to pass the test.

3. **Refactor:** Eliminate duplication and improve the implementation while preserving behaviour.

4. **Validate:** Run the relevant tests and regression checks.

### Rules

- Write tests before implementing new functionality.

- Every bug fix must include a regression test.

- Never modify a valid test simply to accommodate an incorrect implementation.

- Never disable, skip or delete failing tests to make a build pass.

- Test boundary conditions, invalid inputs and failure scenarios.

- Tests must be deterministic and independently executable.

- Avoid unnecessary mocking.

- Test observable behaviour rather than private implementation details.

- Never claim that tests passed unless they were actually executed.

- Document any tests that could not be executed and explain why.

## 3. Single Responsibility and File Organization

**One file. One responsibility.**

Every file must have a clearly defined purpose.

- Do not combine unrelated functionality within a single file.

- Separate business logic, UI rendering, data access, configuration and application state.

- Avoid monolithic modules and oversized components.

- Extract independently meaningful responsibilities into dedicated modules.

- Keep related functionality together without creating unnecessary fragmentation.

- Avoid generic dumping grounds such as `utils.rs`, `helpers.rs` or `misc.rs`.

- Use descriptive filenames that communicate their responsibilities.

- Keep module exports intentional and minimal.

- Default to private visibility. Expose public APIs only when necessary.

### File Size Guidelines

- Preferred: under 250 lines.

- Review required: over 400 lines.

- Refactoring strongly considered: over 600 lines.

Line counts are review thresholds, not a reason to split cohesive functionality artificially.

## 4. Eliminate Redundant Code

Redundant code must not accumulate within the repository.

- Search for existing implementations before creating new functionality.

- Reuse existing components where appropriate.

- Remove dead code, obsolete functions and unused imports.

- Remove temporary implementations once their replacements are complete.

- Do not retain multiple implementations of the same behaviour without a documented reason.

- Do not leave commented-out code in the repository.

- Avoid unnecessary wrappers and pass-through functions.

- Do not introduce an abstraction solely to eliminate coincidentally similar code.

- Remove unused dependencies.

Git history is the archive. The active codebase is not.

## 5. Documentation and Comments

Documentation must remain synchronized with the implementation.

- Update affected comments whenever code behaviour changes.

- Update README files, architecture documentation and API documentation when applicable.

- Remove outdated or misleading comments immediately.

- Explain **why** a decision was made rather than restating what the code does.

- Document non-obvious algorithms, assumptions, invariants and limitations.

- Document public Rust APIs using appropriate Rust documentation comments.

- Document errors, panic conditions and safety requirements where applicable.

- Do not generate unnecessary comments for self-explanatory code.

- TODO and FIXME comments must be actionable and associated with a tracked issue when possible.

- Never allow documentation to describe functionality that has not been implemented.

A code change is incomplete if its associated documentation is inaccurate.

## 6. Architecture and Separation of Concerns

Logsy must maintain strict architectural boundaries.

### Core Engine

Responsible for:

- File access.

- Log parsing.

- Line indexing.

- Event representation.

- Data source management.

### Search Engine

Responsible for:

- Plain-text search.

- Regular expressions.

- Multiline matching.

- Query execution.

- Search cancellation.

- Result streaming.

### Analytics Engine

Responsible for:

- Metric extraction.

- Aggregations.

- Event frequency.

- Correlation.

- Time-series processing.

### Desktop Application

Responsible for:

- UI rendering.

- User interactions.

- Navigation.

- Presentation state.

- Accessibility.

### Infrastructure

Responsible for:

- Windows integration.

- Configuration persistence.

- Filesystem notifications.

- Platform-specific services.

### Boundary Rules

- The core engine must not depend on the UI framework.

- Business logic must not be implemented inside UI components.

- Search and analytics must be independently testable.

- Platform-specific functionality must be isolated.

- Avoid circular dependencies.

- Prefer explicit dependency injection where appropriate.

- Communicate between modules through well-defined interfaces.

- Do not introduce unnecessary abstraction layers or microservices.

## 7. Rust Engineering Standards

- Prefer safe Rust.

- Avoid `unsafe` unless technically necessary.

- Every `unsafe` block requires a documented safety justification.

- Do not use `unwrap()` or `expect()` on recoverable application errors.

- Prefer typed errors and meaningful error propagation.

- Avoid unnecessary cloning and allocations.

- Prefer borrowing when ownership is unnecessary.

- Use checked arithmetic where overflow is possible.

- Use appropriate 64-bit offsets for large-file operations.

- Avoid unbounded collections and caches.

- Use exhaustive pattern matching where practical.

- Do not suppress compiler or Clippy warnings without documented justification.

- Prefer idiomatic Rust over patterns copied from other programming languages.

## 8. Error Handling and Resilience

Logsy must fail gracefully.

- Never silently swallow errors.

- Provide actionable error messages.

- Preserve underlying error context.

- Handle inaccessible files and directories.

- Handle deleted, renamed, rotated and truncated log files.

- Handle malformed timestamps and invalid text encodings.

- Handle disconnected network shares.

- Support empty files and exceptionally long lines.

- Handle cancellation as a normal application state.

- Avoid infinite retries.

- Ensure retries have appropriate limits.

- Never crash because of malformed log content.

Errors in one log source should not unnecessarily terminate an entire investigation.

## 9. Performance Engineering

Performance is a core product requirement.

- Never load an entire large log file into memory unnecessarily.

- Use lazy loading and incremental processing.

- Virtualize large UI collections.

- Maintain bounded memory consumption.

- Avoid blocking the UI thread.

- Stream search results progressively.

- Support cancellation of expensive operations.

- Avoid unnecessary filesystem reads.

- Avoid premature optimization.

- Profile before introducing complex optimizations.

- Benchmark performance-critical changes.

- Document significant performance trade-offs.

### Comparative Benchmarking

Compare Logsy against:

- BareTail

- BareGrep

- klogg

- Chipmunk

Use equivalent workloads, identical files, consistent hardware and controlled cache conditions.

Measure:

- Startup time.

- File opening time.

- Search throughput.

- Regex performance.

- Multiline regex performance.

- Peak memory consumption.

- Idle memory consumption.

- CPU utilization.

- Live-tail latency.

- UI responsiveness.

Never publish unverified performance claims.

## 10. Concurrency and Thread Safety

- Never execute expensive operations on the UI thread.

- Use bounded queues where appropriate.

- Avoid unnecessary shared mutable state.

- Minimize lock contention.

- Keep lock scopes small.

- Avoid holding locks across asynchronous suspension points.

- Provide cancellation mechanisms for long-running operations.

- Ensure background tasks terminate during application shutdown.

- Prevent orphaned threads and tasks.

- Test concurrency-sensitive behaviour.

Concurrency must improve responsiveness without introducing uncontrolled complexity.

## 11. Dependency Management

Every dependency must have a legitimate purpose.

Before adding a dependency:

- Check whether the Rust standard library already provides the required functionality.

- Evaluate maintenance status.

- Evaluate security implications.

- Evaluate licensing compatibility.

- Evaluate performance and binary size implications.

- Check whether an existing dependency provides equivalent functionality.

Do not add dependencies for trivial functionality.

Commit `Cargo.lock` for the application workspace to ensure reproducible dependency resolution.

## 12. Security and Privacy

Logsy is an offline-first application.

- No mandatory cloud connectivity.

- No undisclosed telemetry.

- No unauthorized external network requests.

- No uploading log contents.

- Never commit production logs, credentials, tokens or customer information.

- Treat all log content as untrusted input.

- Prevent path traversal when handling archives.

- Protect against resource exhaustion.

- Apply configurable resource limits to potentially expensive operations.

- Use synthetic or appropriately sanitized test fixtures.

Files opened for investigation must remain read-only unless an explicitly requested feature requires otherwise.

## 13. UI and Design Standards

All UI implementations must follow the Logsy design system.

- Neutral violet theme.

- Dark mode exclusively.

- Segoe UI for application interface text.

- Consolas for log content.

- Consistent spacing and typography.

- Accessible contrast ratios.

- Colorblind-friendly severity indicators.

- Keyboard-accessible controls.

- Virtualized log rendering.

- Resizable and collapsible panels.

- No unnecessary animations.

- No gradients or glassmorphism.

- No hardcoded colors outside the centralized design token system.

Reuse existing UI components.

Do not invent new design patterns without reviewing the existing design system.

## 14. Configuration Management

- Centralize application configuration.

- Avoid magic numbers and unexplained constants.

- Provide sensible defaults.

- Validate configuration values.

- Separate user preferences from internal application state.

- Maintain backward compatibility where practical.

- Version persistent configuration formats when necessary.

- Handle missing or corrupted configuration files gracefully.

## 15. Scope Control

When implementing an issue:

- Read the complete requirements and acceptance criteria.

- Review the relevant existing implementation.

- Identify dependencies and architectural constraints.

- Make the smallest complete change that satisfies the requirements.

- Do not modify unrelated functionality.

- Do not perform unrelated architectural rewrites.

- Do not introduce speculative features.

- Do not silently change public interfaces.

- Raise conflicting requirements rather than making undocumented assumptions.

Improve the affected code where necessary, but do not turn a focused task into an uncontrolled refactoring exercise.

## 16. Git and Version Control

- Keep commits focused and atomic.

- Use descriptive commit messages.

- Prefer Conventional Commits.

- Do not commit generated build artifacts.

- Do not commit temporary debugging files.

- Do not commit confidential information.

- Do not overwrite unrelated user changes.

- Do not force-push without explicit approval.

- Do not merge pull requests without authorization.

- Review the complete diff before committing.

## 17. Mandatory Quality Gates

Before declaring an implementation complete, execute:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
```

Additionally, where applicable:

- Run integration tests.

- Run platform-specific tests.

- Run performance benchmarks.

- Review dependency security advisories.

- Validate UI behaviour.

- Review accessibility requirements.

- Review documentation changes.

Never bypass a quality gate merely to complete an issue.

## 18. Definition of Done

An issue is complete only when:

- [ ] All acceptance criteria are satisfied.

- [ ] Tests were written before implementation where applicable.

- [ ] Relevant tests pass.

- [ ] Regression tests are included for bug fixes.

- [ ] Formatting checks pass.

- [ ] Clippy checks pass.

- [ ] The application builds successfully.

- [ ] No unnecessary duplicate code remains.

- [ ] No dead code or unused imports remain.

- [ ] Architectural boundaries are respected.

- [ ] Each affected file has a clearly defined responsibility.

- [ ] Comments and documentation are accurate.

- [ ] Error handling is complete.

- [ ] Security and privacy implications are considered.

- [ ] Performance implications are considered.

- [ ] No unrelated changes were introduced.

- [ ] Known limitations are documented.

## 19. Implementation Workflow

For every engineering task:

1. Understand the requirements.

2. Inspect existing code and documentation.

3. Identify architectural boundaries.

4. Identify reusable functionality.

5. Write failing tests.

6. Implement the minimum correct solution.

7. Refactor and eliminate redundancy.

8. Update comments and documentation.

9. Execute quality gates.

10. Review the complete diff.

11. Report implementation results and outstanding limitations.

## 20. Completion Reporting

After completing a task, report:

- Implementation summary.

- Files created.

- Files modified.

- Redundant code removed.

- Tests added or updated.

- Validation results.

- Performance implications.

- Architectural decisions.

- Known limitations.

- Outstanding issues.

Clearly distinguish verified results from assumptions.

Never fabricate successful builds, test results, benchmarks or completed functionality.

## 21. Non-Negotiable Philosophy

**One file. One responsibility.**

**One behaviour. One authoritative implementation.**

**Tests before implementation.**

**Documentation follows the code.**

**Performance is measured, not assumed.**

**Complexity must justify its existence.**

**Leave the codebase cleaner than you found it.**
