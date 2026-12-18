# src/checks.rs

## Purpose

Runs architecture policy checks for the `CLAUDE.md` pointer, Markdown inside source directories, 1:1 spec mirrors, and the opt-in handoff log; collects errors and warnings without stopping early and attaches terse text diagnostics.

## Types

### `PolicyViolation`

- **Input Format**: Rule label, repository-relative path, message, and optional `Diagnostic`.
- **Output Format**: One printable policy finding for JSON and text reports.
- **Brief Process**:
  - Store `rule`, `path`, `message`, and optional diagnostic metadata.
  - Allow callers to attach exact text-contract fields with `with_diagnostic`.
  - Convert into a structured `Finding` while preserving JSON fields unchanged.
- **Helper Functions**: `PolicyViolation::new`, `PolicyViolation::with_diagnostic`, `PolicyViolation::finding`.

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

### `PolicyViolation::with_diagnostic(diagnostic) -> Self`

- **Input Format**: One text-contract `Diagnostic`.
- **Output Format**: Policy violation carrying terse text metadata.
- **Brief Process**:
  - Store the diagnostic alongside rule, path, and message.
  - Keep the JSON-facing fields unchanged.
  - Return the updated violation for builder-style chaining.
- **Helper Functions**: None.

### `PolicyViolation::finding() -> Finding`

- **Input Format**: Stored rule, path, message, and optional diagnostic.
- **Output Format**: Structured `Finding` with unchanged JSON fields plus optional text metadata.
- **Brief Process**:
  - Clone the path into `Some(...)` and copy rule and message.
  - Attach a cloned `Diagnostic` when present.
  - Leave JSON serialization unchanged because diagnostics are skipped in JSON.
- **Helper Functions**: `Finding::new`, `Finding::with_diagnostic`.

### `check_claude_pointer(root, enabled, changed, report)`

- **Input Format**: Workspace root, enforcement flag, changed path set, and report.
- **Output Format**: Adds `CLAUDE.md:1 claude_pointer 0/1` error text with hint `write the exact one-line pointer to CLAUDE.md`.
- **Brief Process**:
  - Skip when disabled or when `CLAUDE.md` is outside the changed scope.
  - Read `CLAUDE.md` and trim whitespace.
  - Require exactly `CLAUDE_POINTER`.
- **Helper Functions**: `is_selected`, `Diagnostic::new`.

### `check_source_markdown(root, apps, enabled, changed, report)`

- **Input Format**: Workspace root, app list, enforcement flag, changed path set, and report.
- **Output Format**: Emits `md_in_src 1/0` for Markdown in source directories and `src_error 0/1` for unreadable directories.
- **Brief Process**:
  - Skip when the check is disabled.
  - Walk each app's `src_dir`.
  - Report unreadable directories and every selected `.md` file with `md_in_src`.
  - Use hint `move markdown out of source directory`.
- **Helper Functions**: `collect_files`, `is_markdown`, `display_path`, `is_selected`, `Diagnostic::new`.

### `check_spec_mirrors(root, apps, mode, changed, report)`

- **Input Format**: Workspace root, app list, spec mirror mode, changed path set, and report.
- **Output Format**: Adds `spec_mirror 0/1` findings as `WARN` or `FAIL` with `create <spec_path> with In/Out/Flow contract`.
- **Brief Process**:
  - Skip when `mode` is `Off`; use errors only for `Error`.
  - Walk each app's `src_dir` and keep selected primary source files.
  - Require `<spec_dir>/<relative-path>.md` for each source file.
  - Report unreadable source directories as `spec_error 0/1`.
- **Helper Functions**: `collect_files`, `is_primary_source`, `display_path`, `push_spec`, `is_selected`, `Diagnostic::new`.

### `check_handoff(root, enabled, changed, report)`

- **Input Format**: Workspace root, handoff enforcement flag, changed path set, and report.
- **Output Format**: Adds `handoff 0/1` error text for a missing `.agents/handoff.md`.
- **Brief Process**:
  - Skip when disabled or when `.agents/handoff.md` is outside the changed scope.
  - Report a missing `.agents/handoff.md` file with hint `create .agents/handoff.md or set enforce_handoff = false`.
- **Helper Functions**: `is_selected`, `Diagnostic::new`.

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
