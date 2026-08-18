# Rosmate Progress Checklist

This checklist tracks implementation of the design in `DESIGN.md`. Work through it in order. Each implementation item should be completed by the user and verified before it is checked off.

## Status

- Current phase: **Phase 2 — ROS environment**
- Current milestone: **2.1 — resolve the ROS environment**
- Next task: **Integrate `COLCON_PREFIX_PATH` overlay detection into the prepared environment, report active overlays, and exercise a real sourced workspace overlay.**
- Deferred hardening: **Process-group creation and Ctrl-C forwarding remain open in Phase 0.4.**
- v0.1 session limit: **10 focused implementation sessions before reevaluation**

## How to use this checklist

- `[ ]` means not started or not yet verified.
- `[x]` means the acceptance criteria were demonstrated.
- Complete one small lesson at a time.
- Record notable findings under the relevant item.
- Do not pull deferred features into v0.1 without a deliberate design review.

## Phase 0 — Project setup and Rust foundations

### 0.0 Design and learning workflow

- [x] Write the Rosmate product design in `DESIGN.md`.
- [x] Define the tutor-led workflow in `AGENTS.md`.
- [x] Create this progress checklist.

### 0.1 Create the Rust binary project

Purpose: establish the smallest compilable CLI project and learn the basic Cargo project structure.

- [x] Confirm `rustc` and `cargo` are installed and record their versions.
  - Verified with `rustc 1.93.1` and `cargo 1.93.1`.
- [x] Create a Rust 2024 binary crate named `rosmate` in this repository.
- [x] Inspect and understand `Cargo.toml`.
- [x] Inspect and understand `src/main.rs` and the `fn main()` entry point.
- [x] Run the initial program with `cargo run`.
- [x] Verify the project with `cargo check`.

Acceptance criteria:

- `cargo run` executes the binary successfully.
- `cargo check` succeeds.
- The user can explain the roles of Cargo, `Cargo.toml`, `src/main.rs`, and `fn main()`.

### 0.2 Freeze the command-line interface

Purpose: define Rosmate's public v0.1 command shape before implementing ROS behavior.

- [x] Add `clap` with derive support.
- [x] Define a top-level CLI parser.
- [x] Define `build` and `test` subcommands.
- [x] Give each subcommand an optional package argument.
- [x] Add `--verbose` to both workflows or as an equivalent shared option.
- [ ] Verify `rosm --help` behavior through `cargo run -- --help`.
- [x] Verify `rosm --version` behavior.
- [x] Add parser tests for all accepted v0.1 forms.
  - Covered both operations, present and absent package values, and true and false verbose values.
- [x] Add parser tests for rejected or malformed forms.
  - Verified missing subcommand, unknown subcommand, and second positional package rejection.

Rust topics:

- Structs and enums
- Derive macros and attributes
- `Option<String>`
- Pattern matching
- Unit tests and assertions

Acceptance criteria:

- The accepted commands match `DESIGN.md` exactly.
- Help and version output work.
- Parser tests pass.
- No ROS commands are invoked yet.

### 0.3 Learn typed results and errors

Purpose: model success, expected failures, and infrastructure errors without relying on unstructured strings.

- [x] Define initial domain types for command requests.
- [x] Define a package/workspace scope enum.
- [ ] Define application outcomes needed for exit-code mapping.
- [x] Define an initial application error type.
  - `ContextError` wraps workspace-discovery, package-inventory, and scope-resolution errors and supports `?` through `From` conversions.
- [x] Practice returning and propagating `Result<T, E>`.
  - Used `io::Result`, `Ok`, `Err`, `expect`, `expect_err`, and the `?` operator.
- [x] Add focused tests for domain behavior where useful.
  - Verified conversion from Clap's build command to `CommandRequest`.

Rust topics:

- Enums with data
- `Result` and the `?` operator
- `match`
- Ownership and borrowing
- `Display` and error traits

Acceptance criteria:

- Domain decisions are represented by types rather than magic strings.
- Expected application failures can be mapped to exit codes 1, 2, and 130.
- The user can explain the difference between `Option` and `Result`.

### 0.4 Process-runner spike

Purpose: prove that Rosmate can safely invoke underlying tools, capture failures, and stream verbose output.

