# Rosmate Product Design and Development Checklist

Status: proposed v0.1 design with planned v0.2 managed-target commands
Project name: **Rosmate**  
Executable name: **`rosm`** (provisional)  
Implementation language: **Rust**

## 1. Product summary

Rosmate is a standalone command-line tool that makes the common ROS 2 package build-and-test loop easier to remember and easier to read.

The first release deliberately supports only two workflows:

```text
rosm build [package] [--verbose]
rosm test [package] [--verbose]
```

Rosmate delegates ROS-specific work to established tools such as `colcon`, CMake, CTest, and GoogleTest. It owns workflow selection, process orchestration, concise progress reporting, and structured test-result presentation.

It does not replace the underlying ROS 2 toolchain.

## 2. Target user and environment

The initial user is a developer working with:

- ROS 2 Jazzy
- Ubuntu 24.04 under WSL2
- Conventional workspaces shaped like `workspace/src/<package>`
- C++17 packages
- `ament_cmake`
- GoogleTest
- `colcon`

The design should remain portable enough for normal Ubuntu installations, but v0.1 is validated primarily against this environment.

## 3. Product goals

- Make the normal package build-and-test loop intent-oriented.
- Infer the correct package or workspace scope from the current directory.
- Print the resolved scope before doing any work.
- Build required dependencies before testing a selected package.
- Keep successful output concise while preserving original tool output on failure.
- Parse only structured JUnit/XML test artifacts.
- Remain safe and unsurprising: never edit source files, install dependencies, or clean build artifacts implicitly.
- Provide a useful Rust learning project without introducing unnecessary architectural complexity.

## 4. Non-goals for v0.1

Rosmate v0.1 will not:

- Replace `colcon`, CMake, CTest, `ament_cmake`, or the ROS 2 CLI.
- Create packages, nodes, tests, or configuration files.
- Modify `CMakeLists.txt` or `package.xml`.
- Install system or ROS dependencies.
- Run `sudo`.
- Format or rewrite source code.
- Clean build, install, or log directories.
- Retry failed commands after cleaning.
- Parse or restyle compiler diagnostics.
- Provide watch mode, plugins, a task graph, or a configuration language.
- Maintain persistent project state.

## 5. Naming

- Product and repository: `rosmate`
- Display name: Rosmate
- Executable: `rosm`

`rosm` is short and memorable, but it has a niche collision with an existing OpenStreetMap-related CLI. It is acceptable as a provisional private-development command. Before public distribution, check package registries, common Linux commands, GitHub projects, and search results again. Rename before release if the collision creates confusion.

## 6. Command-line interface

```text
rosm build [package] [--verbose]
rosm test [package] [--verbose]
rosm --help
rosm --version
```

The optional positional `package` always overrides inferred scope.

### 6.1 Scope resolution

Rosmate resolves scope using these rules, in order:

1. If a package is explicitly supplied, select that package.
2. If invoked inside a package directory, select that package.
3. If invoked at a workspace root containing exactly one package, select that package.
4. If invoked at a workspace root containing multiple packages, select all packages.
5. If the location is not a recognizable workspace or package, fail with a clear diagnostic.
6. If an explicit package is unknown or ambiguous, fail before starting a build.

Rosmate must always print the resolved workspace and scope before invoking an underlying command.

Package inventory should come from `colcon list`, rather than from a second custom package-discovery implementation. This keeps package recognition and `COLCON_IGNORE` behavior aligned with `colcon`.

Example:

```text
Workspace: /home/me/robot_ws
Scope: package nav_controller
```

### 6.2 `rosm build`

For a selected package, `rosm build` builds that package and its transitive workspace dependencies.

Conceptually:

```bash
colcon build --base-paths src --packages-up-to <package>
```

For an all-packages workspace scope:

```bash
colcon build --base-paths src
```

Flow:

1. Discover the workspace.
2. Resolve package scope.
3. Resolve the ROS environment.
4. Validate required external tools.
5. Invoke the `colcon` build.
6. Report success or preserve the original failure output.

### 6.3 `rosm test`

For a selected package, `rosm test` first builds the package and its dependencies, then tests only the selected package.

Conceptually:

```bash
colcon build --base-paths src --packages-up-to <package>
colcon test \
  --base-paths src \
  --packages-select <package> \
  --return-code-on-test-failure
```

For an all-packages workspace scope, Rosmate builds and tests all packages.

Flow:

