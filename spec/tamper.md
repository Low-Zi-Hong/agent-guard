# src/tamper.rs

## Purpose

Compares current `.file-sizes.json` caps and `agent-guard.toml` policy/thresholds against a Git reference (`HEAD` by default), fails tampering with `cap_raised`, `cap_added`, `limit_raised`, or `config_loosened`, ignores `AGENT_GUARD_ALLOW_RAISE=1` in CI with an INFO line, and blocks `baseline` from capping files absent from `HEAD` or above their `HEAD` line count unless `--allow-raise` is passed.

## Functions

### `head_files(root) -> Option<BTreeSet<String>>`

- **Input Format**: Workspace root.
- **Output Format**: Tracked file paths in the `HEAD` tree, or `None` when `HEAD` cannot be resolved.
- **Brief Process**:
  - Run `git ls-tree -r --name-only HEAD` in the workspace root.
  - Collect trimmed non-empty lines into a set.
  - Return `None` when the Git command fails, causing all tamper checks to skip.
- **Helper Functions**: `git_lines`.

### `check_cap_raises(root, base, toml_config, agent_present, errors, infos)`

- **Input Format**: Workspace root, optional `--base` ref, loaded TOML config, TOML presence flag, error buffer, and INFO buffer.
- **Output Format**: Appends structured tamper findings to `errors` and INFO lines to `infos`.
- **Brief Process**:
  - Resolve `HEAD` files; return early when there is no `HEAD`.
  - Compare `.file-sizes.json` against `<ref>:.file-sizes.json` (default `HEAD`).
  - Return when `agent-guard.toml` is absent in the workspace.
  - Compare TOML policy fields against `<ref>:agent-guard.toml` for loosening, regardless of the allow-raise override.
  - Compare `max_*` thresholds only when `allow_raise_env` returns false.
- **Helper Functions**: `head_files`, `check_baseline_tamper`, `check_config_loosening`, `allow_raise_env`, `check_limit_raises`.

### `check_baseline_tamper(root, reference, head, errors)`

- **Input Format**: Workspace root, Git reference, `HEAD` file set, and output list.
- **Output Format**: Appends `cap_raised` and `cap_added` findings.
- **Brief Process**:
  - Load the reference `.file-sizes.json` (default empty when absent or invalid).
  - Load the current `.file-sizes.json`; skip when missing or invalid.
  - Push every `cap_raises` finding for raised existing caps.
  - Push a `cap_added` finding for each new cap key whose source path is absent from `HEAD`.
- **Helper Functions**: `previous_config`, `new_cap_keys`, `cap_source_path`, `cap_added_finding`, `cap_raises`.

### `new_cap_keys(previous, current) -> Vec<String>` and `collect_new_keys(previous, current, keys)`

- **Input Format**: Previous and current cap maps for files, functions, and markdown.
- **Output Format**: Keys present in current caps but absent from previous caps.
- **Brief Process**:
  - Iterate current keys in deterministic map order.
  - Push keys missing from the previous map.
  - Cover file, function, and markdown maps.
- **Helper Functions**: None.

### `cap_source_path(key) -> String`

- **Input Format**: One cap key (`path` or `path::name@line`).
- **Output Format**: Repository-relative source file path.
- **Brief Process**:
  - Strip the `::...` suffix when present.
  - Return the key unchanged otherwise.
- **Helper Functions**: None.

### `cap_added_finding(key) -> Finding`

- **Input Format**: One new cap key whose source file is absent from `HEAD`.
- **Output Format**: `FAIL .file-sizes.json:1 cap_added 1/0 → remove the cap; new files must stay within limits`.
- **Brief Process**:
  - Derive the source path from the key.
  - Build the `CAP ADDED` finding with the exact terse diagnostic.
- **Helper Functions**: `cap_source_path`, `Diagnostic::new`.

### `check_config_loosening(root, reference, current, errors)`

- **Input Format**: Workspace root, Git reference, current TOML config, and output list.
- **Output Format**: Appends one `config_loosened` finding per loosened policy field.
- **Brief Process**:
  - Load the reference TOML config, defaulting when absent or invalid.
  - Compute loosened field names with `config_loosenings`.
  - Push a `config_loosened_finding` for each field.
- **Helper Functions**: `previous_toml`, `config_loosenings`, `config_loosened_finding`.

### `config_loosenings(previous, current) -> Vec<&'static str>`

- **Input Format**: Previous and current `AgentGuardConfig` values.
- **Output Format**: Field names that were loosened, in fixed field order.
- **Brief Process**:
  - Flag `line_length_mode`, `forbidden_paths_mode`, and `spec_mirror_mode` only when previous was `error` and current is not `error`; tightening passes and `warn` to `off` is unchanged.
  - Flag `forbidden_paths_allow` and `line_length_ignore` when current adds an entry absent from previous.
  - Flag `pointer_files` when current removes an entry present in previous.
  - Flag `enforce_claude_pointer` when it changes from `true` to `false`.
- **Helper Functions**: `loosened`, `has_added`, `has_removed`.

### `loosened(previous_was_error, current_is_error) -> bool`

- **Input Format**: Previous and current "is error mode" booleans.
- **Output Format**: `true` only for an `error` to non-`error` transition.
- **Brief Process**:
  - Return previous flag and not current flag.
- **Helper Functions**: None.

### `has_added(previous, current) -> bool` and `has_removed(previous, current) -> bool`

- **Input Format**: Previous and current string lists.
- **Output Format**: Whether current has an entry absent from previous, or previous has an entry absent from current.
- **Brief Process**:
  - Build a `BTreeSet` of string slices for one side.
  - Scan the other side for a missing entry.
