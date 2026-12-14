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

## Functions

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
  - Dispatch `.py` to indentation scanning and other sources to brace scanning.
- **Helper Functions**: `scan_python_functions`, `scan_brace_functions`.

### `scan_brace_functions(relative, extension, lines, functions)`

- **Input Format**: Source path, extension, raw lines, and function map.
- **Output Format**: Inserts function spans into the map.
- **Brief Process**:
  - Clean comments and strings once per file.
  - Detect Rust `fn`, JS/PHP `function`, arrow assignments, and JS-like methods.
  - Track braces from each declaration until depth returns to zero.
  - Skip declarations ending in `;` before an opening brace.
- **Helper Functions**: `clean_lines`, `function_name`, `keyword_name`, `find_keyword`, `arrow_assignment_name`, `assignment_index`, `last_identifier`, `method_name`, `is_identifier`, `is_reserved`, `brace_span`, `insert_function`.

### `scan_python_functions(relative, lines, functions)`

- **Input Format**: Python path, raw lines, and function map.
- **Output Format**: Inserts indentation-derived spans into the map.
- **Brief Process**:
  - Clean comments and strings.
  - Detect `def` declarations.
  - Scan forward while indentation is deeper than the declaration.
  - End the span at the first dedented code line or EOF.
- **Helper Functions**: `clean_lines`, `keyword_name`, `indentation`, `python_body_end`, `insert_function`.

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