- [x] Design a command specification containing executable, arguments, working directory, and environment changes.
- [x] Run a successful fake child process.
- [x] Capture stdout, stderr, and exit status from a failing fake child process.
- [ ] Preserve captured failed-command output byte-for-byte when reporting it.
- [x] Add a streamed output mode for `--verbose`.
- [x] Record command duration.
- [ ] Prototype child process-group handling.
- [ ] Prototype Ctrl-C forwarding and exit code 130.
- [x] Add automated tests for captured and streamed modes.
  - Also verified launch errors, child environment, working directory, and direct argument passing without shell interpretation.

Rust topics:

- `std::process::Command`
- Borrowed string slices and owned strings
- Vectors
- Struct construction
- I/O streams
- Platform-specific code boundaries

Acceptance criteria:

- Fake success and failure commands produce typed results.
- Default mode can capture output.
- Verbose mode can stream output.
- Failure output is not reformatted.
- Interruption behavior is demonstrated or its remaining uncertainty is documented.

## Phase 1 — Workspace and scope

### 1.1 Discover workspace and package context

Purpose: determine where the user is without requiring a workspace argument.

- [x] Walk upward from a starting directory.
- [x] Recognize a package directory by `package.xml`.
- [x] Recognize a conventional workspace root by its `src` directory.
- [x] Return a clear error outside a recognizable workspace.
  - `WorkspaceError::NotFound` retains and formats the starting path.
- [x] Add fixtures for nested package paths.
- [x] Test discovery from a package root and nested subdirectory.
- [x] Test discovery from a workspace root.
- [x] Test discovery failure.

Rust topics:

- `Path` and `PathBuf`
- Iteration over ancestors
- Filesystem queries
- Borrowing paths
- Test fixtures and temporary directories

Acceptance criteria:

- Discovery produces the same workspace from the root, package, and nested package paths.
- Failure does not invoke `colcon`.

### 1.2 Obtain package inventory from `colcon`

Purpose: use `colcon` as the authority for recognized and ignored workspace packages.

- [x] Capture representative `colcon list` output.
  - Confirmed tab-separated name, relative path, and parenthesized package type fields using two real `ament_cmake` packages.
- [x] Design the typed package inventory.
- [x] Invoke `colcon list` from the resolved workspace.
  - Verified through the production adapter against `rosmate_learning_ws` with two real packages.
- [x] Parse package names and paths.
- [x] Preserve support for `COLCON_IGNORE` through delegation to `colcon`.
  - Adding `COLCON_IGNORE` to `rosmate_demo` reduced both raw `colcon list` and Rosmate's inventory to `rosmate_core`; removing it restored both packages.
- [x] Return a clear error if `colcon` is missing or fails.
  - Covered launch failure, nonzero exit status with preserved stderr bytes, invalid UTF-8, and malformed records.
- [x] Unit-test parsing with fixtures.
  - Covered valid records, multiple records, malformed records, and whole-inventory failure on malformed input.
- [x] Test command construction with a fake process boundary.
  - The injected runner verifies the exact command specification and supplies controlled process output.

Acceptance criteria:

- Rosmate can list packages without independently reimplementing ROS package discovery.
- Package inventory errors are classified as infrastructure errors.

### 1.3 Resolve command scope

Purpose: reliably decide whether one package or the entire workspace should be processed.

- [x] Explicit package overrides inferred scope.
- [x] Inside a package resolves to that package.
- [x] A single-package workspace root resolves to its package.
- [x] A multi-package workspace root resolves to all packages.
- [x] An unknown explicit package fails before a build.
- [x] An ambiguous selection fails before a build.
- [x] Print the resolved workspace and scope before starting work.
  - `main` now resolves a typed `ResolvedContext`, prints both fields, and returns exit code 2 for discovery or scope failures. Recheck ordering once build/test invocation is added.
- [x] Add table-driven tests for every rule and precedence case.
  - The ordered `resolve_scope` table covers explicit-package precedence and failures, current-package inference and failure, and zero-, one-, and multi-package workspace roots.

Acceptance criteria:

- All scope rules in `DESIGN.md` are covered by tests.
- Scope is printed before an underlying build or test starts.

## Phase 2 — ROS environment

### 2.1 Resolve the ROS environment

Purpose: run `colcon` with a predictable ROS installation while respecting the user's active shell and overlays.

