# src/checks.rs

## Purpose

Runs architecture policy checks for configured pointer files, Markdown inside source directories, 1:1 spec mirrors plus spec cleanliness, the opt-in handoff log, and Git-tracked forbidden paths; collects errors, warnings, and INFO lines without stopping early and attaches terse text diagnostics.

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
- **Output Format**: Separate `errors`, `warnings`, and `infos` lists.
- **Brief Process**:
  - Errors fail the check; warnings and INFO lines do not.
  - Provide separate push helpers for each list.
- **Helper Functions**: `push_error`, `push_warning`, `push_info`.

## Functions

### `run_policy_checks(root, config, changed) -> PolicyReport`

- **Input Format**: Workspace root, loaded `AgentGuardConfig`, and optional changed relative paths.
- **Output Format**: Combined errors and warnings from every policy check.
- **Brief Process**:
  - Resolve the effective app list.
  - Run pointer, pure-source, spec-mirror/cleanliness, and opt-in handoff checks with changed-file filtering.
  - Run the forbidden-path check for the whole tracked tree and collect any INFO lines.
  - Return the accumulated report.
- **Helper Functions**: `check_pointer_files`, `check_source_markdown`, `check_spec_mirrors`, `check_handoff`, `crate::forbidden::check`, `is_selected`.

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

### `check_pointer_files(root, config, changed, report)` and `check_pointer_file(root, relative, report)`

- **Input Format**: Workspace root, loaded config, changed path set, report, and one configured pointer file.
- **Output Format**: Adds `claude_pointer 0/1` for `CLAUDE.md` or `pointer_file 0/1` for other listed files, with exact one-line pointer requirement.
- **Brief Process**:
  - Iterate `effective_pointer_files()`, which is empty when legacy `enforce_claude_pointer = false`.
  - Skip files outside the changed scope.
  - Read and trim each listed file; require exactly `CLAUDE_POINTER`.
  - Keep the legacy `CLAUDE.md` rule label and hint unchanged.
- **Helper Functions**: `AgentGuardConfig::effective_pointer_files`, `is_selected`, `read_to_string`, `PolicyViolation::with_diagnostic`, `Diagnostic::new`.

### `check_source_markdown(root, apps, enabled, changed, report)`

- **Input Format**: Workspace root, app list, enforcement flag, changed path set, and report.
- **Output Format**: Emits `md_in_src 1/0` for Markdown in source directories and `src_unreadable 0/1` only when an existing directory cannot be read.
- **Brief Process**:
  - Skip when the check is disabled.
  - Skip each app whose `src_dir` does not exist; missing paths never produce findings.
  - Walk each existing app `src_dir`.
  - Report unreadable existing directories with `src_unreadable` and every selected `.md` file with `md_in_src`.
  - Use hint `move markdown out of source directory`.
- **Helper Functions**: `collect_files`, `is_markdown`, `display_path`, `is_selected`, `Diagnostic::new`.

### `check_spec_mirrors(root, apps, mode, changed, report)`

- **Input Format**: Workspace root, app list, spec mirror mode, changed path set, and report.
- **Output Format**: Adds `spec_mirror 0/1` findings as `WARN` or `FAIL` with `create <spec_path> with In/Out/Flow contract`, plus non-blocking missing-source warnings.
- **Brief Process**:
  - Skip when `mode` is `Off`; use errors only for `Error`.
  - For a missing app `src_dir`, emit `WARN apps.<name> src_dir '<dir>' not found → human: edit [[apps]] in agent-guard.toml (agents must not edit it)` and skip that app.
  - Walk each app's `src_dir` and keep selected primary source files.
  - Require `<spec_dir>/<relative-path>.md` for each source file.
  - Report unreadable existing source directories as `spec_error 0/1`.
  - Run spec cleanliness (`check_spec_cleanliness`) for each app only when the mode is not `Off`.
- **Helper Functions**: `collect_files`, `is_primary_source`, `missing_source_violation`, `check_spec_cleanliness`, `display_path`, `push_spec`, `is_selected`, `Diagnostic::new`.

### `missing_source_violation(app, label) -> PolicyViolation`

- **Input Format**: One configured app and its repository-relative missing source path.
- **Output Format**: Warning violation carrying the exact `apps.<name> src_dir '<dir>' not found` raw lead and human-only edit hint.
- **Brief Process**:
  - Build the config key `apps.<name>` and missing `src_dir` message.
  - Attach a `Diagnostic` with raw lead text and hint `human: edit [[apps]] in agent-guard.toml (agents must not edit it)`.
  - Keep JSON findings structured while text output uses the raw lead.
- **Helper Functions**: `Diagnostic::new`, `Diagnostic::with_raw`, `PolicyViolation::with_diagnostic`.

### `check_spec_cleanliness(root, app, strict, changed, report)`

- **Input Format**: Workspace root, one app, strict flag, changed path set, and report.
- **Output Format**: Emits `spec_orphan 1/0` (WARN or FAIL per mode) for orphan specs and `spec_stub <n>/5` (always WARN) for stubs with fewer than five non-blank lines.
- **Brief Process**:
  - Skip when the spec directory is missing; recursively collect and sort spec files.
  - Ignore files outside changed scope and anything that is not `.md` (including `.gitkeep`).
  - Report an orphan when no supported source file shares the spec stem under `src_dir`.
  - Report a stub when the Markdown file has fewer than five non-blank lines.
- **Helper Functions**: `collect_files`, `has_matching_source`, `display_path`, `is_markdown`, `is_selected`, `push_spec`, `Diagnostic::new`.

### `has_matching_source(source_dir, spec_relative) -> bool`

- **Input Format**: Source directory and spec path relative to the spec directory.
- **Output Format**: `true` when a sibling source file with the same stem and a supported extension exists.
- **Brief Process**:
  - Strip the `.md` extension and resolve the matching parent under `source_dir`.
  - Read the target source directory and compare each regular file's stem and extension.
  - Require the extension to pass `is_source_extension`.
- **Helper Functions**: `fs::read_dir`, `is_source_extension`.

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
