# src/scanner.rs

## Purpose

Walks the workspace with `ignore::WalkBuilder` (so `.gitignore` is honored), measures supported source, Markdown, and other non-excluded text files, extracts function spans for supported languages, and records unsupported code extensions for conditional summary reporting.

## Types

### `ScanResult`

- **Input Format**: Accumulated by scanning.
- **Output Format**: `files`, `functions`, `markdown`, and `unsupported` maps.
- **Brief Process**:
  - Store non-blank line counts for every eligible non-Markdown text file.
  - Store function lengths keyed by `relative::name@line` for supported source files.
  - Store total line counts for Markdown files keyed by relative path.
  - Count unsupported code files by lowercase extension for the one-line summary.
- **Helper Functions**: None.

### `FunctionSpan`

- **Input Format**: Produced by `function_spans`.
- **Output Format**: Function `name`, 1-based `start_line`, and `lines` span.
- **Brief Process**:
  - Represent one detected function for the scanner and `count`.
  - Keep only spans with a positive length.
- **Helper Functions**: None.

## Functions

### `is_source_extension(extension) -> bool`

- **Input Format**: Lowercase or mixed-case file extension.
- **Output Format**: `true` when the extension is a supported source language.
- **Brief Process**:
  - Compare case-insensitively against `.rs`, `.php`, `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.mts`, `.astro`, and `.py`.
  - Used by scanning, `count`, assumption filtering, and the spec-mirror policy check.
- **Helper Functions**: None.

### `is_unsupported_code_extension(extension) -> bool`

- **Input Format**: Lowercase or mixed-case file extension.
- **Output Format**: `true` when the extension looks like code but has no function parser.
- **Brief Process**:
  - Reject supported source extensions, documented non-code text extensions, and excluded static/binary extensions.
  - Non-code text includes documentation/config files plus `.example`, `.rules`, `.webmanifest`, `.sh`, `.ps1`, `.lock`, and `.code-workspace`.
  - Accept remaining extensions such as `go`, `java`, and `vue`.
  - Used by `scan_file` to count unsupported files.
- **Helper Functions**: `is_source_extension`, `is_excluded_extension`.

### `scan_workspace(root, generated) -> ScanResult`

- **Input Format**: Workspace root and generated path map.
- **Output Format**: Populated `ScanResult`; walk errors and unreadable files are skipped.
- **Brief Process**:
  - Delegate to `scan_workspace_filtered` with no changed-file restriction.
- **Helper Functions**: `scan_workspace_filtered`.

### `workspace_walk(root) -> Walk`

- **Input Format**: Workspace root.
- **Output Format**: Ignore-aware walker honoring `.gitignore`, global and local excludes, and `keep_entry` directory skips.
- **Brief Process**:
  - Include hidden files, disable symlink following, and enable Git ignore sources.
  - Apply the shared `keep_entry` directory filter.
- **Helper Functions**: `keep_entry`.

### `scan_workspace_filtered(root, generated, changed) -> ScanResult`

- **Input Format**: Workspace root, generated path map, and optional set of changed relative paths.
- **Output Format**: Populated `ScanResult` for every visited eligible file.
- **Brief Process**:
  - Build an ignore-aware walker with `workspace_walk`.
  - Skip non-files, generated paths, unselected relative paths, lockfiles, minified assets, excluded extensions, and NUL-containing binaries.
  - Delegate every remaining UTF-8 text file to `scan_file`.
- **Helper Functions**: `workspace_walk`, `relative_path`, `scanned_extension`, `scan_file`.

### `scanned_extension(relative) -> Option<String>`

- **Input Format**: Repository-relative path.
- **Output Format**: Lowercase extension when the file should be measured, or `None` when skipped.
- **Brief Process**:
  - Return `None` for lockfiles (`*.lock`, `*-lock.*`, `*.lockb`, `go.sum`, `npm-shrinkwrap.json`, `gradle.lockfile`).
  - Return `None` for generated/minified assets containing `.min.`, `-min.`, `.bundle.`, or `.chunk.`.
  - Return `None` when the extension is in the excluded CSS, HTML, static asset, or binary list.
  - Return the lowercase extension otherwise, including Markdown, non-code text, source, and unsupported code extensions.
