# src/models.rs

## Purpose

Defines the persisted configuration schema, default limits, and serializable violation records used by the ratchet.

## Constants

- `CONFIG_FILE`: `.file-sizes.json`.
- `MAX_FILE_LINES`: `600`.
- `MAX_FUNCTION_LINES`: `80`.
- `MAX_MARKDOWN_LINES`: `150`.

## Structs

### `Limits`

- **Input Format**: Deserialized from the camelCase `limits` object.
- **Output Format**: Hard limits used by checks and baseline generation.
- **Brief Process**:
  - Store `maxFileLines`, `maxFunctionLines`, and `maxMarkdownLines`.
  - Implement `Default` with the constants above.
  - Apply defaults for missing fields through serde.
- **Helper Functions**: None.

### `Caps`

- **Input Format**: Deserialized from the `caps` object.
- **Output Format**: Three `BTreeMap` collections for files, functions, and markdown.
- **Brief Process**:
  - Map keys to grandfathered line counts.
  - Default each collection to an empty map.
- **Helper Functions**: None.

### `Config`

- **Input Format**: Deserialized from `.file-sizes.json`.
- **Output Format**: Complete configuration with defaults for absent sections.
- **Brief Process**:
  - Hold `limits`, `caps`, and `generated`.
  - Preserve arbitrary `generated` values through `serde_json::Value`.
  - Default all sections when fields are missing.
- **Helper Functions**: None.

### `Violation`

- **Input Format**: Constructed by the ratchet with kind, scope, key, current size, cap, and limit.
- **Output Format**: Serializable failure record and terminal diagnostic.
- **Brief Process**:
  - Identify `NEW`, `GREW`, or `STALE` failures.
  - Preserve optional current and cap values.
  - Render units per scope and mention `.file-sizes.json` for stale caps.
- **Helper Functions**: `Violation::new`, `Violation::message`.

## Enums

- `ViolationKind`: `New`, `Grew`, `Stale`.
- `Scope`: `File`, `Function`, `Markdown`.

## Methods

### `Config::load(path) -> Result<Self, String>`

- **Input Format**: Path to the JSON configuration.
- **Output Format**: Parsed `Config` or a readable error string.
- **Brief Process**:
  - Read the file and report I/O failures with the path.
  - Parse JSON with `serde_json`.
  - Report parse failures with the path.
- **Helper Functions**: None.

### `Config::save(path) -> Result<(), String>`

- **Input Format**: Destination path.
- **Output Format**: `Ok(())` after writing pretty JSON and a trailing newline.
- **Brief Process**:
  - Serialize with `serde_json::to_string_pretty`.
  - Append a newline.
  - Write the file and report I/O failures.
- **Helper Functions**: None.

### `Violation::new(kind, scope, key, current, cap, limit) -> Self`

- **Input Format**: Failure metadata and optional sizes.
- **Output Format**: Populated `Violation`.
- **Brief Process**:
  - Convert the key into an owned string.
  - Store all metric fields without additional validation.
- **Helper Functions**: None.

### `Violation::message() -> String`

- **Input Format**: The violation's kind, scope, key, and sizes.
- **Output Format**: One-line diagnostic such as `[NEW FILE] path: 612 non-blank lines exceeds the 600 limit`.
- **Brief Process**:
  - Map kind and scope to short labels.
  - Choose `non-blank lines` for files and `lines` for functions and markdown.
  - Explain the limit breach, cap breach, or required cap cleanup.
- **Helper Functions**: None.