- [x] Preserve an active environment when `ROS_DISTRO` is set.
  - The production adapter reads `ROS_DISTRO`, prepares an inherited environment without installation discovery, and leaves commands unchanged so all exported active variables and overlays flow to child processes.
- [x] When unset, inspect `/opt/ros/*/setup.bash`.
  - The production adapter supplies `/opt/ros`; the selected setup script is sourced in child Bash and its validated environment snapshot replaces the future command environment.
- [x] Auto-select only when exactly one ROS distribution is installed.
- [x] Fail clearly when no installation is found.
- [x] Fail clearly when multiple installations are found.
- [x] Capture an environment after sourcing a setup script in a child shell.
  - The Bash command passes the setup path as a positional argument, captures `env -0`, parses NUL-separated values, and classifies launch, exit-status, UTF-8, and malformed-record failures.
- [x] Preserve and report active overlays.
  - Preservation is implemented for both inherited and captured environments. Platform-native `COLCON_PREFIX_PATH` parsing and base-prefix filtering are tested; integration into the prepared environment and user-facing reporting remain open.
- [x] Confirm that the parent shell is never mutated.
  - A temporary setup script exports a child-only value; the test confirms the parent process value is unchanged after capture.
- [x] Test with fake environment and filesystem boundaries where practical.
  - Temporary ROS roots cover valid, unrelated, empty, missing, single-, and multi-installation cases; an injected runner covers controlled capture output and process failures.
- [x] Test an already sourced workspace overlay.
  - Synthetic prefix-chain tests identify a workspace install prefix above `/opt/ros/<distro>`; a real sourced workspace still needs to be exercised.

Rust topics:

- Environment variables
- Maps and iteration
- Child-shell boundaries
- Parsing process output
- Dependency injection through traits or narrow interfaces

Acceptance criteria:

- The selected ROS distribution is explicit and deterministic.
- Ambiguous environment discovery fails safely.
- Existing overlays are not silently discarded.

## Phase 3 — Build workflow

### 3.1 Construct `colcon build` commands

Purpose: delegate dependency-aware build selection to `colcon`.

- [ ] Selected package uses `colcon build --base-paths src --packages-up-to <package>`.
- [ ] All-packages scope uses `colcon build --base-paths src`.
- [ ] Command arguments are passed as an argument vector, not a shell string.
- [ ] Command-construction tests cover both scopes.

Acceptance criteria:

- Exact argument vectors match `DESIGN.md`.
- Rosmate contains no custom ROS dependency resolver.

### 3.2 Implement `rosm build`

Purpose: combine discovery, scope, environment, process execution, and reporting into the first useful workflow.

- [ ] Discover the workspace.
- [ ] Resolve scope.
- [ ] Print workspace and scope.
- [ ] Resolve the ROS environment.
- [ ] Validate required external commands.
- [ ] Invoke the correct build command.
- [ ] Print concise package/phase progress on success.
- [ ] Print original captured output unchanged on failure.
- [ ] Stream all underlying output with `--verbose`.
- [ ] Map success, build failure, infrastructure failure, and interruption to documented exit codes.

Acceptance criteria:

- A real selected package and its dependencies build successfully.
- A controlled compile failure returns 1 and preserves original output.
- No automatic clean, source edit, dependency install, or retry occurs.

## Phase 4 — Test workflow and results

### 4.1 Investigate structured test artifacts

Purpose: establish a reliable contract for fresh JUnit/XML result discovery before writing the final parser.

- [ ] Capture result trees for passing tests.
- [ ] Capture result trees for assertion failures.
- [ ] Capture result trees for errors and skipped tests.
- [ ] Capture a zero-test package result.
- [ ] Verify `--return-code-on-test-failure` behavior.
- [ ] Verify `colcon test-result --all --result-files-only` output.
- [ ] Verify individual GoogleTest XML discoverability.
- [ ] Verify modification-time and file-size behavior under WSL2.
- [ ] Document any deviations from the assumptions in `DESIGN.md`.

Acceptance criteria:

- Real artifacts exist for every parser state required by v0.1.
- The freshness approach is validated or revised deliberately.

### 4.2 Snapshot and select fresh result files

Purpose: avoid reporting stale failures from earlier test runs.

