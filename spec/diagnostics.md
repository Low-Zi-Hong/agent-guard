# src/diagnostics.rs

## Purpose

Defines the shared terse diagnostic contract for `agent-guard check`, renders findings as `<LEVEL> <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>`, prints the text report with zero-file, conditional skip, INFO, and assumption summaries, and counts non-blocking `[ASSUMPTION]` observations in eligible source code files for incremental and full scans.

## Constants

### `ASSUMPTION_TAG`

- **Input Format**: Compile-time string constant.
- **Output Format**: Literal marker `[ASSUMPTION]` searched by the observation layer.
- **Brief Process**:
  - Match the exact bracketed tag written by contributors and agents.
  - Reused by text counting, file scanning, diff scanning, and the INFO line.
- **Helper Functions**: None.

## Types

### `Diagnostic`

- **Input Format**: Resolved path, 1-based line, rule identifier, actual count, limit count, fix hint, and optional raw lead text.
- **Output Format**: Structured fields rendered into one terse diagnostic line or a raw-lead warning line.
- **Brief Process**:
  - Store path, line, rule ID, actual/limit pair, hint, optional additional-finding count, and optional raw lead.
  - Render `LEVEL` passed by the caller so errors become `FAIL` and warnings become `WARN`.
  - Use the standard layout unless a raw lead is set, then render `LEVEL <raw> → <hint>`.
  - Insert ` (+N more)` between the ratio and arrow only when `more` is present and greater than zero.
  - Keep rendering independent from JSON serialization.
- **Helper Functions**: `Diagnostic::new`, `Diagnostic::with_more`, `Diagnostic::with_raw`, `Diagnostic::render`.

## Functions

### `Diagnostic::new(path, line, rule_id, actual, limit, hint) -> Self`

- **Input Format**: Display path, 1-based line, rule ID, actual count, limit count, and fix hint.
- **Output Format**: Populated `Diagnostic`.
- **Brief Process**:
  - Convert string-like inputs into owned strings.
  - Store the numeric line, actual, and limit fields.
- **Helper Functions**: None.

### `Diagnostic::with_more(more) -> Self`

- **Input Format**: Additional hidden finding count.
- **Output Format**: Updated `Diagnostic` carrying `Some(more)`.
- **Brief Process**:
  - Store the count for text rendering.
  - Return the diagnostic for builder-style chaining.
- **Helper Functions**: None.

### `Diagnostic::with_raw(raw) -> Self`

- **Input Format**: Preformatted lead text such as `apps.<name> src_dir '<dir>' not found`.
- **Output Format**: Updated `Diagnostic` carrying `Some(raw)`.
- **Brief Process**:
  - Store the raw lead for text rendering.
  - Return the diagnostic for builder-style chaining.
- **Helper Functions**: None.

### `Diagnostic::render(level) -> String`

- **Input Format**: Diagnostic fields and a level label (`FAIL`, `WARN`, or another caller-supplied level).
- **Output Format**: `<LEVEL> <path>:<line> <rule_id> <actual>/<limit>[ (+<more> more)] → <fix_hint>`, or `<LEVEL> <raw> → <fix_hint>` when `raw` is set.
- **Brief Process**:
  - If `raw` is set, emit the level, raw lead, Unicode arrow, and hint.
  - Otherwise format the level, path, 1-based line, rule ID, and actual/limit pair.
  - When `more` is present and positive, append ` (+N more)` before the arrow; omit the suffix for zero or absent counts.
  - Append the Unicode arrow and fix hint.
- **Helper Functions**: None.

### `format_finding(level, finding) -> String`

- **Input Format**: Level label and one `Finding`.
- **Output Format**: One rendered diagnostic line.
- **Brief Process**:
  - Use the finding's attached `Diagnostic` when present.
  - Otherwise build a readable fallback from the finding rule, path, and legacy hint mapping.
  - Render with the requested level.
- **Helper Functions**: `fallback_diagnostic`, `fallback_rule`, `Diagnostic::render`.

### `assumption_line(count) -> Option<String>`

- **Input Format**: Number of counted `[ASSUMPTION]` tags.
- **Output Format**: `Some` INFO line when positive, otherwise `None`.
- **Brief Process**:
  - Return `None` for zero observations so passing stdout stays strictly `OK` and stderr stays empty.
  - Format `INFO assumptions <N> → list and confirm each [ASSUMPTION] in your final report`.
  - Append the line at the very end in text mode only; never carry an exit-code decision.
- **Helper Functions**: None.

### `skipped_line(unsupported) -> Option<String>`

- **Input Format**: Map of lowercase unsupported code extensions to file counts.
- **Output Format**: One `INFO skipped <N> unsupported files (<extension breakdown>)` line, or `None` when empty.
- **Brief Process**:
  - Sum all counts and return `None` when zero.
  - Render each extension as `.<ext> ×<count>` in map iteration order.
  - Join entries with `, ` inside parentheses.
- **Helper Functions**: None.

### `print_report(errors, warnings, assumptions, empty_incremental, unsupported, infos, show_skipped) -> ExitCode`

- **Input Format**: Collected error and warning findings, observed assumption count, empty-incremental flag, unsupported-file counts by extension, extra INFO lines, and skip-summary visibility flag.
- **Output Format**: `0` when no errors exist, otherwise `1`; stdout is strictly `OK` on success; diagnostics and INFO summaries go to stderr.
- **Brief Process**:
  - Print each warning to stderr as `WARN <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>`.
  - On success print `OK` to stdout; emit `INFO 0 files checked; use --all in CI` to stderr when a clean incremental scan selected zero files.
  - On failure print each `FAIL` line to stderr and return failure.
  - Append supplied `infos` lines, then `skipped_line` only when `show_skipped` is true, and finally `assumption_line` to stderr without changing the exit code.
  - Keep JSON output unchanged because `print_report` is used only in text mode.
