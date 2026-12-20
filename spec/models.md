# src/models.rs

## Purpose

Defines the persisted ratchet schema, the `agent-guard.toml` architecture and preset schema, default thresholds (file, function, Markdown, and line-length budgets), app routing, and serializable violation records.

## Constants

- `CONFIG_FILE`: `.file-sizes.json`; `AGENT_CONFIG_FILE`: `agent-guard.toml`.
- `CLAUDE_FILE`: `CLAUDE.md`; `CLAUDE_POINTER`: `Read AGENTS.md and .agents/rules.md before taking any action.`
- `MAX_FILE_LINES`, `MAX_FUNCTION_LINES`, `MAX_MARKDOWN_LINES`, `MAX_LINE_LENGTH`: `600`, `80`, `250`, `200`.

## Types

### `Limits`
- **Input Format**: Deserialized from the camelCase `limits` object.
- **Output Format**: Hard limits used by checks and baseline generation.
- **Brief Process**:
  - Store `maxFileLines`, `maxFunctionLines`, and `maxMarkdownLines`.
  - Implement `Default` with the constants above.
- **Helper Functions**: None.

### `Caps`
- **Input Format**: Deserialized from the `caps` object.
- **Output Format**: Three `BTreeMap` collections for files, functions, and markdown.
- **Brief Process**:
  - Map each key to its grandfathered line count.
  - Default each collection to an empty map.
- **Helper Functions**: None.

### `Config`
- **Input Format**: Deserialized from `.file-sizes.json`.
- **Output Format**: Complete ratchet configuration with defaults for absent sections.
- **Brief Process**:
  - Hold `limits`, `caps`, and `generated`.
  - Preserve arbitrary `generated` values through `serde_json::Value`.
- **Helper Functions**: None.

### `SpecMirrorMode`
- **Input Format**: Lowercase TOML string: `off`, `warn`, or `error`.
- **Output Format**: Enforcement level for the spec mirror check.
- **Brief Process**:
  - `Off` skips the check and is the default.
  - `Warn` records warnings without failing.
  - `Error` records failures.
- **Helper Functions**: None.

### `LineLengthMode`
- **Input Format**: Lowercase TOML string: `off`, `warn`, or `error`.
- **Output Format**: Enforcement level for the line-length check.
- **Brief Process**:
  - `Off` skips line-length checks.
  - `Warn` records warnings without failing.
  - `Error` records failures and is the default.
- **Helper Functions**: None.

### `ForbiddenPathsMode`
- **Input Format**: Lowercase TOML string: `off`, `warn`, or `error`.
- **Output Format**: Enforcement level for Git-tracked forbidden paths.
- **Brief Process**:
  - `Warn` records warnings without failing and is the serde/struct default.
  - `Off` skips the check.
  - `Error` records failures; `init` writes `"error"` by default.
- **Helper Functions**: None.

### `AppConfig`
- **Input Format**: One `[[apps]]` TOML table with `name`, `root`, `src_dir`, and `spec_dir`.
- **Output Format**: Resolved paths for one app.
- **Brief Process**:
  - Represent single-app and multi-app layouts.
  - Join `root`, `src_dir`, `spec_dir`, and `README.md` against a workspace.
- **Helper Functions**: `root_app`, `single`, `named`, `app_dir`, `source_dir`, `spec_path`, `readme_path`.

### `PresetsConfig` and `PresetFileConfig`
- **Input Format**: `[presets]` plus repeated `[[presets.files]]` tables.
- **Output Format**: GitHub repository settings and local-to-remote file mappings.
- **Brief Process**:
  - Default `repo` to `Low-Zi-Hong/agent-guard` and `branch` to `main`.
  - Default `auto_update_on_check` to `false` and `files` to an empty list.
  - Require each file mapping to provide `local` and `remote` strings.
- **Helper Functions**: `PresetsConfig::default`.

### `AgentGuardConfig`
- **Input Format**: Deserialized from `agent-guard.toml`; missing fields use defaults.
- **Output Format**: Thresholds, line-length rules, policy flags, pointer files, forbidden-path settings, spec mode, handoff flag, presets, and app list.
- **Brief Process**:
  - Default `max_file_lines`, `max_function_lines`, `max_markdown_lines`, and `max_line_length` to 600, 80, 250, and 200.
  - Default `line_length_ignore` to an empty list and accept alias keys such as `line_length_ignore_patterns` and `max_line_length_ignore`.
  - Default `line_length_mode` to `error` and accept `off`/`warn`/`error` values.
  - Default pointer and pure-source checks to enabled, `pointer_files` to `["CLAUDE.md"]`, and keep `enforce_claude_pointer` as the compatibility switch.
  - Default `forbidden_paths_mode` to `warn` with empty `forbidden_paths_extra` and `forbidden_paths_allow`.
  - Default spec mode to `off` and handoff to `false`; accept `handoff` and `handoff_check` aliases.
  - Default presets to `PresetsConfig::default()` and treat an empty app list as the root app.
