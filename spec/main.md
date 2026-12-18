# src/main.rs

## Purpose

Defines the `agent-guard` CLI, dispatches `init`, `check`, `count` (alias `countline`), `baseline`, and `update` (check is the default), and merges preset-sync, size-ratchet, cap-raise, and architecture-policy findings into terse text or structured JSON reports.

## CLI Types

- `Cli`: clap parser with an optional subcommand.
- `Commands`: `Init { apps, force, run }`, `Check { sync, json, all, base }`, `Count { paths, json }`, `Baseline { allow_raise }`, and `Update { dry_run }`.
- `CheckJson`: serializable `passed`, `errors`, `warnings`, and `messages` fields.

## Functions

### `main() -> ExitCode`

- **Input Format**: Process arguments parsed by clap.
- **Output Format**: Process exit code; `0` on success, `1` on failures.
- **Brief Process**:
  - Parse the CLI and default to `Commands::Check { sync: false, json: false, all: false, base: None }`.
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

### `run_check(sync, json, all, base) -> ExitCode`

- **Input Format**: Current directory, `agent-guard.toml`, `.file-sizes.json`, and the `--sync`, `--json`, `--all`, and `--base <ref>` inputs.
- **Output Format**: Exit code with terse diagnostics (`FAIL`/`WARN`, optional `INFO` observation, or the zero-file `OK` hint) or unchanged structured JSON.
- **Brief Process**:
  - Load the TOML configuration, or defaults when absent.
  - Validate `--base` resolves in Git, failing with `cannot resolve --base ref` when it does not.
  - Unless `--all` is set, resolve changed/untracked paths relative to `--base` (default `HEAD`); outside Git, fall back to full scope.
  - Run preset sync first when `--sync` is set or `auto_update_on_check` is true.
  - Run the size ratchet, cap-raise comparison against the baseline ref, and every policy check with the resolved scope.
  - In text mode only, count `[ASSUMPTION]` observations (incremental added diff lines plus untracked files, or workspace-wide with `--all`), then pass the empty-incremental flag to `finish_check`.
- **Helper Functions**: `git_ref_exists`, `changed_files`, `assumption_count`, `sync_presets`, `check_ratchet`, `check_cap_raises`, `run_policy_checks`, `finish_check`, `fail`.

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

### `finish_check(json, messages, errors, warnings, assumptions, empty_incremental) -> ExitCode`

- **Input Format**: JSON flag, sync messages, errors, warnings, observed assumption count, and whether an incremental scan selected zero files.
- **Output Format**: Unchanged JSON document or human-readable report plus the exit code.
- **Brief Process**:
  - In JSON mode, call `print_check_json` with the unchanged fields and no extra output.
  - Otherwise print sync messages and delegate to `print_report` with the assumption count and empty-incremental flag.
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
- **Output Format**: Appends structured ratchet findings to `errors` with `FAIL` text diagnostics.
- **Brief Process**:
  - Load `.file-sizes.json`, or use default empty caps when it is missing.
  - Report unreadable or invalid `.file-sizes.json` as a `RATCHET` finding carrying `parse_error 0/1` metadata.
  - Override limits with TOML thresholds when TOML exists and scope caps to changed paths.
  - Treat changed paths only as a file filter; scan and measure the entire content of every selected file.
  - Append every `Violation::finding`, which maps to `file_lines`, `fn_lines`, `md_lines`, `ratchet`, or `stale_cap`.
- **Helper Functions**: `Config::load`, `scope_config`, `scan_workspace_filtered`, `evaluate`, `Finding::with_diagnostic`.

### `check_cap_raises(root, base, errors)`

- **Input Format**: Workspace root, optional `--base` ref (default `HEAD`), and output list.
- **Output Format**: Appends `FAIL .file-sizes.json:1 ratchet_raise <new>/<old> → cap raised for <key>; revert or obtain owner approval` findings.
- **Brief Process**:
  - Read `<ref>:.file-sizes.json` with `git show`; skip when absent, unreadable, or invalid.
  - Load the current `.file-sizes.json`; skip when missing or already reported as invalid.
  - Compare baselines with `cap_raises` and push each `CapRaise::finding` for raised caps.
  - Ignore lowered, removed, and newly added caps.
- **Helper Functions**: `git_raw`, `Config::load`, `cap_raises`, `CapRaise::finding`.

### `changed_files(root, base) -> Option<BTreeSet<String>>`

