# src/main.rs

## Purpose

Defines the `agent-guard` CLI, dispatches `init`, `check`, `count` (alias `countline`), `baseline`, and `update` (check is the default), and merges preset-sync, size-ratchet, and architecture-policy findings into text or JSON reports.

## CLI Types

- `Cli`: clap parser with an optional subcommand.
- `Commands`: `Init { apps, force, run }`, `Check { sync, json, all }`, `Count { paths, json }`, `Baseline`, and `Update { dry_run }`.
- `CheckJson`: serializable `passed`, `errors`, `warnings`, and `messages` fields.

## Functions

### `main() -> ExitCode`

- **Input Format**: Process arguments parsed by clap.
- **Output Format**: Process exit code; `0` on success, `1` on failures.
- **Brief Process**:
  - Parse the CLI and default to `Commands::Check { sync: false, json: false, all: false }`.
  - Dispatch to `run_init`, `run_check`, `run_count`, `run_baseline`, or `run_update`.
- **Helper Functions**: `run_init`, `run_check`, `run_count`, `run_baseline`, `run_update`.

### `run_init(apps, force, run) -> ExitCode`

- **Input Format**: Optional comma-separated app list, force flag, and run flag.
- **Output Format**: Exit code after scaffolding and optional agent handoff.
- **Brief Process**:
  - Split the app list and build `InitOptions` including `run`.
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

### `run_check(sync, json, all) -> ExitCode`

- **Input Format**: Current directory, `agent-guard.toml`, `.file-sizes.json`, and the `--sync`, `--json`, and `--all` flags.
- **Output Format**: Exit code with a terse or JSON report containing structured findings.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent.
  - Unless `--all` is set, resolve changed/untracked paths; outside Git, fall back to full scope.
  - Run preset sync first when `--sync` is set or `auto_update_on_check` is true.
  - Run the size ratchet and every policy check with the resolved changed-file scope.
  - Delegate output and exit status to `finish_check`.
- **Helper Functions**: `changed_files`, `sync_presets`, `check_ratchet`, `run_policy_checks`, `finish_check`, `fail`.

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

### `check_ratchet(root, agent_config, agent_present, changed, errors)`

- **Input Format**: Workspace root, loaded TOML config, presence flag, optional changed paths, and output list.
- **Output Format**: Appends structured ratchet findings to `errors`.
- **Brief Process**:
  - Load `.file-sizes.json`, or use default empty caps when it is missing.
  - Report unreadable or invalid `.file-sizes.json` as a `RATCHET` finding.
  - Override limits with TOML thresholds when TOML exists and scope caps to changed paths.
  - Scan selected files and append every `Violation::finding`.
- **Helper Functions**: `Config::load`, `scope_config`, `scan_workspace_filtered`, `evaluate`.

### `changed_files(root) -> Option<BTreeSet<String>>`

- **Input Format**: Workspace root and Git working tree state.
- **Output Format**: Changed/untracked relative paths, or `None` for a full scan.
- **Brief Process**:
  - Return `None` when outside a Git repository or when Git commands fail.
  - Collect `git diff --name-only HEAD` and `git ls-files --others --exclude-standard`.
  - Drop paths that no longer exist on disk.
- **Helper Functions**: `is_git_repo`, `git_lines`.

### `is_git_repo(root)` and `git_lines(root, args)`

- **Input Format**: Workspace root and Git arguments.
- **Output Format**: Repository boolean or trimmed stdout lines.
- **Brief Process**:
  - Run `git rev-parse --is-inside-work-tree` and require `true`.
  - Run Git commands in the workspace root and return `None` on failure.
- **Helper Functions**: `Command`.

### `scope_config(config, changed)` and `function_scope_changed(changed, key)`

- **Input Format**: Mutable ratchet config and changed relative paths.
- **Output Format**: Removes caps unrelated to changed files.
- **Brief Process**:
  - Retain file and markdown caps only for changed paths.
  - Retain function caps whose path prefix before `::` is changed.
- **Helper Functions**: `function_scope_changed`.

### `print_report(errors, warnings) -> ExitCode`

- **Input Format**: Collected error and warning findings.
- **Output Format**: `0` when no errors exist, otherwise `1`.
- **Brief Process**:
  - Print each warning as one terse line to stderr.
  - Print exactly `OK` to stdout when there are no errors.
  - Print one terse line per error to stderr when failing.
- **Helper Functions**: `issue_line`, `issue_hint`.

### `issue_line(finding)` and `issue_hint(rule)`

- **Input Format**: One structured finding or rule label.
- **Output Format**: `<path>: <reason> — <fix hint>` or `<rule>: ...`.
- **Brief Process**:
  - Use the finding path when present, otherwise the rule label.
  - Choose a short fix hint from stale-cap, policy, scope, and no-minify rules.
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
