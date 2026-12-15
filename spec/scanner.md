# src/scanner.rs

## Purpose

Walks the workspace with `ignore::WalkBuilder` (so `.gitignore` is honored), measures source and markdown files, and extracts function spans.

## Types

### `ScanResult`

- **Input Format**: Accumulated by scanning.
- **Output Format**: `files`, `functions`, and `markdown` maps from relative path or key to line count.
- **Brief Process**:
  - Store non-blank source line counts.
  - Store function lengths keyed by `relative::name@line`.
  - Store total markdown line counts.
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
  - Compare case-insensitively against the supported extension list.
  - Used by the scanner and the spec-mirror policy check.
- **Helper Functions**: None.

### `scan_workspace(root, generated) -> ScanResult`

- **Input Format**: Workspace root and generated path map.
- **Output Format**: Populated `ScanResult`; walk errors and unreadable files are skipped.
- **Brief Process**:
  - Build a hidden-inclusive walker with Git ignore filters.
  - Filter out common vendor/build directories and symlinks.
  - Skip `generated` paths and unsupported extensions.
  - Read UTF-8 text files and delegate to `scan_file`.
- **Helper Functions**: `keep_entry`, `relative_path`, `file_extension`, `scan_file`.

### `scan_file(relative, extension, content, scan)`

- **Input Format**: Relative path, lowercase extension, file contents, and mutable result.
- **Output Format**: Mutates `ScanResult`.
- **Brief Process**:
  - Count total lines for `.md` and store them under `markdown`.
  - Count non-blank lines for supported source files.
  - Convert `function_spans_from_lines` results into `relative::name@line` entries.
- **Helper Functions**: `function_spans_from_lines`.

### `function_spans(extension, content) -> Vec<FunctionSpan>`

- **Input Format**: Source extension and full file contents.
- **Output Format**: Detected function spans in declaration order.
- **Brief Process**:
  - Split contents into lines and delegate to `function_spans_from_lines`.
- **Helper Functions**: `function_spans_from_lines`.

### `collect_brace_spans(cleaned, extension, spans)`

- **Input Format**: Comment-free lines, extension, and span buffer.
- **Output Format**: Appends brace-delimited function spans.
- **Brief Process**:
  - Detect Rust `fn`, JS/PHP `function`, arrow assignments, and JS-like methods.
  - Track braces from each declaration until depth returns to zero.
  - Skip declarations ending in `;` before an opening brace.
- **Helper Functions**: `clean_lines`, `function_name`, `keyword_name`, `find_keyword`, `arrow_assignment_name`, `assignment_index`, `last_identifier`, `method_name`, `is_identifier`, `is_reserved`, `brace_span`, `push_span`.

### `collect_python_spans(cleaned, spans)`

- **Input Format**: Comment-free Python lines and span buffer.
- **Output Format**: Appends indentation-derived function spans.
- **Brief Process**:
  - Detect `def` declarations.
  - Scan forward while indentation is deeper than the declaration.
  - End the span at the first dedented code line or EOF.
- **Helper Functions**: `clean_lines`, `keyword_name`, `indentation`, `python_body_end`, `push_span`.

### `keep_entry(entry) -> bool`

- **Input Format**: One ignore walker entry.
- **Output Format**: `true` when the entry may be visited.
- **Brief Process**:
  - Allow every non-directory entry.
  - Reject directories named in `SKIPPED_DIRS`.
  - Shared by workspace scanning and directory counting.
- **Helper Functions**: None.

### `clean_lines(lines, allow_lifetime) -> Vec<String>`

- **Input Format**: Raw source lines and whether lifetimes are valid (Rust).
- **Output Format**: Comment-free lines with quoted contents removed.
- **Brief Process**:
  - Feed each line through one stateful `Cleaner`.
  - Remove `//` comments, `#` comments, and block comments.
  - Replace strings with empty quoted literals.
  - Preserve Rust lifetimes instead of treating them as quotes.
- **Helper Functions**: `Cleaner::clean_line`, `is_char_literal`.

### `Cleaner::clean_line(line) -> String`

- **Input Format**: One raw line plus accumulated comment/quote state.
- **Output Format**: Cleaned line for brace and keyword analysis.
- **Brief Process**:
  - Continue block comments and multi-line template strings across lines.
  - Break at line comments outside strings.
  - Detect char literals only when a closing quote is plausible.
  - Keep punctuation needed for brace tracking.
- **Helper Functions**: `is_char_literal`.

## Detection Notes

- Supported source extensions: `.rs`, `.php`, `.ts`, `.tsx`, `.js`, `.jsx`, `.astro`, `.py`.
- Markdown uses total lines; source files use non-blank lines.
- Function detection is a heuristic, not a full parser.
- Files listed in `generated` are skipped entirely.
