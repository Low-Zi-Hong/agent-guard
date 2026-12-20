# src/main.rs

## Purpose

Defines the `agent-guard` CLI, dispatches `init`, `check`, `count` (alias `countline`), `baseline`, and `update` (check is the default), and merges preset-sync, size-ratchet, line-length, cap/limit/policy tamper, and architecture-policy findings plus INFO lines into terse text or structured JSON reports.

## CLI Types

- `Cli`: clap parser with an optional subcommand.
- `Commands`: `Init { apps, force, run }`, `Check { sync, json, all, base, verbose }`, `Count { paths, json }`, `Baseline { allow_raise }`, and `Update { dry_run }`.
- `CheckJson`: serializable `passed`, `errors`, `warnings`, and `messages` fields.

## Functions

### `main() -> ExitCode`

- **Input Format**: Process arguments parsed by clap.
- **Output Format**: Process exit code; `0` on success, `1` on failures, `2` on invalid `agent-guard.toml`.
- **Brief Process**:
  - Parse the CLI and default to `Commands::Check { sync: false, json: false, all: false, base: None, verbose: false }`.
  - Dispatch to `run_init`, `run_check`, `run_count`, `run_baseline`, or `run_update`.
- **Helper Functions**: `run_init`, `run_check`, `run_count`, `run_baseline`, `run_update`.

### `run_init(apps, force, run) -> ExitCode`

- **Input Format**: Optional comma-separated app list, force flag, and run flag.
- **Output Format**: Exit code after scaffolding and optional agent handoff.
- **Brief Process**:
  - Split the app list and build `InitOptions` including `run`.
  - Call `init::run` and map errors to `fail_with_config`.
- **Helper Functions**: `split_apps`, `init::run`, `fail_with_config`.

### `split_apps(value) -> Vec<String>`

- **Input Format**: Optional comma-separated app string.
- **Output Format**: Trimmed, non-empty app names.
- **Brief Process**:
  - Split on commas, trim whitespace, and drop empty entries.
  - Return an empty vector when no list was supplied.
- **Helper Functions**: None.

### `run_count(paths, json) -> ExitCode`

- **Input Format**: Target path list and the JSON flag.
- **Output Format**: Exit code `0` when all targets are readable, `1` on ordinary errors, or `2` on invalid configuration.
- **Brief Process**:
  - Delegate to `count::run`.
  - Map `Ok(true)` to success, `Ok(false)` to failure, and fatal errors to `fail_with_config`.
- **Helper Functions**: `count::run`, `fail_with_config`.

### `run_check(sync, json, all, base, verbose) -> ExitCode`

- **Input Format**: Current directory, `agent-guard.toml`, `.file-sizes.json`, and the `--sync`, `--json`, `--all`, `--base <ref>`, and `--verbose` inputs.
- **Output Format**: Exit code `0` when clean, `1` for findings, or `2` with a `CONFIG` diagnostic for invalid `agent-guard.toml`; text output uses terse diagnostics (`FAIL`/`WARN`, optional `INFO skipped` and `INFO assumptions` lines, or the zero-file `OK` hint), while JSON stays unchanged.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent; map parse errors through `fail_with_config` without running checks.
  - Validate `--base` resolves in Git, failing with `cannot resolve --base ref` when it does not.
  - Unless `--all` is set, resolve changed/untracked paths relative to `--base` (default `HEAD`); outside Git, fall back to full scope.
  - Run preset sync first when `--sync` is set or `auto_update_on_check` is true.
  - Run the size ratchet, line-length report, cap/limit/config-loosening tamper comparison against the baseline ref/`HEAD` (with CI-aware allow-raise and INFO lines), built-in preset drift INFO scan, and every policy check with the resolved scope; merge their errors, warnings, and INFO lines.
  - Collect policy and tamper INFO lines (including `INFO ALLOW_RAISE ignored in CI` and `INFO preset ... is behind ...`) and, in text mode only, count `[ASSUMPTION]` observations (incremental added diff lines plus untracked files, or workspace-wide with `--all`).
  - Pass errors, warnings, assumptions, the empty-incremental flag, unsupported-file counts, INFO lines, and `all || verbose` as the skip-summary flag to `finish_check`.