- [ ] Snapshot absolute path, modification time, and size before testing.
- [ ] Enumerate recognized result files after testing through `colcon test-result`.
- [ ] Keep only files created or changed during the current run.
- [ ] Restrict files to the selected package or workspace scope.
- [ ] Never delete old results to establish freshness.
- [ ] Test new, updated, unchanged, and out-of-scope files.

Acceptance criteria:

- Stale and unrelated result files are ignored.
- Fresh selected files are consistently found under WSL2.

### 4.3 Parse JUnit/XML results

Purpose: produce useful test information from structured artifacts without scraping console text.

- [ ] Add `quick-xml`.
- [ ] Parse test suites and test cases.
- [ ] Parse passes, failures, errors, skips, and durations.
- [ ] Preserve useful failure messages.
- [ ] Aggregate multiple result files.
- [ ] Treat malformed fresh XML as an infrastructure error.
- [ ] Represent zero discovered tests as a warning outcome.
- [ ] Add fixtures and tests for every supported state.

Rust topics:

- External crate APIs
- XML event parsing or deserialization choices
- State machines
- String ownership
- Error context and propagation

Acceptance criteria:

- All fixture categories produce correct typed summaries.
- No human-formatted `colcon` output is parsed as test data.

### 4.4 Construct and implement `rosm test`

Purpose: provide the complete build-then-test workflow.

- [ ] Selected test uses `--packages-select <package>`.
- [ ] Test commands use `--return-code-on-test-failure`.
- [ ] All-packages scope tests the workspace without a selection argument.
- [ ] Build runs before test.
- [ ] Build failure stops the workflow before testing.
- [ ] Snapshot results before invoking tests.
- [ ] Source the newly built workspace in the test subprocess when required.
- [ ] Invoke tests with the correct scope.
- [ ] Select and parse fresh result files.
- [ ] Report the structured summary.
- [ ] Return the documented exit status.
- [ ] Stream complete output with `--verbose`.

Acceptance criteria:

- A passing selected package returns 0.
- A controlled test failure returns 1 and names the failing case.
- Zero tests warns and returns 0.
- Malformed fresh XML returns 2.
- Only the selected package is tested when a package scope is resolved.

## Phase 5 — Reporting and hardening

### 5.1 Finalize terminal reporting

Purpose: keep the common successful path concise without hiding failure evidence.

- [ ] Show workspace and resolved scope.
- [ ] Show concise package/phase progress.
- [ ] Show durations where reliable.
- [ ] Show structured test failures and totals.
- [ ] Preserve raw build failure output.
- [ ] Use color only on an interactive terminal.
- [ ] Respect `NO_COLOR`.
- [ ] Emit no ANSI or cursor control when redirected.
- [ ] Keep non-interactive output deterministic.
- [ ] Send progress to stdout.
- [ ] Send fatal diagnostics and preserved failure output to stderr.
- [ ] Test default, verbose, TTY, non-TTY, and CI-like modes.

Acceptance criteria:

- Successful output is concise.
- Failure output retains the information available from the underlying tool.
- Redirected output is stable and free of terminal control sequences.

### 5.2 Complete exit and interruption behavior

- [ ] Return 0 for successful build or test.
- [ ] Return 0 with a warning for zero tests.
- [ ] Return 1 for build or test failure.
- [ ] Return 2 for usage, discovery, environment, missing-tool, or result-parsing errors.
- [ ] Return 130 for Ctrl-C.
- [ ] Confirm child processes do not remain running after interruption.
- [ ] Add end-to-end exit-code tests.

### 5.3 Full quality gate