1. Perform the complete build flow.
2. Stop immediately if the build fails.
3. Snapshot existing test-result files.
4. Source the newly built workspace in the test subprocess when necessary.
5. Invoke the selected tests.
6. Locate test-result files created or updated by this run.
7. Parse JUnit/XML artifacts.
8. Print a concise test summary.
9. Return a status representing the build or test outcome.

## 7. Safety boundary

Rosmate may automatically perform only reversible, expected build-and-test operations:

- Discover a workspace and packages.
- Validate the environment and required commands.
- Run incremental configuration and builds through `colcon`.
- Run tests.
- Read structured test artifacts.
- Keep temporary or in-memory bookkeeping used during the current invocation.

The following always require a separate, explicit future command or direct user action:

- Formatting or editing source files.
- Editing `CMakeLists.txt` or `package.xml`.
- Installing dependencies.
- Running privileged commands.
- Deleting or cleaning artifacts.
- Generating configuration or source files.
- Retrying with a clean build.

In particular, a build failure must never trigger an automatic clean-and-retry cycle.

## 8. Task model

The v0.1 workflows are simple direct compositions, not a general task graph.

### Build task

```text
discover_workspace
  -> resolve_scope
  -> resolve_environment
  -> invoke_colcon_build
  -> report
```

### Test task

```text
build
  -> snapshot_test_results
  -> invoke_colcon_test
  -> locate_fresh_results
  -> parse_results
  -> report
```

A DAG engine, plugin system, or declarative workflow file would add abstraction before the product has demonstrated a need for it.

## 9. Architecture

```text
CLI
  -> Application service
      -> Workspace discovery
      -> Scope resolver
      -> Environment resolver
      -> Process runner
      -> Colcon adapter
      -> Test-result reader
      -> Reporter
```

### 9.1 CLI layer

Use `clap` derive macros for:

- `build` and `test` subcommands
- Optional package argument
- `--verbose`
- Help and version output

The CLI layer translates parsed arguments into domain requests and maps final outcomes to exit codes. It should not contain workspace or process logic.

### 9.2 Application service

The application service owns workflow ordering:

- `build(request)`
- `test(request)`

It coordinates components using typed request and result values. It should remain small enough to read as the authoritative description of each workflow.

### 9.3 Workspace discovery

Workspace discovery should:

- Walk upward from the current directory.
- Recognize a package using `package.xml`.
- Recognize the conventional workspace root containing `src`.
- Invoke `colcon list` from the resolved workspace.
- Use the resulting inventory to validate inferred and explicit selections.
- Let `colcon` determine ignored packages and package types.

Rosmate should initially support conventional layouts only. Unusual layouts can be added after real demand appears.

### 9.4 Environment resolution

Environment rules:

1. Preserve an already active ROS environment when `ROS_DISTRO` is set.
2. If it is unset, inspect `/opt/ros/*/setup.bash`.
3. Automatically select a distribution only when exactly one installation is found.
4. Fail clearly when none or several are found.
5. Never mutate the parent shell.
6. Preserve and report active overlays rather than silently replacing them.
7. After a successful build, source the workspace `install/setup.bash` in the test subprocess if required for test execution.

Sourcing requires a shell subprocess. All ordinary commands should otherwise use direct executable-and-argument invocation.

### 9.5 Process runner

Create one reusable process abstraction accepting:

- Executable
- Argument vector
- Working directory
- Environment changes
- Output mode

It returns:

- Exit status
- Captured stdout and stderr when applicable
- Duration
- Interruption state

Behavior:

- Default mode captures underlying output and prints concise phase progress.
- `--verbose` streams the complete underlying output live.
- On failure, default mode prints the failed package or phase's original captured output unchanged.
- Forward Ctrl-C to the child process group and return exit code 130.
- Do not build shell command strings except where environment sourcing makes a shell unavoidable.

### 9.6 Colcon adapter

The adapter owns construction of `colcon` commands. It does not reimplement dependency resolution.

- Selected build: `--packages-up-to <package>`
- Selected test: `--packages-select <package>`
- Workspace build/test: no selection argument
- Test failure status: `--return-code-on-test-failure`
- Verbose mode: stream full colcon output and use an appropriate event handler such as `console_direct+` if needed

Keeping command construction in one module makes the exact external contract easy to unit-test.

### 9.7 Structured test-result reader

Rosmate parses only JUnit-compatible XML. It must not scrape human-formatted console summaries.

The reader should:

