# src/main.rs

## Purpose

Defines the `agent-guard` CLI, dispatches `init`, `check`, `count` (alias `countline`), `baseline`, and `update` (check is the default), and merges preset-sync, size-ratchet, and architecture-policy findings into text or JSON reports.

## CLI Types

- `Cli`: clap parser with an optional subcommand.
- `Commands`: `Init { apps, force }`, `Check { sync, json }`, `Count { paths, json }`, `Baseline`, and `Update { dry_run }`.
- `CheckJson`: serializable `passed`, `errors`, `warnings`, and `messages` fields.

## Functions

### `main() -> ExitCode`

- **Input Format**: Process arguments parsed by clap.
- **Output Format**: Process exit code; `0` on success, `1` on failures.
- **Brief Process**:
  - Parse the CLI and default to `Commands::Check { sync: false, json: false }`.
  - Dispatch to `run_init`, `run_check`, `run_count`, `run_baseline`, or `run_update`.
- **Helper Functions**: `run_init`, `run_check`, `run_count`, `run_baseline`, `run_update`.

### `run_init(apps, force) -> ExitCode`

- **Input Format**: Optional comma-separated app list and the force flag.
- **Output Format**: Exit code after scaffolding.
- **Brief Process**:
  - Split the app list and build `InitOptions`.
  - Call `init::run` and map errors to stderr diagnostics.
- **Helper Functions**: `split_apps`, `init::run`, `fail`.

### `split_apps(value) -> Vec<String>`

- **Input Format**: Optional comma-separated app string.
- **Output Format**: Trimmed, non-empty app names.
- **Brief Process**:
  - Split on commas, trim whitespace, and drop empty entries.
  - Return an empty vector when no list was supplied.
- **Helper Functions**: None.

### `run_count(paths, json) -> ExitCode`

- **Input Format**: Target path list and the JSON flag.
- **Output Format**: Exit code `0` when all targets are readable, otherwise `1`.
- **Brief Process**:
  - Delegate to `count::run`.
  - Map `Ok(true)` to success, `Ok(false)` to failure, and fatal errors to `fail`.
- **Helper Functions**: `count::run`, `fail`.

### `run_check(sync, json) -> ExitCode`

- **Input Format**: Current directory, `agent-guard.toml`, `.file-sizes.json`, and the `--sync` and `--json` flags.
- **Output Format**: Exit code with a text or JSON report containing structured findings.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent.
  - Run preset sync first when `--sync` is set or `auto_update_on_check` is true.
  - Run the size ratchet and every architecture policy check into `Finding` lists.
  - Delegate output and exit status to `finish_check`.
- **Helper Functions**: `sync_presets`, `check_ratchet`, `run_policy_checks`, `finish_check`, `fail`.

### `sync_presets(root, config, explicit, messages, errors, warnings)`

- **Input Format**: Workspace root, loaded config, explicit-sync flag, and output buffers.
- **Output Format**: Appends sync messages, errors, or offline warnings.
- **Brief Process**:
  - Return early when neither `--sync` nor auto-update is active.
  - Strip the `[PRESET]` prefix into structured findings.
  - Treat explicit-sync errors as failures; treat automatic-sync errors as offline warnings.
- **Helper Functions**: `presets::sync`, `preset_finding`, `preset_offline_warning`.

### `preset_finding(message) -> Finding` and `preset_offline_warning(message) -> Finding`

- **Input Format**: One `[PRESET]` diagnostic string.
- **Output Format**: Structured preset finding, optionally prefixed as an offline warning.
- **Brief Process**:
  - Strip a leading `[PRESET] ` marker.
  - Build a `PRESET` finding with no path.
  - Wrap automatic-sync failures with `sync failed; continuing offline:`.
- **Helper Functions**: `Finding::new`.

### `finish_check(json, messages, errors, warnings) -> ExitCode`

- **Input Format**: JSON flag, sync messages, errors, and warnings.
- **Output Format**: JSON document or human-readable report plus the exit code.
- **Brief Process**:
  - In JSON mode, call `print_check_json` without printing extra stdout.
  - Otherwise print sync messages and delegate to `print_report`.
- **Helper Functions**: `print_check_json`, `print_report`.

### `print_check_json(messages, errors, warnings) -> ExitCode`

- **Input Format**: Sync messages, errors, and warnings.
- **Output Format**: Pretty JSON with `passed`, `errors`, `warnings`, and `messages`.
- **Brief Process**:
  - Set `passed` from whether `errors` is empty.
  - Serialize and print the report.
  - Return failure when errors exist, success otherwise.
- **Helper Functions**: `fail`.

### `run_update(dry_run) -> ExitCode`

- **Input Format**: Current directory, `agent-guard.toml`, and the `--dry-run` flag.
- **Output Format**: Exit code plus one line per created, updated, or failed preset.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent.
  - Report that no preset files are configured and return success when the list is empty.
  - Run `presets::sync` and print its messages and warnings.
  - Print every error and return failure when any remote or write operation failed.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `presets::sync`, `fail`.

### `check_ratchet(root, agent_config, agent_present, errors)`

- **Input Format**: Workspace root, loaded TOML config, presence flag, and output list.
- **Output Format**: Appends structured ratchet findings to `errors`.
- **Brief Process**:
  - Report a missing or unreadable `.file-sizes.json` as a `RATCHET` finding.
  - Override persisted limits with TOML thresholds when TOML exists.
  - Scan the workspace and append every `Violation::finding`.
- **Helper Functions**: `Config::load`, `scan_workspace`, `evaluate`.

### `print_report(errors, warnings) -> ExitCode`

- **Input Format**: Collected error and warning findings.
- **Output Format**: `0` when no errors exist, otherwise `1`.
- **Brief Process**:
  - Print warnings to stderr without affecting the exit code.
  - Print a pass message, including the warning count when present.
  - Print every formatted error, then the legacy-debt reminder.
- **Helper Functions**: None.

### `run_baseline() -> ExitCode`

- **Input Format**: Current directory and existing configuration files.
- **Output Format**: Exit code and baseline summary.
- **Brief Process**:
  - Call `write_baseline`.
  - Print the summary on success or a stderr diagnostic on failure.
- **Helper Functions**: `write_baseline`, `fail`.

### `write_baseline() -> Result<String, String>`

- **Input Format**: Current directory, TOML thresholds, and existing JSON caps.
- **Output Format**: Summary string after writing `.file-sizes.json`.
- **Brief Process**:
  - Preserve existing `generated` entries.
  - Prefer TOML limits, then existing JSON limits, then defaults.
  - Scan, keep only over-limit entries via `baseline_from_scan`, and save.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `Config::load`, `scan_workspace`, `baseline_from_scan`, `Config::save`.

### `fail(message) -> ExitCode`

- **Input Format**: Error message.
- **Output Format**: `ExitCode::FAILURE` after writing `agent-guard: <message>` to stderr.
- **Brief Process**:
  - Prefix the message with the binary name.
  - Write it to stderr and return the failure exit code.
- **Helper Functions**: None.
