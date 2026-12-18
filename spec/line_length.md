# src/line_length.rs

## Purpose

Enforces the configurable `max_line_length` budget on supported source files only (default `200`, `0` disables), emitting at most one terse `line_length` diagnostic per file with a `(+N more)` count while exempting pure comment lines, lines containing `class=`, `className=`, `http://`, or `https://`, lockfiles, minified assets, and configured ignore patterns.

## Constants

- `RULE`: `LINE LENGTH`; `RULE_ID`: `line_length`.
- `HINT`: `split the line; do not minify`.
- `EXEMPT_MARKERS`: `class=`, `className=`, `http://`, `https://`.

## Functions

### `findings(root, generated, changed, config) -> Vec<Finding>`

- **Input Format**: Workspace root, `generated` path map, optional changed path set, and loaded `AgentGuardConfig`.
- **Output Format**: Ordered `Finding` list with attached `line_length` diagnostics; empty when the limit is `0` or no line exceeds it.
- **Brief Process**:
  - Normalize `generated` keys and collect candidate files from `scanner::workspace_walk` that are selected, non-generated, readable, and checked code.
  - Sort candidates by relative path for deterministic diagnostics across platforms.
  - Read UTF-8 content, skip binary files containing NUL bytes, and pass each line through `check_content` with `config.line_length_ignore`.
- **Helper Functions**: `selected`, `is_checked_code`, `check_content`.

### `selected(relative, generated, changed) -> bool`

- **Input Format**: Relative path, normalized generated set, and optional changed path set.
- **Output Format**: `true` when the path is not generated and falls inside the changed scope.
- **Brief Process**:
  - Reject paths present in `generated`.
  - Return `true` when `changed` is `None`; otherwise test path membership.
- **Helper Functions**: None.

### `is_checked_code(relative) -> bool`

- **Input Format**: Repository-relative path.
- **Output Format**: `true` when the path resolves to a supported source extension checked for line length.
- **Brief Process**:
  - Classify through `scanner::scanned_extension`, which drops lockfiles, minified/generated assets, CSS, HTML, static assets, and binaries.
  - Accept only extensions reported by `scanner::is_source_extension`.
- **Helper Functions**: `scanner::scanned_extension`, `scanner::is_source_extension`.

### `check_content(relative, content, limit, patterns, findings)`

- **Input Format**: Relative path, UTF-8 contents, maximum line length, ignore patterns, and finding buffer.
- **Output Format**: Appends at most one finding for the first over-limit line, carrying the count of additional offending lines.
- **Brief Process**:
  - Enumerate content lines with 1-based line numbers and character counts.
  - Record the first over-limit line not rejected by `should_skip_line` and count every later offender.
  - Build a `Finding` with rule `LINE LENGTH`, `line_length` diagnostic, actual character count, configured limit, the no-minify hint, and `.with_more(more)`.
- **Helper Functions**: `should_skip_line`, `Diagnostic::new`, `Diagnostic::with_more`, `Finding::new`, `Finding::with_diagnostic`.

### `should_skip_line(relative, line, patterns) -> bool`

- **Input Format**: Relative path, raw line text, and configured ignore patterns.
- **Output Format**: `true` when the line is exempt from the line-length rule.
- **Brief Process**:
  - Exempt pure comment lines detected by `is_comment_line`.
  - Exempt lines containing any marker from `line_exempt`.
  - Exempt lines whose relative path or full line matches any configured pattern.
- **Helper Functions**: `is_comment_line`, `line_exempt`, `pattern_matches`.

### `line_exempt(line) -> bool`

- **Input Format**: Raw line text.
- **Output Format**: `true` when the line contains a Tailwind or URL exemption marker.
- **Brief Process**:
  - Check for any marker in `EXEMPT_MARKERS`.
  - Treat matching lines as fully exempt regardless of length.
- **Helper Functions**: `EXEMPT_MARKERS`.

### `is_comment_line(trimmed) -> bool`

- **Input Format**: Left-trimmed line text.
- **Output Format**: `true` for pure comment prefixes.
- **Brief Process**:
  - Recognize `//`, `/*`, `*/`, `<!--`, `--`, and block-comment continuation markers `*` or `* `.
  - Recognize `#` comments while excluding Rust attribute prefixes `#[` and `#![`.
- **Helper Functions**: None.

### `pattern_matches(pattern, text) -> bool` and `wildcard_match(pattern, text) -> bool`

- **Input Format**: One configured ignore pattern and either a relative path or line text.
- **Output Format**: `true` when the pattern matches the text.
- **Brief Process**:
  - Return `false` for empty patterns.
  - Use substring matching when the pattern has no `*` or `?`.
  - Use wildcard matching with `?` for one character and `*` for any sequence when wildcard characters are present.
- **Helper Functions**: `wildcard_match`.
