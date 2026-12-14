# src/main.rs

## Purpose

Defines the `agent-guard` CLI, dispatches the `init`, `check`, and `baseline` subcommands (check is the default), and coordinates configuration, scanning, and reporting.

## CLI Types

- `Cli`: clap parser with an optional subcommand.
- `Commands`: `Init`, `Check`, and `Baseline`.

## Functions

### `main() -> ExitCode`

- **Input Format**: Process arguments parsed by clap.
- **Output Format**: Process exit code; `0` for success, `1` for failures.
- **Brief Process**:
  - Parse the CLI and default to `Commands::Check`.
  - Dispatch to `run_init`, `run_check`, or `run_baseline`.
- **Helper Functions**: `run_init`, `run_check`, `run_baseline`.

### `run_init() -> ExitCode`

- **Input Format**: None.
- **Output Format**: Exit code and initialization status messages.
- **Brief Process**:
  - Call `initialize` and map errors to stderr diagnostics.
  - Return `1` on failure and `0` on success.
- **Helper Functions**: `initialize`, `fail`.

### `initialize() -> Result<(), String>`

- **Input Format**: Current working directory.
- **Output Format**: `Ok(())` after setup, or a readable error string.
- **Brief Process**:
  - Write `.githooks/pre-commit` and `.agents/rules.md` only when missing.
  - Mark the hook executable on Unix.
  - Configure `core.hooksPath` when inside a Git work tree.
  - Create `.file-sizes.json` when missing, otherwise leave it alone.
- **Helper Functions**: `write_if_missing`, `mark_executable`, `configure_git_hooks`, `write_baseline`.

### `configure_git_hooks() -> bool`

- **Input Format**: None.
- **Output Format**: `true` when `git config core.hooksPath .githooks` succeeds.
- **Brief Process**:
  - Confirm the current directory is inside a Git work tree.
  - Invoke `git config core.hooksPath .githooks`.
  - Return whether both commands succeeded.
- **Helper Functions**: None.

### `write_if_missing(path, contents) -> Result<bool, String>`

- **Input Format**: Destination path and template text.
- **Output Format**: `Ok(true)` when created, `Ok(false)` when it already exists.
- **Brief Process**:
  - Return early when the path exists.
  - Create parent directories when needed.
  - Write the template contents.
- **Helper Functions**: None.

### `mark_executable(path) -> Result<(), String>`

- **Input Format**: Path to the pre-commit hook.
- **Output Format**: `Ok(())` after permissions are updated.
- **Brief Process**:
  - On Unix, read existing permissions and add execute bits.
  - On non-Unix platforms, do nothing.
- **Helper Functions**: None.

### `run_baseline() -> ExitCode`

- **Input Format**: None.
- **Output Format**: Exit code and baseline summary.
- **Brief Process**:
  - Call `write_baseline`.
  - Print the summary on success or a stderr diagnostic on failure.
- **Helper Functions**: `write_baseline`, `fail`.

### `write_baseline() -> Result<String, String>`

- **Input Format**: Current working directory and an optional existing `.file-sizes.json`.
- **Output Format**: Summary string after writing the configuration.
- **Brief Process**:
  - Preserve `generated` entries from an existing configuration.
  - Scan the workspace through `scan_workspace`.
  - Keep only over-limit entries via `baseline_from_scan`.
  - Save `.file-sizes.json` and report cap counts.
- **Helper Functions**: `Config::load`, `scan_workspace`, `baseline_from_scan`, `Config::save`.

### `run_check() -> ExitCode`

- **Input Format**: Current working directory and `.file-sizes.json`.
- **Output Format**: `0` with `agent-guard check passed.`, or `1` with diagnostics.
- **Brief Process**:
  - Require and load `.file-sizes.json`.
  - Scan the workspace while skipping `generated` paths.
  - Evaluate limits and caps with `evaluate`.
  - Print formatted violations to stderr and fail, or print success.
- **Helper Functions**: `Config::load`, `scan_workspace`, `evaluate`, `format_violations`, `fail`.

### `fail(message) -> ExitCode`

- **Input Format**: Error message.
- **Output Format**: `ExitCode::FAILURE` after writing `agent-guard: <message>` to stderr.
- **Brief Process**:
  - Prefix the message with the binary name.
  - Write it to stderr.
  - Return the failure exit code.
- **Helper Functions**: None.