- **Helper Functions**: `load`, `load_or_default`, `limits`, `effective_pointer_files`, `effective_apps`.

### `Finding`
- **Input Format**: Rule label, optional repository-relative path, message, and optional text `Diagnostic`.
- **Output Format**: Serializable structured finding for JSON reports plus terse text metadata.
- **Brief Process**:
  - Store `rule`, optional `path`, `message`, and optional `Diagnostic`.
  - Omit `path` from JSON when it is `None`; skip `Diagnostic` in JSON entirely.
  - Attach text diagnostics without changing the JSON structure.
- **Helper Functions**: `Finding::new`, `Finding::with_diagnostic`.

### `Violation`
- **Input Format**: Failure kind, metric scope, key, current size, cap, and limit.
- **Output Format**: Serializable record rendered as a structured finding with a terse `Diagnostic`.
- **Brief Process**:
  - Store the kind, scope, key, and optional sizes.
  - Expose short kind and scope labels plus an unprefixed detail message for JSON.
  - Map `NEW` scopes to `file_lines`, `fn_lines`, or `md_lines`; map `GREW` to `ratchet` and `STALE` to `stale_cap`.
  - Use line `1` for files/Markdown and ratchet/stale rows; parse `@line` for new function rows.
  - Convert into a `Finding` with rule `<KIND> <SCOPE>` and attached diagnostic.
- **Helper Functions**: `Violation::new`, `Violation::kind_label`, `Violation::scope_label`, `Violation::detail`, `Violation::finding`, `Violation::diagnostic`, `function_location`.

## Methods

### `Config::load(path) -> Result<Self, String>`
- **Input Format**: Path to the JSON configuration.
- **Output Format**: Parsed `Config` or a readable error string.
- **Brief Process**:
  - Read the file and report I/O failures with the path.
  - Parse JSON and report parse failures with the path.
- **Helper Functions**: None.

### `Config::save(path) -> Result<(), String>`
- **Input Format**: Destination path.
- **Output Format**: `Ok(())` after writing pretty JSON and a trailing newline.
- **Brief Process**:
  - Serialize with `serde_json::to_string_pretty`, append a newline, and write.
  - Report I/O failures with the path.
- **Helper Functions**: None.

### `AgentGuardConfig::load(path) -> Result<Self, String>`
- **Input Format**: Path to `agent-guard.toml`.
- **Output Format**: Parsed configuration, an I/O error string, or `CONFIG agent-guard.toml:<line> <reason> → human must fix; agents must not edit this file`.
- **Brief Process**:
  - Read the file and report I/O failures with the path.
  - Parse TOML/deserialize enums; normalize the parse reason to one line.
  - Derive the 1-based config line from the TOML error span, defaulting to line `1`.
  - Render the `CONFIG` diagnostic for parse errors and unknown enum values.
- **Helper Functions**: `config_parse_error`, `config_error_line`.

### `AgentGuardConfig::load_or_default(path) -> Result<(Self, bool), String>`
- **Input Format**: Path to `agent-guard.toml`.
- **Output Format**: Parsed or default configuration plus an existence flag.
- **Brief Process**:
  - Load the file when it exists and return `true`.
  - Return defaults and `false` when it is missing.
- **Helper Functions**: `load`.

### `AgentGuardConfig::limits() -> Limits`
- **Input Format**: The TOML threshold fields.
- **Output Format**: A `Limits` value for the ratchet.
- **Brief Process**:
  - Copy `max_file_lines`, `max_function_lines`, and `max_markdown_lines`.
- **Helper Functions**: None.

### `AgentGuardConfig::effective_pointer_files() -> Vec<String>`
- **Input Format**: `enforce_claude_pointer` flag and `pointer_files` list.
- **Output Format**: Configured pointer files, or an empty list when the legacy flag disables pointer checks.
- **Brief Process**:
  - Clone `pointer_files` when `enforce_claude_pointer` is true.
  - Return an empty vector when the compatibility flag is false.
