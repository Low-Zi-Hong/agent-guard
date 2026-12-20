# src/presets.rs

## Purpose

Parses the hidden `<!-- agent-guard-preset: <name>@<x.y.z> -->` header, compares local and remote preset Markdown versions, fetches remote files from GitHub, writes newer content unless running in dry-run mode, and reports local embedded presets behind the built-in copies.

## Constants

- `PRESET_HEADER_PREFIX`: `<!-- agent-guard-preset:`.
- `PRESET_HEADER_SUFFIX`: `-->`.
- `FETCH_TIMEOUT`: `5` seconds for every HTTP request.
- `BUILTIN_PRESETS`: `.agents/rules.md` paired with `RULES_TEMPLATE` and `.agents/init.md` paired with `INIT_TEMPLATE`.

## Types

### `PresetVersion`
- **Input Format**: Three dot-separated decimal components in a preset header.
- **Output Format**: Ordered semantic version with `major`, `minor`, and `patch`.
- **Brief Process**:
  - Parse exactly three numeric components and reject missing or extra parts.
  - Derive ordering so `0.0.10` is newer than `0.0.9`.
  - Render as `x.y.z` through `Display`.
- **Helper Functions**: `parse_component`.

### `PresetHeader`
- **Input Format**: Full preset file contents.
- **Output Format**: Preset name and `PresetVersion`, or a readable error.
- **Brief Process**:
  - Inspect the first non-empty line and tolerate a UTF-8 BOM.
  - Require the prefix and suffix, then split the body on `@`.
  - Reject empty names, whitespace in names, and malformed versions.
- **Helper Functions**: `PresetVersion::parse`.

### `WriteReason`
- **Input Format**: Result of comparing local and remote preset versions.
- **Output Format**: `Missing`, `InvalidLocal`, or `Older { local }`.
- **Brief Process**:
  - Represent a missing local file.
  - Represent a local file without a valid header.
  - Carry the older local version for the update message.
- **Helper Functions**: None.

### `PresetDecision`
- **Input Format**: One local-and-remote comparison.
- **Output Format**: `Write`, `Current`, or `LocalAhead`.
- **Brief Process**:
  - `Write` carries the reason and remote header to apply.
  - `Current` means equal versions and no action.
  - `LocalAhead` means the local version is newer and must be kept.
- **Helper Functions**: None.

### `PresetReport`
- **Input Format**: Accumulated by one synchronization pass.
- **Output Format**: Separate `messages`, `warnings`, and `errors` vectors.
- **Brief Process**:
  - Messages describe created, updated, or would-update files.
  - Warnings describe newer local files.
  - Errors describe invalid paths, invalid remote headers, fetch failures, and write failures.
- **Helper Functions**: None.

## Functions

### `sync(root, presets, dry_run) -> PresetReport`
- **Input Format**: Workspace root, `[presets]` configuration, and the dry-run flag.
- **Output Format**: Report containing every message, warning, and error.
- **Brief Process**:
  - Return an empty report when no preset files are configured.
  - Build one 5-second `ureq` agent for all requests.
  - Compare and apply every configured file with `sync_file`.
- **Helper Functions**: `build_agent`, `sync_file`.

### `drift_infos(root) -> Vec<String>`

- **Input Format**: Workspace root containing optional `.agents/rules.md` and `.agents/init.md`.
- **Output Format**: `INFO preset <name>@<local> is behind <builtin>; run agent-guard update` lines for outdated embedded presets.
- **Brief Process**:
  - Read each local built-in preset file and its embedded template.
  - Skip missing local files or either invalid `PresetHeader`.
  - Emit the INFO line when preset names match and the local version is older than the built-in version.
- **Helper Functions**: `PresetHeader::parse`.

### `sync_file(root, presets, file, agent, dry_run, report)`
- **Input Format**: Workspace root, preset settings, one file mapping, HTTP agent, dry-run flag, and report.
- **Output Format**: Mutates the report and optionally writes the local file.
- **Brief Process**:
  - Resolve and validate the local path.
  - Fetch the remote raw file and read the current local file.
  - Compare both headers with `decide` and delegate to `apply_decision`.
  - Push `[PRESET]` diagnostics instead of aborting other files.
- **Helper Functions**: `local_path`, `fetch_remote`, `read_local`, `decide`, `apply_decision`.

### `decide(local, remote) -> Result<PresetDecision, String>`
- **Input Format**: Optional local contents and required remote contents.
- **Output Format**: Decision for one preset mapping.
- **Brief Process**:
  - Reject a remote file without a valid first-line header.
  - Write when the local file is missing or lacks a valid header.
  - Write when the local version is older; keep the local file when it is equal or newer.
- **Helper Functions**: `PresetHeader::parse`.

### `apply_decision(file, local_path, remote_text, decision, dry_run, report)`
- **Input Format**: File mapping, resolved local path, remote contents, decision, dry-run flag, and report.
- **Output Format**: Pushes messages or warnings and writes the file when required.
- **Brief Process**:
  - Build created, updated, or would-update messages with version details.
  - Skip all writes when `dry_run` is true.
  - Warn and keep the local file when it is ahead of the remote.
- **Helper Functions**: `write_local`.

### `write_local(path, label, contents, report)`
- **Input Format**: Resolved path, repository-relative label, contents, and report.
- **Output Format**: Writes the file or pushes a write error.
- **Brief Process**:
  - Create parent directories when needed.
  - Write the remote contents exactly as fetched.
  - Report filesystem failures with the configured local label.
- **Helper Functions**: None.

### `read_local(path) -> Result<Option<String>, String>`
- **Input Format**: Resolved local preset path.
- **Output Format**: `Ok(None)` when missing, `Ok(Some(contents))` when present, or an error.
- **Brief Process**:
  - Treat `NotFound` as a missing managed preset.
  - Surface every other read failure with the absolute path.
- **Helper Functions**: None.

### `local_path(root, relative) -> Result<PathBuf, String>`
- **Input Format**: Workspace root and configured local path.
- **Output Format**: Safe joined path or a validation error.
- **Brief Process**:
  - Validate the configured path with `validate_relative`.
  - Join it to the workspace root.
- **Helper Functions**: `validate_relative`.

### `validate_relative(value, label) -> Result<(), String>`
- **Input Format**: A configured local or remote path and its label.
- **Output Format**: `Ok(())` for a safe repository-relative forward-slash path.
- **Brief Process**:
  - Reject empty paths, absolute paths, backslashes, and drive prefixes.
  - Reject empty, `.`, and `..` segments.
  - Reject path components that would escape the repository.
- **Helper Functions**: None.

### `preset_url(presets, remote) -> Result<String, String>`
- **Input Format**: Preset settings and a validated remote path.
- **Output Format**: `https://raw.githubusercontent.com/{repo}/{branch}/{remote}`.
- **Brief Process**:
  - Trim surrounding slashes from `repo` and `branch`.
  - Reject empty or whitespace-containing repository settings.
  - Format the raw GitHub URL.
- **Helper Functions**: None.

### `fetch_remote(agent, presets, file) -> Result<String, String>`
- **Input Format**: HTTP agent, preset settings, and one file mapping.
- **Output Format**: Remote file contents or a readable fetch error.
- **Brief Process**:
  - Validate the remote path and build the URL.
  - Perform the request with the 5-second agent timeout.
  - Return the response body as UTF-8 text.
- **Helper Functions**: `validate_relative`, `preset_url`, `build_agent`.
