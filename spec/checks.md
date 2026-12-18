# src/checks.rs

## Purpose

Runs architecture policy checks for the `CLAUDE.md` pointer, Markdown inside source directories, and 1:1 spec mirrors; collects errors and warnings without stopping early.

## Types

### `PolicyViolation`

- **Input Format**: Rule label, repository-relative path, and message.
- **Output Format**: One printable policy finding.
- **Brief Process**:
  - Store `rule`, `path`, and `message`.
  - Convert into a structured `Finding`.
- **Helper Functions**: `PolicyViolation::new`, `PolicyViolation::finding`.

### `PolicyReport`

- **Input Format**: Accumulated by the policy checks.
- **Output Format**: Separate `errors` and `warnings` lists.
- **Brief Process**:
  - Errors fail the check; warnings do not.
  - Provide separate push helpers for each list.
- **Helper Functions**: `push_error`, `push_warning`.

## Functions

### `run_policy_checks(root, config, changed) -> PolicyReport`

- **Input Format**: Workspace root, loaded `AgentGuardConfig`, and optional changed relative paths.
- **Output Format**: Combined errors and warnings from every policy check.
- **Brief Process**:
  - Resolve the effective app list.
  - Run pointer, pure-source, spec-mirror, and opt-in handoff checks with changed-file filtering.
  - Return the accumulated report.
- **Helper Functions**: `check_claude_pointer`, `check_source_markdown`, `check_spec_mirrors`, `check_handoff`, `is_selected`.

### `is_selected(changed, relative) -> bool`

- **Input Format**: Optional changed path set and relative path.
- **Output Format**: `true` when full scope or the path is changed.
- **Brief Process**:
  - Return `true` when `changed` is `None`.
  - Otherwise test membership in the changed path set.
- **Helper Functions**: None.

### `PolicyViolation::finding() -> Finding`

- **Input Format**: Stored rule, path, and message.
- **Output Format**: Structured `Finding` with rule, path, and message.
- **Brief Process**:
  - Clone the path into `Some(...)`.
  - Copy the rule and message into the finding.
- **Helper Functions**: `Finding::new`.

### `check_claude_pointer(root, enabled, changed, report)`

- **Input Format**: Workspace root, enforcement flag, changed path set, and report.
- **Output Format**: Adds an error for a missing or mismatched pointer.
- **Brief Process**:
  - Skip when disabled or when `CLAUDE.md` is outside the changed scope.
  - Read `CLAUDE.md` and trim whitespace.
  - Require exactly `CLAUDE_POINTER`.
- **Helper Functions**: `is_selected`.

### `check_source_markdown(root, apps, enabled, changed, report)`

- **Input Format**: Workspace root, app list, enforcement flag, changed path set, and report.
- **Output Format**: Adds one error per selected Markdown file inside a source directory.
- **Brief Process**:
  - Skip when the check is disabled.
  - Walk each app's `src_dir`.
  - Report unreadable directories and every selected `.md` file.
- **Helper Functions**: `collect_files`, `is_markdown`, `display_path`, `is_selected`.

### `check_spec_mirrors(root, apps, mode, changed, report)`

- **Input Format**: Workspace root, app list, spec mirror mode, changed path set, and report.
- **Output Format**: Adds missing-mirror findings as warnings or errors.
- **Brief Process**:
  - Skip when `mode` is `Off`; use errors only for `Error`.
  - Walk each app's `src_dir` and keep selected primary source files.
  - Require `<spec_dir>/<relative-path>.md` for each source file.
- **Helper Functions**: `collect_files`, `is_primary_source`, `display_path`, `push_spec`, `is_selected`.

### `check_handoff(root, enabled, changed, report)`

- **Input Format**: Workspace root, handoff enforcement flag, changed path set, and report.
- **Output Format**: Adds a `HANDOFF` error when an enabled handoff log is missing.
- **Brief Process**:
  - Skip when disabled or when `.agents/handoff.md` is outside the changed scope.
  - Report a missing `.agents/handoff.md` file.
- **Helper Functions**: `is_selected`.

### `push_spec(report, strict, violation)`

- **Input Format**: Report, strict flag, and one violation.
- **Output Format**: Pushes to errors when strict, otherwise to warnings.
- **Brief Process**:
  - Branch on the strict flag.
  - Call the matching report helper.
- **Helper Functions**: None.

### `collect_files(dir, out) -> Result<(), String>`

- **Input Format**: Directory to walk and an output vector.
- **Output Format**: Recursively appends regular files, or returns a readable error.
- **Brief Process**:
  - Read directory entries in OS order.
  - Recurse into directories and push regular files.
  - Ignore symlinks and report unreadable paths.
- **Helper Functions**: None.

### `is_markdown(path) -> bool`

- **Input Format**: One filesystem path.
- **Output Format**: `true` when the extension is `.md` in any case.
- **Brief Process**:
  - Read the extension and compare case-insensitively with `md`.
- **Helper Functions**: None.

### `is_primary_source(path) -> bool`

- **Input Format**: One filesystem path inside `src_dir`.
- **Output Format**: `true` when the file needs a mirrored spec.
- **Brief Process**:
  - Require a supported source extension and a non-hidden filename.
  - Exclude `test_*`, `*_test`, `*.test`, and `*.spec` names.
  - Exclude files under `test/` or `tests/` directories.
- **Helper Functions**: `is_source_extension`.

### `display_path(root, path) -> String`

- **Input Format**: Workspace root and an absolute or joined path.
- **Output Format**: Forward-slash repository-relative path, or `.` for the root.
- **Brief Process**:
  - Strip the workspace prefix when possible.
  - Normalize separators and handle the empty result.
- **Helper Functions**: None.