- **Helper Functions**: None.

### `AgentGuardConfig::effective_apps() -> Vec<AppConfig>`
- **Input Format**: The optional `[[apps]]` list.
- **Output Format**: Configured apps or one implicit root app.
- **Brief Process**:
  - Return a clone of `apps` when non-empty.
  - Otherwise return `AppConfig::root_app()`.
- **Helper Functions**: `AppConfig::root_app`.

### `config_parse_error(raw, error)` and `config_error_line(raw, error)`
- **Input Format**: Raw TOML text and a `toml::de::Error` from parsing or enum deserialization.
- **Output Format**: `CONFIG agent-guard.toml:<line> <reason> → human must fix; agents must not edit this file`, plus the 1-based line.
- **Brief Process**:
  - Normalize `error.message()` whitespace into one line, falling back to `invalid TOML`.
  - Count newlines before the error span start to derive the 1-based line, defaulting to `1`.
  - Render the exact `CONFIG` diagnostic and human-only fix hint.
- **Helper Functions**: `AgentGuardConfig::load`, `config_error_line`.

### `Finding::new(rule, path, message) -> Self`
- **Input Format**: Rule label, optional path, and message.
- **Output Format**: Populated `Finding` with no text diagnostic.
- **Brief Process**:
  - Convert the rule and message into owned strings.
  - Keep the optional path and initialize `diagnostic` as `None`.
- **Helper Functions**: None.

### `Finding::with_diagnostic(diagnostic) -> Self`
- **Input Format**: One text-contract `Diagnostic`.
- **Output Format**: `Finding` carrying the diagnostic for text rendering.
- **Brief Process**:
  - Store the diagnostic in the skipped field.
  - Return the updated finding for chaining.
- **Helper Functions**: None.

### `Violation::new(kind, scope, key, current, cap, limit) -> Self`
- **Input Format**: Failure metadata and optional sizes.
- **Output Format**: Populated `Violation`.
- **Brief Process**:
  - Convert the key into an owned string and store all metrics.
- **Helper Functions**: None.

### `Violation::kind_label() -> &'static str`
- **Input Format**: The violation kind.
- **Output Format**: `NEW`, `GREW`, or `STALE CAP`.
- **Brief Process**:
  - Map each enum variant to its display label.
- **Helper Functions**: None.

### `Violation::scope_label() -> &'static str`
- **Input Format**: The violation scope.
- **Output Format**: `FILE`, `FUNCTION`, or `MARKDOWN`.
- **Brief Process**:
  - Map each enum variant to its display label.
- **Helper Functions**: None.

### `Violation::detail() -> String`
- **Input Format**: The violation's kind, scope, key, and sizes.
- **Output Format**: Terse reason without the rule prefix or key.
- **Brief Process**:
  - Render new breaches as `<current> lines (max <limit>)`.
  - Render growth as `<current> lines (cap <cap>)`.
  - Render stale caps with current size or missing-entry wording.
- **Helper Functions**: None.

### `Violation::finding() -> Finding`
- **Input Format**: The violation's kind, scope, key, and sizes.
- **Output Format**: Structured finding with rule `<KIND> <SCOPE>`, key as path, detail as message, and attached diagnostic.
- **Brief Process**:
  - Combine the kind and scope labels.
  - Clone the key into the optional path.
  - Store the unprefixed detail message.
  - Attach `Violation::diagnostic` for terse text output.
- **Helper Functions**: `Violation::kind_label`, `Violation::scope_label`, `Violation::detail`, `Violation::diagnostic`, `Finding::new`, `Finding::with_diagnostic`.

### `Violation::diagnostic() -> Diagnostic` and `function_location(key) -> (String, usize)`
- **Input Format**: The violation metadata, or a function key such as `path::name@line`.
- **Output Format**: `Diagnostic` with exact rule IDs, actual/limit values, and fix hints; plus parsed path and line.
- **Brief Process**:
  - Use line `1` for file and Markdown keys and for ratchet/stale rows; parse `path` and `@line` for new function rows.
  - Render `NEW` file/function/Markdown rows using the exact `file_lines`, `fn_lines`, or `md_lines` templates.
  - Render `GREW` as `ratchet <actual>/<cap>` on line `1` with the cap hint.
  - Render `STALE` as `stale_cap` on line `1` with the removal hint; fall back to path-only on malformed keys.
- **Helper Functions**: `Diagnostic::new`.
