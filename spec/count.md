# src/count.rs

## Purpose

Implements `agent-guard count` (alias `countline`): measures Markdown, source, and other text files, applies effective TOML thresholds plus optional ratchet caps, and prints either a readable report or structured JSON.

## Types

### `LimitSource`
- **Input Format**: Derived from whether a ratchet cap exists for a key.
- **Output Format**: `Config` or `Ratchet`.
- **Brief Process**:
  - `Config` means the TOML threshold is the effective limit.
  - `Ratchet` means a `.file-sizes.json` cap overrides the threshold.
- **Helper Functions**: `limit_source`.

### `Status`
- **Input Format**: A measured size and effective limit.
- **Output Format**: `Ok` or `Over`, serialized as `OK` or `OVER`.
- **Brief Process**:
  - Compare the measured value with the limit.
  - Mark strictly greater values as `Over`.
- **Helper Functions**: `budget`.

### `FileKind`
- **Input Format**: File extension.
- **Output Format**: `Markdown`, `Source`, or `Text`.
- **Brief Process**:
  - Treat `.md` as Markdown.
  - Treat supported source extensions as Source.
  - Treat every other UTF-8 file as Text.
- **Helper Functions**: `count_file`.

### `CountLimits`, `FunctionReport`, `FileReport`, `CountReport`
- **Input Format**: Loaded configuration and measurements.
- **Output Format**: Serializable report structures for text and JSON output.
- **Brief Process**:
  - `CountLimits` mirrors the three TOML thresholds.
  - `FunctionReport` stores name, start line, line span, limit, cap, remaining, status, and limit source.
  - `FileReport` stores path, kind, total and non-blank lines, optional budget fields, and functions.
  - `CountReport` combines limits, files, and readable-path errors.
- **Helper Functions**: Constructors in `markdown_report`, `source_report`, `text_report`, and `function_report`.

## Functions

### `run(paths, json) -> Result<bool, String>`
- **Input Format**: Non-empty CLI paths and the JSON flag.
- **Output Format**: `Ok(true)` when every target is readable, `Ok(false)` when some error was recorded, or a fatal error string.
- **Brief Process**:
  - Reject an empty path list.
  - Load `agent-guard.toml` or defaults and optional `.file-sizes.json`.
  - Resolve base limits with `effective_limits`.
  - Expand and deduplicate every target.
  - Count each file, sort reports and errors, then print text or JSON.
- **Helper Functions**: `load_ratchet`, `effective_limits`, `collect_target`, `count_file`, `print_text`, `print_json`.

### `load_ratchet(root) -> Result<Option<Config>, String>`
- **Input Format**: Workspace root.
- **Output Format**: Optional parsed `.file-sizes.json`.
- **Brief Process**:
  - Return `None` when the baseline file is absent.
  - Load and return the config when present, surfacing parse errors.
- **Helper Functions**: `Config::load`.

### `effective_limits(config, agent_present, ratchet) -> Limits`
- **Input Format**: TOML config, TOML presence flag, and optional ratchet config.
- **Output Format**: Base limits for files, functions, and Markdown.
- **Brief Process**:
  - Use TOML thresholds when `agent-guard.toml` exists.
  - Otherwise use persisted `.file-sizes.json` limits when present.
  - Fall back to `Limits::default()` when neither file exists.
- **Helper Functions**: `AgentGuardConfig::limits`, `Limits::default`.

### `collect_target(root, path, targets, errors)`
- **Input Format**: Workspace root, one requested path, target buffer, and error buffer.
- **Output Format**: Appends files and errors without aborting other targets.
- **Brief Process**:
  - Resolve relative paths against the root.
  - Push regular files directly.
  - Delegate directories to `collect_dir`.
  - Record missing or unsupported paths as readable errors.
- **Helper Functions**: `collect_dir`, `display_path`.

### `collect_dir(root, dir, targets, errors)`
- **Input Format**: Workspace root, directory, target buffer, and error buffer.
- **Output Format**: Appends every visited regular file.
- **Brief Process**:
  - Build an ignore-aware walker with `keep_entry` filtering.
  - Disable symlink following.
  - Push file entries and record walk errors.
