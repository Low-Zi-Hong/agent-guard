# src/tamper.rs

## Purpose

Compares current `.file-sizes.json` caps and `agent-guard.toml` `max_*` thresholds against a Git reference (`HEAD` by default), fails tampering with `cap_raised`, `cap_added`, or `limit_raised`, and blocks `baseline` from capping new files absent from `HEAD` unless `--allow-raise` is passed.

## Functions

### `head_files(root) -> Option<BTreeSet<String>>`

- **Input Format**: Workspace root.
- **Output Format**: Tracked file paths in the `HEAD` tree, or `None` when `HEAD` cannot be resolved.
- **Brief Process**:
  - Run `git ls-tree -r --name-only HEAD` in the workspace root.
  - Collect trimmed non-empty lines into a set.
  - Return `None` when the Git command fails, causing all tamper checks to skip.
- **Helper Functions**: `git_lines`.

### `check_cap_raises(root, base, toml_config, agent_present, errors)`

- **Input Format**: Workspace root, optional `--base` ref, loaded TOML config, TOML presence flag, and output list.
- **Output Format**: Appends structured tamper findings to `errors`.
- **Brief Process**:
  - Resolve `HEAD` files; return early when there is no `HEAD`.
  - Compare `.file-sizes.json` against `<ref>:.file-sizes.json` (default `HEAD`).
  - Compare `max_*` thresholds against `<ref>:agent-guard.toml` unless `AGENT_GUARD_ALLOW_RAISE=1`.
  - Skip the `max_*` comparison when `agent-guard.toml` is absent in the workspace.
- **Helper Functions**: `head_files`, `check_baseline_tamper`, `check_limit_raises`, `allow_raise_env`.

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

### `allow_raise_env() -> bool`

- **Input Format**: Process environment.
- **Output Format**: `true` only when `AGENT_GUARD_ALLOW_RAISE=1`.
- **Brief Process**:
  - Read the environment variable.
  - Compare the value exactly with `1`.
- **Helper Functions**: None.

### `check_limit_raises(root, reference, current, errors)`

- **Input Format**: Workspace root, Git reference, current TOML config, and output list.
- **Output Format**: Appends `limit_raised` findings for any increased `max_*` field.
- **Brief Process**:
  - Load the reference `agent-guard.toml`, defaulting to standard thresholds when absent.
  - Compare `max_file_lines`, `max_function_lines`, `max_markdown_lines`, and `max_line_length`.
  - Push one finding per increased field with actual/previous values and revert hint.
- **Helper Functions**: `previous_toml`, `limit_raises`, `limit_raised_finding`.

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
- **Output Format**: Refusal message naming blocked new files, or `None`.
- **Brief Process**:
  - Resolve `HEAD` files; skip when there is no `HEAD`.
  - Find candidate cap keys absent from the previous baseline whose source path is absent from `HEAD`.
  - Deduplicate and sort blocked paths.
  - Return a message ending with `pass --allow-raise to override`.
- **Helper Functions**: `collect_blocked`, `has_cap`, `cap_source_path`, `head_files`.