- **Helper Functions**: None.

### `config_loosened_finding(field) -> Finding`

- **Input Format**: Loosened field name.
- **Output Format**: `FAIL agent-guard.toml:1 config_loosened 1/0 → revert <field> in agent-guard.toml or obtain owner approval`.
- **Brief Process**:
  - Build the `CONFIG LOOSENED` finding pointing at `agent-guard.toml`.
  - Attach the `config_loosened` diagnostic with actual `1`, limit `0`, and revert hint.
- **Helper Functions**: `Diagnostic::new`.

### `allow_raise_env(infos) -> bool` and `ci_env() -> bool`

- **Input Format**: Process environment and INFO buffer; `ci_env` reads `CI` and `GITHUB_ACTIONS`.
- **Output Format**: `true` only when `AGENT_GUARD_ALLOW_RAISE=1` outside CI; `ci_env` returns true when either CI variable equals `true`.
- **Brief Process**:
  - Reject any value other than exact `1`.
  - Detect CI when `CI=true` or `GITHUB_ACTIONS=true`.
  - In CI push `INFO ALLOW_RAISE ignored in CI` and return false; otherwise return true.
- **Helper Functions**: `ci_env`.

### `check_limit_raises(root, reference, current, errors)`

- **Input Format**: Workspace root, Git reference, current TOML config, and output list.
- **Output Format**: Appends `limit_raised` findings for raised `max_*` fields.
- **Brief Process**:
  - Load the reference `agent-guard.toml`, defaulting to standard thresholds when absent.
  - Compare `max_file_lines`, `max_function_lines`, `max_markdown_lines`, and `max_line_length`.
  - Push one finding per raised field with current and previous values.
- **Helper Functions**: `previous_toml`, `limit_raises`, `limit_raised_finding`.

### `limit_raises(previous, current)` and `limit_raised(field, old, new) -> bool`

- **Input Format**: Previous and current TOML configs, or one threshold field and previous/current values.
- **Output Format**: Raised field tuples, or whether one field was raised.
- **Brief Process**:
  - Treat `new > old` as raised for every threshold.
  - Also treat `max_line_length` changing from a positive value to `0` (unlimited) as raised.
  - Filter the four threshold fields in fixed order.
- **Helper Functions**: None.

### `limit_raised_finding(field, old, new) -> Finding`

- **Input Format**: Field name and previous/current threshold values.
- **Output Format**: `FAIL agent-guard.toml:1 limit_raised <new>/<old> → revert <field> or set AGENT_GUARD_ALLOW_RAISE=1`.
- **Brief Process**:
  - Build the `LIMIT RAISED` finding with the TOML path and detail message.
  - Attach the `limit_raised` diagnostic with current/previous numbers.
- **Helper Functions**: `Diagnostic::new`.

### `baseline_head_raise_refusal(root, candidate) -> Option<String>`

- **Input Format**: Workspace root and candidate baseline.
- **Output Format**: `raise_refusal` message when `HEAD` has a lower cap, otherwise `None`.
- **Brief Process**:
  - Read `HEAD:.file-sizes.json`; skip when absent or invalid.
  - Delegate to `raise_refusal` against the candidate baseline.
- **Helper Functions**: `git_raw`, `raise_refusal`.

### `baseline_new_file_refusal(root, previous, candidate) -> Option<String>`

- **Input Format**: Workspace root, optional previous baseline, and candidate baseline.
- **Output Format**: Refusal message naming blocked new-file or above-`HEAD` caps, or `None`.
- **Brief Process**:
  - Resolve `HEAD` files; skip when there is no `HEAD`.
  - First collect new cap keys whose source path is absent from `HEAD`; sort, deduplicate, and return the absent-file refusal when any exist.
  - Then collect new cap keys whose `HEAD` source exists and candidate cap exceeds its `HEAD` line count; return the above-line-count refusal when any exist.
  - End both refusals with `pass --allow-raise to override`.
- **Helper Functions**: `collect_blocked`, `collect_above_head`, `has_cap`, `cap_source_path`, `head_files`, `head_line_count`.

### `collect_above_head(current, previous, root, blocked)`

- **Input Format**: Current cap map, optional previous baseline, workspace root, and blocked list.
- **Output Format**: Pushes `{source} ({cap} > {lines})` for new caps above `HEAD` line counts.
- **Brief Process**:
  - Skip caps already present in the previous baseline.
  - Derive source path and read its `HEAD` line count; skip when absent from `HEAD`.
  - Push a formatted block when the cap exceeds that line count.
- **Helper Functions**: `has_cap`, `cap_source_path`, `head_line_count`.

### `head_line_count(root, source) -> Option<usize>`

- **Input Format**: Workspace root and repository-relative source path.
- **Output Format**: `HEAD` line count, or `None` when `git show HEAD:<source>` fails.
- **Brief Process**:
  - Read raw content with `git show HEAD:<source>`.
  - Count total lines for `.md` files.
  - Count non-blank lines for all other source files.
- **Helper Functions**: `git_raw`.

### `collect_blocked(current, previous, head, blocked)` and `has_cap(config, key) -> bool`

- **Input Format**: Current cap map, optional previous baseline, `HEAD` file set, blocked list, or a config and key.
- **Output Format**: Pushes new caps whose source path is absent from `HEAD`; `has_cap` reports whether any cap map contains the key.
- **Brief Process**:
  - Skip keys already capped in the previous baseline.
  - Derive the source path and push it when not present in `HEAD`.
  - Check files, functions, and markdown maps in `has_cap`.
- **Helper Functions**: `cap_source_path`.