- **Helper Functions**: `git_ref_exists`, `changed_files`, `assumption_count`, `sync_presets`, `presets::drift_infos`, `check_ratchet`, `tamper::check_cap_raises`, `run_policy_checks`, `finish_check`, `fail_with_config`, `fail`.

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
- **Output Format**: Structured preset finding with `preset 0/1` text metadata, optionally prefixed as an offline warning.
- **Brief Process**:
  - Strip a leading `[PRESET] ` marker.
  - Derive the displayed preset path from the message prefix, or use `agent-guard.toml`.
  - Build a `PRESET` finding with no JSON path and attach the terse diagnostic.
  - Wrap automatic-sync failures with `sync failed; continuing offline:` while preserving rule, path, and diagnostic.
- **Helper Functions**: `Finding::new`, `Finding::with_diagnostic`, `preset_path`, `Diagnostic::new`.

### `preset_path(message) -> String`

- **Input Format**: Preset diagnostic message text.
- **Output Format**: Leading relative preset path, or `agent-guard.toml` when unavailable.
- **Brief Process**:
  - Split before the first `: ` separator.
  - Reject empty or whitespace-containing prefixes.
  - Fall back to the canonical TOML config filename.
- **Helper Functions**: None.

### `finish_check(json, messages, errors, warnings, assumptions, empty_incremental, unsupported, infos, show_skipped) -> ExitCode`

- **Input Format**: JSON flag, sync messages, errors, warnings, observed assumption count, whether an incremental scan selected zero files, unsupported-file counts by extension, policy INFO lines, and skip-summary visibility flag.
- **Output Format**: Unchanged JSON document or human-readable report plus the exit code.
- **Brief Process**:
  - In JSON mode, call `print_check_json` with the unchanged fields and no extra output.
  - Otherwise print sync messages and delegate to `print_report` with the assumption count, empty-incremental flag, unsupported counts, INFO lines, and skip-summary flag.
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
- **Output Format**: Exit code (`2` for invalid config) plus one line per created, updated, or failed preset.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent; map parse errors through `fail_with_config`.
  - Report that no preset files are configured and return success when the list is empty.
  - Run `presets::sync` and print its messages and warnings.
  - Print every error and return failure when any remote or write operation failed.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `presets::sync`, `fail_with_config`, `fail`.

### `check_ratchet(root, agent_config, agent_present, changed, all, errors, warnings, infos) -> BTreeMap<String, usize>`

- **Input Format**: Workspace root, loaded TOML config, presence flag, optional changed paths, `--all` flag, and output buffers.
- **Output Format**: Appends structured ratchet and line-length findings or INFO lines to the buffers and returns unsupported code counts by extension.
- **Brief Process**:
  - Load `.file-sizes.json`, or use default empty caps when it is missing.
  - Report unreadable or invalid `.file-sizes.json` as a `RATCHET` finding carrying `parse_error 0/1` metadata.
  - Override limits with TOML thresholds when TOML exists and scope caps to changed paths.
  - Treat changed paths only as a file filter; scan and measure the entire content of every selected file.
  - Append every `Violation::finding`, which maps to `file_lines`, `fn_lines`, `md_lines`, `ratchet`, or `stale_cap`.
  - Run `line_length::report` with unmatched-pattern reporting only under `--all`, append its errors/warnings/infos, and return `scan.unsupported` for the text-mode skipped summary.
- **Helper Functions**: `Config::load`, `scope_config`, `scan_workspace_filtered`, `evaluate`, `line_length::report`, `Finding::with_diagnostic`.

### `changed_files(root, base) -> Option<BTreeSet<String>>`

- **Input Format**: Workspace root and optional `--base` ref (default `HEAD`).
- **Output Format**: Changed/untracked relative paths, or `None` for a full scan.
- **Brief Process**:
  - Return `None` when outside a Git repository or when Git commands fail.
  - Collect `git diff --name-only <base>` and `git ls-files --others --exclude-standard`.
  - Drop paths that no longer exist on disk.