1. Ask `colcon test-result --all --result-files-only` for recognized result files.
2. Compare those paths with the pre-test snapshot.
3. Retain files created or changed during the current test run.
4. Restrict results to the selected scope.
5. Parse suite and case counts, failures, errors, skips, durations, and failure messages.
6. Treat malformed or unreadable fresh artifacts as an infrastructure error.
7. Never delete old results as a freshness strategy.

Freshness metadata should initially include absolute path, modification time, and file size. Timestamp behavior on WSL2 and relevant filesystems must be verified during the technical spike.

### 9.8 Reporter

The reporter renders domain outcomes, not raw process internals.

Default successful output should be concise:

```text
Workspace: /home/me/robot_ws
Scope: package nav_controller

[build] nav_msgs .......... ok  1.2s
[build] nav_controller .... ok  4.8s
[test ] nav_controller .... failed  0.7s

Failures:
  controller_stops_on_timeout
    expected state IDLE, received ACTIVE

Summary: 18 passed, 1 failed, 2 skipped
```

Rules:

- Show concise package and phase progress on success.
- On a build failure, print the failed package's original output unchanged.
- Do not parse or polish compiler diagnostics in v0.1.
- `--verbose` streams all underlying output.
- Zero discovered tests is a warning and a successful exit in v0.1.
- Use color only for an interactive terminal.
- Respect `NO_COLOR`.
- Emit no ANSI color or cursor control when redirected or running in CI.
- Keep non-interactive output deterministic.
- Progress goes to stdout; fatal diagnostics and preserved failure output go to stderr.
- Do not provide JSON output in v0.1.

## 10. Exit codes

| Code | Meaning |
|---:|---|
| `0` | Build/test succeeded, including a zero-tests warning |
| `1` | Build failure or test failure |
| `2` | Usage, discovery, environment, missing-tool, or result-parsing error |
| `130` | Interrupted by Ctrl-C |

## 11. External tool boundaries

| Tool | Responsibility |
|---|---|
| ROS 2 CLI | ROS-level operations outside the v0.1 build/test flow |
| `ament_cmake` | ROS package integration with CMake |
| CMake | Configure and generate native builds |
| CTest | Register and execute native tests |
| `colcon` | Workspace inventory, dependency-aware build selection, and test invocation |
| GoogleTest | C++ unit-test framework and structured test output |
| `ament_lint` | Future ROS-aware lint integration |
| `clang-format` | Future explicit formatting command |
| `clang-tidy` | Future explicit static analysis |
| `cppcheck` | Possible future static analysis |
| `package.xml` | Package metadata and dependencies |

Rosmate should orchestrate these tools rather than duplicating their responsibilities.

## 12. Configuration and generated-file policy

v0.1 has no `rosmate.yaml`, generated project state, or persistent cache. It infers behavior from the workspace, `package.xml`, CMake, and `colcon`.

A future `rosm new` may wrap `ros2 pkg create`, but that is outside v0.1.

v0.2 adds opt-in commands for registering library and GoogleTest targets. These commands must not rewrite arbitrary user CMake definitions. An opted-in package includes a Rosmate-owned generated file:

```cmake
include(cmake/rosmate_generated.cmake)
```

Rosmate would then manage only that included file and only targets recorded in a Rosmate-owned manifest. Existing targets remain user-owned.

### 12.1 v0.2 managed-target commands

The initial v0.2 creation commands are:

```text
rosm add lib <name> --source <path>... [--link <target>]... [--dependency <package>]...
rosm add test <name> --source <path>... [--link <target>]... [--dependency <package>]...
```

Examples:

```bash
rosm add lib transform3 \
  --source src/transform3.cpp \
  --link rotation3

rosm add test calculator_test \
  --source test/calculator_test.cpp \
  --link calculator_lib \
  --dependency rclcpp
```

The terms have distinct meanings:

- `--source` names an existing source file owned by the user.
- `--link` names another CMake target in the same package and produces a `target_link_libraries` relationship.
- `--dependency` names an external ROS package and produces the required package discovery, `ament_target_dependencies`, and `package.xml` metadata.
- A library dependency is recorded as a runtime/build dependency. A dependency used only by tests is recorded as a test dependency.

Rosmate v0.2 registers existing source files. It does not create or rewrite C++ source or header files.

The corresponding management commands are:

```text
rosm update lib|test <name> [--add-source <path>]... [--remove-source <path>]...
                            [--add-link <target>]... [--remove-link <target>]...
                            [--add-dependency <package>]... [--remove-dependency <package>]...
rosm show lib|test <name>
rosm remove lib|test <name>
rosm rename lib|test <old-name> <new-name>
```

Creation and updates remain deliberately separate:

- `add` fails if the managed target already exists.
- `update` fails if the managed target does not exist.
- Adding an existing relationship is an idempotent no-op.
- Removing an absent relationship produces a clear diagnostic and makes no changes.
- `show` reports the manifest state from which CMake is generated.
- `rename` changes target identity explicitly instead of treating a name as an editable field.

Every mutating command must validate the complete proposed state before writing. It must support `--dry-run`, show the files and changes it would make, and commit multi-file changes atomically or leave the original files unchanged. Generated output must be deterministic.

Rosmate owns only manifest entries it created and the generated CMake file. When synchronizing `package.xml`, it may add missing metadata needed by managed targets, but it must not remove a dependency that is still required by another target or one that was present before Rosmate adopted the package. Handwritten CMake targets and unrelated package metadata remain user-owned.

The manifest representation, initial opt-in workflow, generated install/export rules for libraries, and recovery behavior after an interrupted write require a focused design and technical spike before v0.2 implementation.

## 13. Rust implementation choices

Use:

- Rust 2024 edition
- `clap` with derive support
- `quick-xml` for JUnit/XML parsing
- Typed errors, optionally using `thiserror`
- `std::process::Command` for subprocesses
- A small terminal-style dependency only if standard facilities are insufficient

Development dependencies:

- `assert_cmd`
- `predicates`
- `tempfile`

Avoid in v0.1:

- Tokio or another async runtime
- Serde-based configuration
- ROS client-library bindings
- Plugin frameworks
- A DAG engine
- A general task-runner abstraction

## 14. Proposed repository layout

```text
rosmate/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── DESIGN.md
├── LICENSE
├── src/
│   ├── main.rs
│   ├── lib.rs
│   ├── cli.rs
│   ├── app.rs
│   ├── domain.rs
│   ├── workspace.rs
│   ├── environment.rs
│   ├── process.rs
│   ├── colcon.rs
│   ├── test_results.rs
│   └── reporter.rs
└── tests/
    ├── cli.rs
    ├── workspace_discovery.rs
    ├── build_flow.rs
    ├── test_flow.rs
    └── fixtures/
        ├── workspaces/
        └── junit/
```

## 15. Delivery roadmap

### Phase 0: Rust and integration spikes

Sessions 1-3 should answer the highest-risk technical questions with disposable or narrowly scoped code:

- Parse the proposed CLI with `clap`.
- Run a fake child process and preserve its stdout, stderr, and exit code.
- Source a shell environment and capture the resulting environment safely.
- Parse passing and failing JUnit fixtures.
- Exercise one end-to-end binary test with `assert_cmd`.
- Verify Ctrl-C behavior with a child process group.
- Verify result-file timestamps under WSL2.

### Phase 1: v0.1 implementation

Sessions 4-10:

1. Workspace discovery.
2. Package inventory and scope resolution.
3. ROS environment resolution.
4. Build workflow.
5. Test workflow.
6. Fresh test-result selection and XML parsing.
7. Reporting, failure behavior, and dogfooding.

After session 10, stop implementation and evaluate the tool before adding commands.

### Phase 2: v0.2, only after dogfooding

Planned work:

- Add opt-in managed-target state and deterministic CMake generation.
- Add `rosm add lib` for registering an existing library source set, local target links, and ROS package dependencies.
- Add `rosm add test` for registering an existing GoogleTest source set, local target links, and ROS package dependencies.
- Add `update`, `show`, `remove`, and `rename` operations for managed library and test targets.
- Preview and validate all mutations, including a non-writing `--dry-run` mode and safe `package.xml` synchronization.

Potential supporting work:

- Harden result-file matching.
- Add useful test filters if repeated real use demonstrates the need.
- Improve overlay diagnostics.
- Refine package progress.
- Add machine-readable output only if CI or tooling integration demands it.

### Phase 3: v0.3

Potential explicit commands:

- `rosm fmt`
- `rosm lint`
- `rosm check`

`check` should remain non-mutating.

### Later, evidence-gated ideas

- `doctor`
- `run` or `launch`
- `new`
- `watch`

An initial watch mode should rerun all tests for the selected package; dependency-aware filtering should wait for evidence that it is worth the added complexity.