- [ ] `cargo fmt --check` succeeds.
- [ ] `cargo check` succeeds.
- [ ] `cargo test` succeeds.
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` succeeds.
- [ ] Public behavior matches `DESIGN.md`.
- [ ] No v0.1 non-goal was implemented accidentally.

## Phase 6 — End-to-end acceptance

- [ ] From inside a real package, run `rosm test`.
- [ ] Verify its dependencies and the package are built.
- [ ] Verify only the selected package is tested.
- [ ] Verify only fresh results are summarized.
- [ ] Verify a passing run returns 0.
- [ ] Verify a controlled assertion failure returns 1.
- [ ] Verify a controlled compile failure returns 1 with original output.
- [ ] Run from a single-package workspace root.
- [ ] Run from a multi-package workspace root.
- [ ] Run with an explicit package selection.
- [ ] Run both default and verbose modes.
- [ ] Interrupt a real run and verify exit code 130 and child cleanup.

## Phase 7 — Documentation

- [ ] Write the README introduction and installation instructions.
- [ ] Document prerequisites and the initially supported environment.
- [ ] Document scope-resolution rules with examples.
- [ ] Document environment and overlay behavior.
- [ ] Document default and verbose output.
- [ ] Document exit codes.
- [ ] Document the safe automation boundary.
- [ ] Document raw `colcon` as the escape hatch.
- [ ] Document v0.1 limitations and non-goals.
- [ ] Reassess the `rosm` executable name before public release.

## Phase 8 — Dogfooding and go/no-go review

- [ ] Record baseline manual commands and time-to-feedback.
- [ ] Use Rosmate during real robotics work.
- [ ] Exercise a controlled compile failure.
- [ ] Exercise a controlled assertion failure.
- [ ] Record every occasion where raw `colcon` is preferred.
- [ ] Record friction and feature ideas without immediately implementing them.
- [ ] Confirm whether `rosm test` becomes the instinctive command.
- [ ] Confirm whether failures become faster to understand.
- [ ] Confirm whether several real packages benefit.
- [ ] Pause after ten focused implementation sessions.
- [ ] Decide to continue, simplify, rename, or stop based on evidence.

## Deferred backlog — not part of v0.1

Do not check these during the initial implementation. Promote an item only after dogfooding demonstrates repeated need.

- [ ] Harden result matching beyond the validated v0.1 approach.
- [ ] Add evidence-based test filtering.
- [ ] Improve overlay diagnostics.
- [ ] Add machine-readable output if CI integration requires it.
- [ ] Consider `rosm fmt`.
- [ ] Consider `rosm lint`.
- [ ] Consider non-mutating `rosm check`.
- [ ] Consider `doctor`.
- [ ] Consider `run` or `launch`.
- [ ] Consider `new`.
- [ ] Consider `add` with an opt-in managed CMake include.
- [ ] Consider `watch` beginning with all tests in the selected package.

## Session log

Add one short entry per focused implementation session.

| Session | Date | Completed | Rust concepts learned | Next item |
|---:|---|---|---|---|
| 1 | 2026-08-15 | Project setup, CLI parsing, command-domain conversion, module separation, and core process-runner spike | Cargo, derives, structs, enums, `Option`, `Result`, matching, ownership, borrowing, modules, process execution, environment variables, paths, builders, and unit tests | Implement upward workspace-root discovery |
| 2 | 2026-08-16 | Workspace and package-context discovery, typed workspace errors, real Colcon-output research, and strict package-inventory parsing | Paths and ancestors, filesystem fixtures, `Display` and `Error`, lifetimes in `Formatter`, tab-delimited parsing, iterators, closures, error propagation, vectors, and module API visibility | Invoke `colcon list` through the process runner |
| 3 | 2026-08-16 | Production `colcon list` adapter, `COLCON_IGNORE` delegation, typed scope rules and diagnostics, context-error composition, and end-to-end discovery wiring in `main` | Injected process boundaries, closures, `From` conversions, `?`, slice patterns, table-driven diagnostic tests, `as_deref`, owned context values, and `ExitCode` | Convert ordered scope-entry cases to a table-driven test |
| 4 | 2026-08-17 | Table-driven scope precedence, deterministic ROS-installation discovery and selection, typed environment diagnostics, NUL-separated environment parsing, and isolated child-shell capture | Stored-reference lifetimes, `Option::map`, `?` with `Result` and `Option`, filesystem iteration, `Ord::cmp`, `map_err`, OS strings, child-process environments, generic `FnOnce` runners, and NUL-delimited parsing | Validate captured `ROS_DISTRO` and integrate captured variables into the resolved environment |
| 5 | 2026-08-17 | Captured-distro validation, prepared inherited/captured environment states, production `ROS_DISTRO` and `/opt/ros` adapter, exact child-environment replacement, and initial overlay-path parsing and filtering | Unit `()`, nested `Result<Option<T>>`, `String` versus `str`, `OsString` decoding, enum state transitions, ownership across validation, process environment inheritance versus replacement, and platform-native path lists | Integrate and report active overlays, then test a real sourced workspace overlay |
