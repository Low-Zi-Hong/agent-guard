# src/models.rs

## Purpose

Defines the persisted ratchet schema, the `agent-guard.toml` architecture and preset schema, default thresholds, app routing, and serializable violation records.

## Constants

- `CONFIG_FILE`: `.file-sizes.json`; `AGENT_CONFIG_FILE`: `agent-guard.toml`.
- `CLAUDE_FILE`: `CLAUDE.md`; `CLAUDE_POINTER`: `Read AGENTS.md and .agents/rules.md before taking any action.`
- `MAX_FILE_LINES`, `MAX_FUNCTION_LINES`, `MAX_MARKDOWN_LINES`: `600`, `80`, `250`.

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
  - `Off` skips the check.
  - `Warn` records warnings without failing; it is the default.
  - `Error` records failures.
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
- **Output Format**: Thresholds, policy flags, spec mode, presets, and app list.
- **Brief Process**:
  - Default thresholds to 600, 80, and 250.
  - Default pointer and pure-source checks to enabled and spec mode to `warn`.
  - Default presets to `PresetsConfig::default()`.
  - Treat an empty app list as the root single-app layout.
- **Helper Functions**: `load`, `load_or_default`, `limits`, `effective_apps`.

### `Finding`
- **Input Format**: Rule label, optional repository-relative path, and message.
- **Output Format**: Serializable structured diagnostic for text and JSON reports.
- **Brief Process**:
  - Store `rule`, optional `path`, and `message`.
  - Render as `[RULE] path: message` or `[RULE] message`.
  - Omit `path` from JSON when it is `None`.
- **Helper Functions**: `Finding::new`, `Finding::format`.

### `Violation`
- **Input Format**: Failure kind, metric scope, key, current size, cap, and limit.
- **Output Format**: Serializable record rendered as a one-line diagnostic or structured finding.
- **Brief Process**:
  - Store the kind, scope, key, and optional sizes.
  - Expose short kind and scope labels plus an unprefixed detail message.
  - Render `NEW`, `GREW`, or `STALE CAP` details with the correct unit.
  - Convert into a `Finding` with rule `<KIND> <SCOPE>`.
- **Helper Functions**: `Violation::new`, `Violation::kind_label`, `Violation::scope_label`, `Violation::detail`, `Violation::finding`.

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
- **Output Format**: Parsed configuration or a readable error string.
- **Brief Process**:
  - Read the file and report I/O failures with the path.
  - Parse TOML and report parse failures with the path.
- **Helper Functions**: None.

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

### `AgentGuardConfig::effective_apps() -> Vec<AppConfig>`
- **Input Format**: The optional `[[apps]]` list.
- **Output Format**: Configured apps or one implicit root app.
- **Brief Process**:
  - Return a clone of `apps` when non-empty.
  - Otherwise return `AppConfig::root_app()`.
- **Helper Functions**: `AppConfig::root_app`.

### `Finding::new(rule, path, message) -> Self`
- **Input Format**: Rule label, optional path, and message.
- **Output Format**: Populated `Finding`.
- **Brief Process**:
  - Convert the rule and message into owned strings.
  - Keep the optional path.
- **Helper Functions**: None.

### `Finding::format() -> String`
- **Input Format**: Stored rule, optional path, and message.
- **Output Format**: `[RULE] path: message` or `[RULE] message`.
- **Brief Process**:
  - Include the path when present.
  - Omit the path segment when absent.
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
- **Output Format**: Explanation without the rule prefix or key.
- **Brief Process**:
  - Use `non-blank lines` for files and `lines` for functions and markdown.
  - Explain the limit breach, cap breach, or required cap cleanup.
- **Helper Functions**: None.

### `Violation::finding() -> Finding`
- **Input Format**: The violation's kind, scope, key, and sizes.
- **Output Format**: Structured finding with rule `<KIND> <SCOPE>`, key as path, and detail as message.
- **Brief Process**:
  - Combine the kind and scope labels.
  - Clone the key into the optional path.
  - Store the unprefixed detail message.
- **Helper Functions**: `Violation::kind_label`, `Violation::scope_label`, `Violation::detail`, `Finding::new`.