- **Helper Functions**: `is_lockfile`, `is_generated_asset`, `is_excluded_extension`, `file_name`.

### `scan_file(relative, extension, content, scan)`

- **Input Format**: Relative path, lowercase extension, file contents, and mutable result.
- **Output Format**: Mutates `ScanResult`.
- **Brief Process**:
  - Count total lines for `.md` and store them under `markdown`.
  - Count non-blank lines for every eligible non-Markdown text file, including unsupported code and non-code text.
  - Insert function spans for supported source extensions.
  - Increment `unsupported[extension]` for unsupported code extensions.
- **Helper Functions**: `is_source_extension`, `is_unsupported_code_extension`, `function_spans_from_lines`.

### `function_spans(extension, content) -> Vec<FunctionSpan>`

- **Input Format**: Source extension and full file contents.
- **Output Format**: Detected function spans in declaration order.
- **Brief Process**:
  - Split contents into lines and delegate to `function_spans_from_lines`.
  - Delegate line cleaning to `cleaner::clean_lines` before span collection.
- **Helper Functions**: `function_spans_from_lines`, `clean_lines`.

### `collect_brace_spans(cleaned, extension, spans)`

- **Input Format**: Cleaned lines, extension, and span buffer.
- **Output Format**: Appends brace-delimited function spans.
- **Brief Process**:
  - Detect Rust `fn`, JS/PHP `function`, arrow assignments, and JS-like methods including `mjs`, `cjs`, and `mts`.
  - Track braces from each declaration until depth returns to zero.
  - Skip declarations ending in `;` before an opening brace.
- **Helper Functions**: `function_name`, `keyword_name`, `find_keyword`, `arrow_assignment_name`, `assignment_index`, `last_identifier`, `method_name`, `is_identifier`, `is_reserved`, `brace_span`, `push_span`.

### `collect_python_spans(cleaned, spans)`

- **Input Format**: Cleaned Python lines and span buffer.
- **Output Format**: Appends indentation-derived function spans.
- **Brief Process**:
  - Detect `def` declarations outside stripped docstrings.
  - Scan forward while indentation is deeper than the declaration, ignoring whitespace-only docstring lines.
  - End the span at the first dedented code line or EOF.
- **Helper Functions**: `keyword_name`, `indentation`, `python_body_end`, `push_span`.

### `keep_entry(entry) -> bool`

- **Input Format**: One ignore walker entry.
- **Output Format**: `true` when the entry may be visited.
- **Brief Process**:
  - Allow every non-directory entry.
  - Reject directories named in `SKIPPED_DIRS`.
  - Shared by workspace scanning and directory counting.
- **Helper Functions**: None.

### `relative_path(root, path) -> Option<String>`

- **Input Format**: Workspace root and entry path.
- **Output Format**: Forward-slash repository-relative path, or `None` for the root itself.
- **Brief Process**:
  - Strip the workspace prefix and normalize path components.
  - Join components with `/`.
- **Helper Functions**: None.

## Detection Notes

- Supported source extensions: `.rs`, `.php`, `.ts`, `.tsx`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.mts`, `.astro`, `.py`.
- CSS, HTML, static assets, binaries, lockfiles, and generated/minified assets are excluded from line limits and workspace scanning.
- Text cleaning lives in `src/cleaner.rs`; Python triple-quoted docstrings preserve indentation and do not leak `#`, `//`, or mixed quotes into scanner state.
- Markdown uses total lines; other measured text files and source files use non-blank lines.
- Unsupported code extensions are measured for file limits and summarized as `INFO skipped <N> unsupported files (...)` in text mode when `--all` or `--verbose` is active.
- Function detection is a heuristic, not a full parser.
- Files listed in `generated` are skipped entirely.
