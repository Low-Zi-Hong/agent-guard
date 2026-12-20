# src/line_length.rs

## Purpose

Enforces the configurable `max_line_length` budget on supported source files (default `200`; `0` disables), emits at most one terse `line_length` finding per file while omitting `(+0 more)`, supports `error`/`warn`/`off` modes, exempts comments, Tailwind/URL/data/SVG markers, lockfiles, minified assets, and configured ignore prefixes/globs, and reports unmatched ignore patterns with INFO lines only in `--all` mode.

## Constants

- `RULE`: `LINE LENGTH`; `RULE_ID`: `line_length`.
- `HINT`: `split the line; do not minify`.
- `EXEMPT_MARKERS`: `class=`, `className=`, `class:list`, `cva(`, `cn(`, `clsx(`, `twMerge(`, `http://`, `https://`, `data:`, `base64,`, `d="`.

## Types

### `LineLengthReport`

- **Input Format**: Accumulated by `report`.
- **Output Format**: `errors`, `warnings`, and `infos` buffers for text or JSON output.
- **Brief Process**:
  - Separate line-length findings by configured enforcement mode.
  - Collect unmatched-pattern INFO lines when requested.
- **Helper Functions**: None.

### `GlobToken`

- **Input Format**: Produced by `tokenize_glob` from one glob pattern.
- **Output Format**: Literal, single-character, single-segment, or directory-spanning path token.
- **Brief Process**:
  - Distinguish `*` from `**` and `**/`.
  - Treat `?` as a single non-separator character.
- **Helper Functions**: None.

## Functions

### `report(root, generated, changed, config, report_unmatched) -> LineLengthReport`

- **Input Format**: Workspace root, generated path map, optional changed path set, loaded `AgentGuardConfig`, and unmatched-pattern reporting flag.
- **Output Format**: `LineLengthReport` with findings under `errors` or `warnings` and optional INFO lines; empty when `max_line_length` is `0` or `line_length_mode` is `off`.
- **Brief Process**:
  - Return an empty report when line-length checking is disabled by threshold or mode.
  - Normalize `generated` keys and collect selected, non-generated checked source files from `scanner::workspace_walk`.
  - Sort candidates by relative path for deterministic diagnostics across platforms.
  - Mark ignored patterns matched by path, read UTF-8 content skipping NUL binaries, and run `check_content` to produce at most one finding per file.
  - Route findings to `errors` in `error` mode or `warnings` in `warn` mode.
  - When `report_unmatched` is true, append unmatched-pattern INFO lines through `push_unmatched`.
- **Helper Functions**: `selected`, `is_checked_code`, `check_content`, `push_unmatched`, `scanner::workspace_walk`, `scanner::relative_path`, `scanner::scanned_extension`, `scanner::is_source_extension`.

### `push_unmatched(infos, patterns, matched)`

- **Input Format**: INFO buffer, configured ignore patterns, and boolean matched flags.
- **Output Format**: Appends `INFO line_length_ignore pattern '<pattern>' matched no files` for unused entries.
- **Brief Process**:
  - Zip patterns with their matched flags.
  - Emit one INFO line per unmatched pattern in configured order.
- **Helper Functions**: None.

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

### `check_content(relative, content, limit, patterns, matched) -> Option<Finding>`

- **Input Format**: Relative path, UTF-8 contents, maximum line length, ignore patterns, and matched flags.
- **Output Format**: At most one finding for the first over-limit line, or `None`.
- **Brief Process**:
  - Enumerate content lines with 1-based line numbers and character counts.
  - Mark line-matched ignore patterns and record the first offending non-exempt line.
  - Count every later offending line as additional findings.
  - Build a `Finding` with rule `LINE LENGTH`, `line_length` diagnostic, actual count, limit, no-minify hint, and `.with_more(more)`.
- **Helper Functions**: `should_skip_line`, `line_matches`, `Diagnostic::new`, `Diagnostic::with_more`, `Finding::new`, `Finding::with_diagnostic`.

### `should_skip_line(relative, line, patterns) -> bool`

- **Input Format**: Relative path, raw line text, and configured ignore patterns.
- **Output Format**: `true` when the line is exempt from the line-length rule.
- **Brief Process**:
  - Exempt pure comment lines detected by `is_comment_line`.
  - Exempt lines containing any marker from `line_exempt`.
  - Exempt lines whose relative path matches via `path_matches` or full line matches via `line_matches`.
- **Helper Functions**: `is_comment_line`, `line_exempt`, `path_matches`, `line_matches`.

### `line_exempt(line) -> bool`

- **Input Format**: Raw line text.
- **Output Format**: `true` when the line contains an exemption marker.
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

### `path_matches(pattern, relative) -> bool`

- **Input Format**: One configured ignore pattern and a repository-relative path.
- **Output Format**: `true` when the path matches the pattern as a directory prefix or glob.
- **Brief Process**:
  - Normalize separators and strip trailing `/` from the pattern.
  - Return `false` for an empty pattern.
  - For wildcard patterns, delegate to `glob_match` against the full relative path.
  - Otherwise match exact paths or paths beginning with `<pattern>/` so prefixes stop at a directory boundary.
- **Helper Functions**: `glob_match`.

### `line_matches(pattern, line) -> bool`

- **Input Format**: One configured ignore pattern and a raw source line.
- **Output Format**: `true` when the line matches the pattern.
- **Brief Process**:
  - Return `false` for empty patterns.
  - Use `wildcard_match` when the pattern contains `*` or `?`.
  - Use substring matching otherwise.
- **Helper Functions**: `wildcard_match`.

### `tokenize_glob(pattern) -> Vec<GlobToken>` and `next_directory_match(current, chars, start) -> bool`

- **Input Format**: Normalized glob pattern, or DP row plus text chars and a start index.
- **Output Format**: Ordered glob tokens, or whether a `**/` token can consume a directory segment.
- **Brief Process**:
  - Collapse repeated `*`; map two or more followed by `/` to `GlobStarDir` and other doubles to `GlobStar`.
  - Map a single `*` to `Star`, `?` to `Any`, and other characters to `Literal`.
  - Scan from the start to the next `/` and consult the continuing DP row after it.
- **Helper Functions**: None.

### `glob_match(pattern, text) -> bool`

- **Input Format**: One wildcard pattern and a path string.
- **Output Format**: `true` when the entire normalized path matches.
- **Brief Process**:
  - Tokenize the pattern and normalize separators in both inputs.
  - Evaluate tokens backward over text positions with DP.
  - Let `*` and `?` stop at `/`, while `**` spans separators and `**/` can match zero or more directories.
- **Helper Functions**: `tokenize_glob`, `next_directory_match`.

### `wildcard_match(pattern, text) -> bool`

- **Input Format**: One `*`/`?` wildcard pattern and line text.
- **Output Format**: `true` when the full text matches the wildcard expression.
- **Brief Process**:
  - Iterate through pattern and text characters while tracking the last `*` position.
  - Match `?` to any single character and `*` to any run of characters.
  - Backtrack to the last `*` when a direct match fails; finish when trailing stars remain.
- **Helper Functions**: None.