- **Helper Functions**: `is_git_repo`, `git_lines`.

### `is_git_repo(root)`, `git_ref_exists(root, reference)`, `git_lines(root, args)`, and `git_raw(root, args)`

- **Input Format**: Workspace root, optional Git ref, and Git arguments.
- **Output Format**: Repository/ref booleans, trimmed stdout lines, or raw stdout, returning `None` on failure.
- **Brief Process**:
  - Run `git rev-parse --is-inside-work-tree` and require `true`.
  - Verify an explicit `--base` ref with `git rev-parse --verify --quiet`.
  - Expose `git_lines` and `git_raw` crate-wide for the tamper module.
- **Helper Functions**: `Command`.

### `scope_config(config, changed)` and `function_scope_changed(changed, key)`

- **Input Format**: Mutable ratchet config and changed relative paths.
- **Output Format**: Removes caps unrelated to changed files.
- **Brief Process**:
  - Retain file and markdown caps only for changed paths.
  - Retain function caps whose path prefix before `::` is changed.
- **Helper Functions**: `function_scope_changed`.

### `assumption_count(root, all, changed, base) -> usize`

- **Input Format**: Workspace root, `--all` flag, optional changed path set, and optional `--base` ref.
- **Output Format**: Observation count across eligible source files or diff lines.
- **Brief Process**:
  - Use a workspace source-file scan for `--all` or non-Git full-scan fallback.
  - In incremental mode, count `[ASSUMPTION]` tags on staged/unstaged added lines from `git diff --unified=0 --no-color <base>`, defaulting `<base>` to `HEAD`.
  - Add untracked source files from `git ls-files --others --exclude-standard`, skipping paths rejected by `is_excluded_from_assumption_scan`.
- **Helper Functions**: `count_assumptions_in_workspace`, `count_added_assumptions`, `count_assumptions_in_file`, `is_excluded_from_assumption_scan`, `git_lines`, `git_raw`.

### `run_baseline(allow_raise) -> ExitCode`

- **Input Format**: Current directory, existing configuration files, and the `--allow-raise` flag.
- **Output Format**: Exit code and baseline summary or refusal diagnostic.
- **Brief Process**:
  - Call `write_baseline(allow_raise)`.
  - Print the summary on success or map errors through `fail_with_config` on failure.
- **Helper Functions**: `write_baseline`, `fail_with_config`.

### `write_baseline(allow_raise) -> Result<String, String>`

- **Input Format**: Current directory, TOML thresholds, existing JSON caps, and the `--allow-raise` flag.
- **Output Format**: Summary string after writing `.file-sizes.json`, or a refusal error.
- **Brief Process**:
  - Preserve existing `generated` entries.
  - Prefer TOML limits, then existing JSON limits, then defaults.
  - Scan, keep only over-limit entries via `baseline_from_scan`, and save.
  - Unless `--allow-raise` is set, refuse with `raise_refusal` when any existing cap would grow relative to disk or `HEAD`.
  - Also refuse with `tamper::baseline_new_file_refusal` when a new cap targets a file absent from `HEAD` or exceeds the file's `HEAD` line count; lowered caps and new caps within `HEAD` counts pass.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `Config::load`, `scan_workspace`, `baseline_from_scan`, `raise_refusal`, `tamper::baseline_head_raise_refusal`, `tamper::baseline_new_file_refusal`, `Config::save`.

### `fail(message) -> ExitCode`

- **Input Format**: Error message.
- **Output Format**: `ExitCode::FAILURE` after writing `agent-guard: <message>` to stderr.
- **Brief Process**:
  - Prefix the message with the binary name.
  - Write it to stderr and return the failure exit code.
- **Helper Functions**: None.

### `fail_with_config(message) -> ExitCode`

- **Input Format**: Error message that may be a rendered `CONFIG ...` diagnostic.
- **Output Format**: Exit code `2` for `CONFIG ` messages, otherwise the normal `fail` behavior.
- **Brief Process**:
  - Detect messages starting with `CONFIG `.
  - Write those messages verbatim to stderr and return exit code `2`.
  - Delegate all other messages to `fail`.
- **Helper Functions**: `fail`.