## 16. Ranked risks

| Rank | Risk | Mitigation |
|---:|---|---|
| 1 | The side project distracts from robotics work | Cap v0.1 at ten sessions and only build around real package work |
| 2 | Rosmate remains a shallow alias around `colcon` | Judge it on scope inference, readable output, failure preservation, and repeat use |
| 3 | Learning Rust slows delivery | Keep architecture synchronous and dependencies small; use focused spikes |
| 4 | ROS overlays produce surprising behavior | Preserve active environments, report overlays, and fail on ambiguous discovery |
| 5 | Test artifact layouts vary | Delegate discovery to `colcon test-result` and build fixtures from real projects |
| 6 | Stale results are reported as current | Snapshot before testing and accept only new or changed scoped artifacts |
| 7 | Dependency logic duplicates `colcon` | Use `--packages-up-to` and `--packages-select` |
| 8 | CMake automation damages user projects | Do not edit CMake in v0.1; require an opt-in managed include later |
| 9 | WSL2 assumptions leak into the design | Isolate environment and path handling; test on native Ubuntu later |
| 10 | Feature creep turns it into a build system | Maintain explicit non-goals and an evidence threshold for every new feature |
| 11 | Recovery behavior destroys useful artifacts | Never clean or delete implicitly |
| 12 | The `rosm` name causes confusion | Re-check naming before public distribution and rename while adoption is small |

## 17. Dogfooding plan

Choose one real ROS 2 package that has both a passing test suite and controlled failure cases.

1. Record the normal raw `colcon` commands and approximate time-to-feedback.
2. Install the development build with Cargo.
3. Run `rosm test` from inside the package.
4. Introduce or use a controlled compile failure and verify raw output preservation.
5. Introduce or use a controlled assertion failure and verify the structured summary.
6. Run from the workspace root.
7. Run with an explicit package argument.
8. Record friction, mistakes, bypasses, and desired improvements.
9. Return to ordinary robotics work rather than immediately implementing every idea.

A proposed feature should normally be observed at least three times across two work sessions before implementation. It should solve real delay or mistakes, fit Rosmate's boundary, and not be adequately addressed by documentation.

Continue the project if:

- `rosm test` becomes the instinctive command.
- The old manual sequence largely disappears.
- Failures become faster to understand.
- Several real packages benefit.
- Another developer can use it without coaching.

Stop or radically simplify if:

- Raw `colcon` is routinely preferred.
- Most problems are project-specific CMake or environment issues.
- Requested features are mainly hypothetical.
- The project reduces time spent on robotics.
- The tool saves only a few keystrokes without improving feedback.

## 18. Implementation checklist

### 18.1 Research and technical spikes

- [ ] Capture `colcon list` output for representative single- and multi-package workspaces.
- [ ] Capture result-directory trees for passing, failing, skipped, and zero-test packages.
- [ ] Verify `--return-code-on-test-failure` behavior.
- [ ] Verify whether individual GoogleTest XML files are discoverable through `colcon test-result`.
- [ ] Verify result-file modification-time behavior under WSL2.
- [ ] Prototype environment capture after sourcing `/opt/ros/<distro>/setup.bash`.
- [ ] Test behavior with an already sourced workspace overlay.
- [ ] Prototype child process groups and Ctrl-C forwarding.
- [ ] Confirm whether sourcing the target workspace before `colcon test` is necessary in representative projects.

### 18.2 v0.1 implementation

- [ ] Create a Rust 2024 binary crate.
- [ ] Freeze the initial CLI shape with parser tests.
- [ ] Define typed requests, outcomes, errors, and scope values.
- [ ] Implement upward workspace-root discovery.
- [ ] Implement current-package detection through `package.xml`.
- [ ] Implement the `colcon list` adapter.
- [ ] Implement the ordered scope-resolution rules.
- [ ] Print resolved workspace and scope before work starts.
- [ ] Implement ROS environment detection and validation.
- [ ] Implement a reusable process runner.
- [ ] Support captured default output and streamed verbose output.
- [ ] Preserve original failed-command output unchanged.
- [ ] Implement and unit-test selected and workspace build commands.
- [ ] Implement the `build` application workflow.
- [ ] Snapshot existing test-result metadata.
- [ ] Implement and unit-test selected and workspace test commands.
- [ ] Implement the `test` application workflow.
- [ ] Enumerate recognized result files through `colcon test-result`.
- [ ] Filter result files by current-run freshness and selected scope.
- [ ] Parse JUnit suites and cases.
- [ ] Aggregate passes, failures, errors, skips, and durations.
- [ ] Treat malformed fresh results as an infrastructure error.
- [ ] Implement TTY-aware concise reporting.
- [ ] Respect `NO_COLOR` and redirected output.
- [ ] Implement the documented exit-code mapping.
- [ ] Forward Ctrl-C and return exit code 130.