- **Helper Functions**: `format_finding`, `skipped_line`, `assumption_line`.

### `fallback_diagnostic(finding)` and `fallback_rule(rule)`

- **Input Format**: One finding without attached diagnostic metadata, or its legacy rule label.
- **Output Format**: Best-effort `Diagnostic` and rule-ID/fix-hint pair.
- **Brief Process**:
  - Use the finding path, falling back to the rule label.
  - Map stale-cap, pointer, forbidden, policy, line-length, scope, and fallback rule names to terse IDs and hints.
  - Map `LINE LENGTH` to `line_length` with the `split the line; do not minify` hint.
  - Default unknown rules to `check` / `fix the reported issue`.
- **Helper Functions**: `Diagnostic::new`.

### `is_excluded_from_assumption_scan(relative) -> bool`

- **Input Format**: Repository-relative path with either separator style.
- **Output Format**: `true` when assumption scanning skips the path.
- **Brief Process**:
  - Normalize separators, strip leading `./`, and reject empty paths.
  - Exclude `agent-guard.toml`, `.file-sizes.json`, `.agents/`, `.agents.exm/`, `spec/`, `docs/`, and `tests/`.
  - Exclude all Markdown files and any extension not accepted by `is_source_extension`.
  - **Scope boundary**: This exclusion list is only for assumption scans; future ownership checks such as `governance_lock` (detecting edits to `.agents/`, `agent-guard.toml`, `.file-sizes.json`) MUST be implemented separately and MUST NOT reuse this exclusion list.
- **Helper Functions**: `is_excluded_assumption_directory`, `is_source_extension`.

### `is_excluded_assumption_directory(name) -> bool`

- **Input Format**: One normalized path component.
- **Output Format**: `true` when the component names a directory excluded from assumption scans.
- **Brief Process**:
  - Compare case-insensitively against `.agents`, `.agents.exm`, `spec`, `docs`, and `tests`.
  - Return `true` only for exact component matches so unrelated names remain scannable.
  - Keep this helper private to assumption filtering; do not reuse it for governance ownership checks.
- **Helper Functions**: None.

### `count_assumptions_in_file(path) -> usize`

- **Input Format**: Filesystem path to one candidate file already accepted by assumption filtering.
- **Output Format**: Number of literal `[ASSUMPTION]` occurrences, or `0` when unreadable or non-UTF-8.
- **Brief Process**:
  - Read the file as UTF-8 text.
  - Delegate counting to `count_assumptions_in_text`.
  - Treat read failures as non-fatal and skip the file.
- **Helper Functions**: `count_assumptions_in_text`.

### `count_assumptions_in_text(text) -> usize`

- **Input Format**: UTF-8 text content.
- **Output Format**: Number of literal tag occurrences.
- **Brief Process**:
  - Count every non-overlapping `[ASSUMPTION]` match.
- **Helper Functions**: None.

### `count_assumptions_in_workspace(root) -> usize`

- **Input Format**: Workspace root used for full scans (`--all` and non-Git fallback).
- **Output Format**: Total observation count across eligible source files.
- **Brief Process**:
  - Walk with `ignore::WalkBuilder`, honoring `.gitignore` and `keep_entry` skipped directories.
  - Skip non-files and any path rejected by `is_excluded_from_assumption_scan`.
  - Read each remaining source file and add its tag count; silently skip unreadable files.
- **Helper Functions**: `keep_entry`, `relative_path`, `is_excluded_from_assumption_scan`, `count_assumptions_in_file`.

### `count_added_assumptions(diff) -> usize`

- **Input Format**: Unified Git diff output from `git diff --unified=0 --no-color HEAD`, covering staged and unstaged changes.
- **Output Format**: Number of `[ASSUMPTION]` tags on added lines of eligible source files.
- **Brief Process**:
  - Reset file state on each `diff --git` header and parse the `+++ b/<path>` target while outside hunks.
  - Track hunk state from `@@` markers so only added `+` lines are inspected.
  - Ignore `/dev/null` targets, paths rejected by `is_excluded_from_assumption_scan`, and deleted/context lines.
  - Count tags inside each added line's payload.
- **Helper Functions**: `parse_plus_header`, `is_excluded_from_assumption_scan`.

### `parse_plus_header(rest)` and `relative_path(root, path)`

- **Input Format**: `+++` header suffix or workspace root plus path.
- **Output Format**: Normalized repository-relative forward-slash path, or `None`.
- **Brief Process**:
  - Return `None` for `/dev/null`.
  - Strip quotes and the `b/` prefix from diff headers and normalize separators.
  - Build `/`-joined relative paths for workspace entries.
- **Helper Functions**: None.

## Filtering Contract

- Only supported source files from `scanner::SOURCE_EXTENSIONS` are eligible for `[ASSUMPTION]` counts.
- `spec/`, `docs/`, `tests/`, Markdown files, `.agents/`, `.agents.exm/`, `agent-guard.toml`, and `.file-sizes.json` are ignored.
- Incremental scans count added `+` diff lines and untracked eligible source files; `--all` scans all eligible source files in the workspace.
- Incremental diff filtering selects only which files observation scanning inspects; size and function limits are evaluated separately against full file content.