- **Input Format**: Workspace root and optional `--base` ref (default `HEAD`).
- **Output Format**: Changed/untracked relative paths, or `None` for a full scan.
- **Brief Process**:
  - Return `None` when outside a Git repository or when Git commands fail.
  - Collect `git diff --name-only <base>` and `git ls-files --others --exclude-standard`.
  - Drop paths that no longer exist on disk.
- **Helper Functions**: `is_git_repo`, `git_lines`.

### `is_git_repo(root)`, `git_ref_exists(root, reference)`, and `git_lines(root, args)`

- **Input Format**: Workspace root, optional Git ref, and Git arguments.
- **Output Format**: Repository/ref booleans or trimmed stdout lines.
- **Brief Process**:
  - Run `git rev-parse --is-inside-work-tree` and require `true`.
  - Verify an explicit `--base` ref with `git rev-parse --verify --quiet`.
  - Run Git commands in the workspace root and return `None` on failure.
- **Helper Functions**: `Command`.

### `scope_config(config, changed)` and `function_scope_changed(changed, key)`

- **Input Format**: Mutable ratchet config and changed relative paths.
- **Output Format**: Removes caps unrelated to changed files.
- **Brief Process**:
  - Retain file and markdown caps only for changed paths.
  - Retain function caps whose path prefix before `::` is changed.
- **Helper Functions**: `function_scope_changed`.

### `assumption_count(root, all, changed, base) -> usize` and `git_raw(root, args) -> Option<String>`

- **Input Format**: Workspace root, `--all` flag, optional changed path set, optional `--base` ref, and Git arguments.
- **Output Format**: Observation count or raw Git stdout.
- **Brief Process**:
  - Use a workspace source-file scan for `--all` or non-Git full-scan fallback.
  - In incremental mode, count `[ASSUMPTION]` tags on staged/unstaged added lines from `git diff --unified=0 --no-color <base>`, defaulting `<base>` to `HEAD`.
  - Add untracked source files from `git ls-files --others --exclude-standard`, skipping paths rejected by `is_excluded_from_assumption_scan`.
  - Return `None` from `git_raw` on command or exit failure.
- **Helper Functions**: `count_assumptions_in_workspace`, `count_added_assumptions`, `count_assumptions_in_file`, `is_excluded_from_assumption_scan`, `git_lines`.

### `print_report(errors, warnings, assumptions, empty_incremental) -> ExitCode`

- **Input Format**: Collected error and warning findings, observed assumption count, and whether an incremental scan selected zero files.
- **Output Format**: `0` when no errors exist, otherwise `1`; `OK` or the zero-file hint on stdout; diagnostics on stderr.
- **Brief Process**:
  - Print each warning to stderr as `WARN <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>`.
  - Print `OK (0 files checked; use --all in CI)` when a clean incremental scan selected zero files; otherwise print exactly `OK`.
  - Print each error to stderr as `FAIL <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>` when failing.
  - When assumptions are positive, append one trailing stderr line `INFO assumptions <N> → list and confirm each [ASSUMPTION] in your final report` without changing the exit code; zero observations emit no INFO line and leave passing stderr empty.
- **Helper Functions**: `format_finding`, `assumption_line`.

### `run_baseline(allow_raise) -> ExitCode`

- **Input Format**: Current directory, existing configuration files, and the `--allow-raise` flag.
- **Output Format**: Exit code and baseline summary or refusal diagnostic.
- **Brief Process**:
  - Call `write_baseline(allow_raise)`.
  - Print the summary on success or a stderr diagnostic on failure.
- **Helper Functions**: `write_baseline`, `fail`.

### `write_baseline(allow_raise) -> Result<String, String>`

- **Input Format**: Current directory, TOML thresholds, existing JSON caps, and the `--allow-raise` flag.
- **Output Format**: Summary string after writing `.file-sizes.json`, or a refusal error.
- **Brief Process**:
  - Preserve existing `generated` entries.
  - Prefer TOML limits, then existing JSON limits, then defaults.
  - Scan, keep only over-limit entries via `baseline_from_scan`, and save.
  - Unless `--allow-raise` is set, refuse with `raise_refusal` when any existing cap would grow; new and lowered caps pass.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `Config::load`, `scan_workspace`, `baseline_from_scan`, `raise_refusal`, `Config::save`.

### `fail(message) -> ExitCode`

- **Input Format**: Error message.
- **Output Format**: `ExitCode::FAILURE` after writing `agent-guard: <message>` to stderr.
- **Brief Process**:
  - Prefix the message with the binary name.
  - Write it to stderr and return the failure exit code.
- **Helper Functions**: None.