- **Helper Functions**: `keep_entry`, `display_path`.

### `count_file(root, path, limits, ratchet, report)`
- **Input Format**: Workspace root, file path, base limits, optional ratchet config, and report.
- **Output Format**: Appends one `FileReport` or one read error.
- **Brief Process**:
  - Read UTF-8 contents and measure total and non-blank lines.
  - Classify by lowercase extension.
  - Build a Markdown, source, or text report and append it.
- **Helper Functions**: `display_path`, `markdown_report`, `source_report`, `text_report`.

### `markdown_report(display, total, non_blank, limits, ratchet) -> FileReport`
- **Input Format**: Display path, line counts, base limits, and optional ratchet config.
- **Output Format**: Markdown file report using total lines.
- **Brief Process**:
  - Look up the Markdown ratchet cap by display path.
  - Use the cap or `max_markdown_lines` as the effective limit.
  - Compute remaining budget and status.
- **Helper Functions**: `budget`, `limit_source`.

### `source_report(display, extension, total, non_blank, content, limits, ratchet) -> FileReport`
- **Input Format**: Display path, extension, line counts, contents, base limits, and optional ratchet config.
- **Output Format**: Source file report with detected functions.
- **Brief Process**:
  - Look up the file ratchet cap; use it or `max_file_lines`.
  - Measure non-blank lines against the effective limit.
  - Detect functions and map each through `function_report`.
- **Helper Functions**: `function_spans`, `function_report`, `budget`, `limit_source`.

### `text_report(display, total, non_blank) -> FileReport`
- **Input Format**: Display path and line counts.
- **Output Format**: Text file report without budget fields.
- **Brief Process**:
  - Store totals and leave all limit fields unset.
- **Helper Functions**: None.

### `function_report(display, span, limits, ratchet) -> FunctionReport`
- **Input Format**: Display path, `FunctionSpan`, base limits, and optional ratchet config.
- **Output Format**: Function report with effective limit and status.
- **Brief Process**:
  - Build the cap key `path::name@start_line`.
  - Use the function cap or `max_function_lines`.
  - Compute remaining budget and status from `span.lines`.
- **Helper Functions**: `budget`, `limit_source`.

### `budget(measured, limit) -> (i64, Status)`
- **Input Format**: Measured line count and effective limit.
- **Output Format**: Signed remaining budget and `OK`/`OVER` status.
- **Brief Process**:
  - Subtract measured from limit as signed integers.
  - Return `Over` only when measured exceeds the limit.
- **Helper Functions**: None.

### `limit_source(cap) -> LimitSource`
- **Input Format**: Optional ratchet cap.
- **Output Format**: `Ratchet` when a cap exists, otherwise `Config`.
- **Brief Process**:
  - Inspect whether the cap option is `Some`.
- **Helper Functions**: None.

### `display_path(root, path) -> String`
- **Input Format**: Workspace root and absolute or joined path.
- **Output Format**: Forward-slash relative path, or `.` for the root.
- **Brief Process**:
  - Strip the workspace prefix when possible.
  - Normalize separators and handle the empty result.
- **Helper Functions**: None.

### `print_text(report)`
- **Input Format**: Completed `CountReport`.
- **Output Format**: Human-readable summary on stdout and errors on stderr.
- **Brief Process**:
  - Print global limits and one block per file.
  - Print each function line under its source file.
  - Print error diagnostics and an over-limit summary.
- **Helper Functions**: `print_file`, `print_function`.

### `print_file(file)` and `print_function(function)`
- **Input Format**: One file or function report.
- **Output Format**: Terminal lines with limits, remaining budget, and status.
- **Brief Process**:
  - Print path, kind, total lines, and non-blank lines.
  - Print effective limit, source, remaining, and status when present.
  - Print each function with line, span, limit, remaining, and status.
- **Helper Functions**: `kind_label`, `source_label`, `status_label`.

### `print_json(report) -> Result<(), String>`
- **Input Format**: Completed `CountReport`.
- **Output Format**: Pretty JSON on stdout.
- **Brief Process**:
  - Serialize with `serde_json::to_string_pretty`.
  - Print the JSON document and surface serialization errors.
- **Helper Functions**: None.