### 18.3 Automated tests

- [ ] Infer scope from inside a nested package directory.
- [ ] Resolve a single-package workspace root to that package.
- [ ] Resolve a multi-package workspace root to all packages.
- [ ] Confirm an explicit package overrides inferred scope.
- [ ] Reject an absent package before invoking a build.
- [ ] Confirm selected builds use `--packages-up-to`.
- [ ] Confirm selected tests use `--packages-select`.
- [ ] Preserve stdout, stderr, and exit status from a failing fake command.
- [ ] Parse passing, failing, errored, skipped, and zero-test JUnit fixtures.
- [ ] Ignore stale result artifacts.
- [ ] Warn and succeed when zero tests are discovered.
- [ ] Return exit code 2 for malformed fresh XML.
- [ ] Emit no ANSI sequences when output is redirected.
- [ ] Stream complete underlying output with `--verbose`.
- [ ] Stop before testing when the build fails.
- [ ] Return 130 and terminate child work on Ctrl-C.

### 18.4 End-to-end acceptance test

- [ ] From inside a real package, run `rosm test`.
- [ ] Verify dependencies and the selected package are built.
- [ ] Verify only the selected package is tested.
- [ ] Verify only fresh structured results are summarized.
- [ ] Verify a passing run returns 0.
- [ ] Verify a controlled assertion failure returns 1.
- [ ] Verify a controlled compile failure returns 1 and preserves the original output.

### 18.5 Dogfooding

- [ ] Record the baseline manual commands and feedback time.
- [ ] Use Rosmate inside a real package.
- [ ] Exercise a controlled compile failure.
- [ ] Exercise a controlled assertion failure.
- [ ] Use Rosmate from a single-package workspace root.
- [ ] Use Rosmate from a multi-package workspace root.
- [ ] Use explicit package selection.
- [ ] Record every occasion where raw `colcon` is preferred.
- [ ] Record feature requests without implementing them immediately.
- [ ] Pause after ten sessions and apply the continuation criteria.

### 18.6 Documentation

- [ ] Document prerequisites and supported environment.
- [ ] Document scope-resolution rules with examples.
- [ ] Document environment and overlay behavior.
- [ ] Document default versus verbose output.
- [ ] Document exit codes.
- [ ] Document the safe automation boundary.
- [ ] Document how to use raw `colcon` as an escape hatch.
- [ ] Document v0.1 limitations and non-goals.
- [ ] Reassess the executable name before public release.

## 19. Exact starting boundary

The first five implementation tasks are:

1. Create the Cargo binary and parse the frozen CLI.
2. Build and test the reusable process runner with fake commands.
3. Discover workspace and package context from filesystem paths.
4. Obtain package inventory from `colcon list`.
5. Implement the scope resolver with table-driven tests.

The first end-to-end milestone is:

```text
inside a real package
  -> rosm test
  -> build dependencies and package
  -> test the selected package
  -> read fresh JUnit/XML results
  -> print the correct summary
  -> return the correct exit status
```

Estimated v0.1 effort is 8-12 focused sessions, or roughly 30-50 hours for a developer learning Rust while integrating with the ROS 2 toolchain. Environment resolution and test-result freshness are the largest uncertainties.

## 20. References

- [colcon package listing](https://colcon.readthedocs.io/en/released/reference/verb/list.html)
- [colcon package selection](https://colcon.readthedocs.io/en/released/reference/package-selection-arguments.html)
- [colcon build and test usage](https://colcon.readthedocs.io/en/released/user/how-to.html)
- [colcon test-result reference](https://colcon.readthedocs.io/en/released/reference/verb/test-result.html)
- [ROS 2 Jazzy Ubuntu installation](https://docs.ros.org/en/jazzy/Installation/Ubuntu-Install-Debs.html)
- [`ament_cmake_gtest` documentation](https://docs.ros.org/en/jazzy/p/ament_cmake_gtest/)
- [Cargo install documentation](https://doc.rust-lang.org/cargo/commands/cargo-install.html)
