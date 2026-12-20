# src/agent_exm.rs

## Purpose

Caches the latest `agents-exm.zip` release asset under `~/.agent-guard/cache/`, refreshes it only when missing or when the release tag changes, safely unpacks it into `.agents/`, falls back to the embedded `init.md` preset when unavailable, and either prints the `.agents/init.md` prompt or launches a detected local agent CLI.

## Constants

- `RELEASE_REPO`: `Low-Zi-Hong/agent-guard`.
- `ASSET_NAME`: `agents-exm.zip`; `META_NAME`: `agents-exm.json`.
- `API_BASE_ENV`: `GITHUB_API_URL`; default `https://api.github.com`.
- `FETCH_TIMEOUT`: `5` seconds; archive cap `5 MiB`; extracted cap `10 MiB`; entry cap `256`.
- `INIT_PROMPT`: `Read .agents/init.md and follow every step to initialize this repository.`
- `ROOT_CONFIG_ENTRY`: `agent-guard.toml.exm`; mapped name `agent-guard.toml`.

## Types

### `CacheMetadata` and release types

- **Input Format**: Serialized cache metadata JSON and GitHub release JSON.
- **Output Format**: `CacheMetadata { tag }`, parsed `ReleaseResponse`, `ReleaseAsset`, and `ReleaseInfo { tag, asset_url }`.
- **Brief Process**:
  - Store the cached release tag for tag-only freshness checks.
  - Parse `tag_name` and the `assets` array from the latest release response.
  - Resolve the `agents-exm.zip` asset URL and reject empty tags or missing assets.
- **Helper Functions**: None.

### `AgentCli`

- **Input Format**: Detected local agent executable.
- **Output Format**: CLI variant plus non-interactive argument list.
- **Brief Process**:
  - Define the fixed priority order `opencode`, `claude`, `codex`.
  - Map arguments to `run <prompt>`, `-p <prompt>`, and `exec <prompt>`.
- **Helper Functions**: None.

## Functions

### `prepare(root, force, log) -> Result<bool, String>`

- **Input Format**: Workspace root, overwrite flag, and log buffer.
- **Output Format**: Whether `.agents/init.md` is available, or an extraction error.
- **Brief Process**:
  - Ensure the cached archive exists and is current when the release lookup succeeds.
  - When no archive or cache is available, write the embedded `INIT_TEMPLATE` if `.agents/init.md` is missing.
  - Extract into `<root>/.agents/`, skipping existing targets unless `force` is set, then write the embedded `INIT_TEMPLATE` only if `.agents/init.md` is still missing.
  - Invalidate the cache and return an error when extraction fails.
  - Report readiness and note when the prompt is skipped.
- **Helper Functions**: `ensure_cache`, `ensure_builtin_init`, `extract_archive`, `invalidate_cache`, `finish_prepare`.

### `ensure_builtin_init(root, log) -> Result<(), String>`

- **Input Format**: Workspace root and log buffer.
- **Output Format**: `Ok(())` after ensuring `.agents/init.md` exists, or a write error.
- **Brief Process**:
  - Return early when `.agents/init.md` already exists.
  - Create the parent directory when needed.
  - Write `templates::INIT_TEMPLATE` and log `created .agents/init.md`.
- **Helper Functions**: `templates::INIT_TEMPLATE`.

### `finish_prepare(ready, log) -> Result<bool, String>`

- **Input Format**: Readiness flag and log buffer.
- **Output Format**: The readiness flag.
- **Brief Process**:
  - Push `skipped agent prompt (.agents/init.md unavailable)` when not ready.
  - Return the flag unchanged.
- **Helper Functions**: None.

### `print_prompt()`

- **Input Format**: None.
- **Output Format**: Two stdout lines with the copy-paste prompt.
- **Brief Process**:
  - Print the prompt header and `INIT_PROMPT`.
- **Helper Functions**: None.

### `run_agent(root) -> Result<(), String>`

- **Input Format**: Workspace root containing `.agents/init.md`.
- **Output Format**: `Ok(())` when the detected agent exits successfully, otherwise an error.
- **Brief Process**:
  - Reject a missing `.agents/init.md`.
  - Detect the first supported agent CLI on `PATH` or return an install hint.
  - Run the CLI in the workspace root with `INIT_PROMPT` and verify its exit status.
- **Helper Functions**: `detect_agent`, `agent_command`.

### `ensure_cache(log) -> Option<PathBuf>`

- **Input Format**: Log buffer.
- **Output Format**: Path to a usable cached archive or `None`.
- **Brief Process**:
  - Resolve `~/.agent-guard/cache/` and read the cached tag plus archive.
  - Fetch the latest release tag; warnings fall back to a stale cache when present.
  - Reuse the cache when archive and tag match; otherwise download and write metadata.
  - Fall back to a stale archive when metadata write or download fails.
- **Helper Functions**: `cache_dir`, `read_cached_tag`, `fetch_latest_release`, `download_asset`, `write_metadata`, `stale_or_none`.

### `stale_or_none(archive, log)` and `read_cached_tag(archive, metadata)`

- **Input Format**: Cache archive path, metadata path, and log buffer.
- **Output Format**: Stale archive path or `None`; cached tag string or `None`.
- **Brief Process**:
  - Log and return the existing archive when present.
  - Treat a missing archive or invalid metadata as no cached tag.
  - Trim and reject empty cached tags.
- **Helper Functions**: None.

### `write_metadata(path, tag) -> Result<(), String>`

- **Input Format**: Metadata path and release tag.
- **Output Format**: Written pretty JSON with a trailing newline.
- **Brief Process**:
  - Create parent directories when needed.
  - Serialize `{ "tag": tag }` and write the file.
- **Helper Functions**: None.

### `cache_dir()`, `home_dir()`, and `windows_home_drive_path()`

- **Input Format**: `HOME`, `USERPROFILE`, `HOMEDRIVE`, and `HOMEPATH` environment values.
- **Output Format**: Cache directory or home directory path.
- **Brief Process**:
  - Prefer `USERPROFILE` on Windows, then drive plus path, then `HOME`.
  - Use `HOME` on non-Windows platforms and reject empty values.
  - Join `.agent-guard/cache` and report a readable error when home is unavailable.
- **Helper Functions**: None.

### `api_base()` and `http_agent()`

- **Input Format**: `GITHUB_API_URL` environment value or defaults.
- **Output Format**: Trimmed API base URL and a timeout-configured `ureq` agent.
- **Brief Process**:
  - Trim trailing slashes and ignore empty API overrides.
  - Default to `https://api.github.com`.
  - Build a 5-second agent for metadata and asset requests.
- **Helper Functions**: None.

### `fetch_latest_release()` and `parse_release(body)`

- **Input Format**: API base environment and latest-release JSON body.
- **Output Format**: `ReleaseInfo` with tag and asset URL, or an error.
- **Brief Process**:
  - Request `/repos/<repo>/releases/latest` with GitHub headers.
  - Require a non-empty `tag_name`.
  - Require an `agents-exm.zip` asset with a non-empty download URL.
- **Helper Functions**: `api_base`, `http_agent`.

### `download_asset(url, archive) -> Result<(), String>`

- **Input Format**: Asset URL and cache archive path.
- **Output Format**: Atomically replaced cached archive.
- **Brief Process**:
  - Stream the response with a `MAX_ARCHIVE_BYTES + 1` read cap.
  - Reject oversized archives.
  - Write `agents-exm.zip.tmp`, remove an existing archive, and rename into place.
- **Helper Functions**: `http_agent`.

### `invalidate_cache(archive)`

- **Input Format**: Cache archive path.
- **Output Format**: Best-effort removal of archive and metadata.
- **Brief Process**:
  - Remove the cached archive and sibling metadata file.
  - Ignore removal errors.
- **Helper Functions**: None.

### `extract_archive(archive, root, dest, force, log) -> Result<(), String>`

- **Input Format**: Cache archive, workspace root, `.agents` destination, force flag, and log buffer.
- **Output Format**: Extracted files with `created` or `skipped (exists)` log lines.
- **Brief Process**:
  - Reject archives over `MAX_ENTRIES` and validate every entry name.
  - Skip directory entries and reject symlink entries.
  - Map `agent-guard.toml.exm` to `./agent-guard.toml`; place other entries under `.agents/`.
  - Skip existing targets unless `force` is set, enforce the total byte cap, and write files.
- **Helper Functions**: `relative_entry_name`, `target_path`, `read_entry`, `write_extracted`.

### `relative_entry_name(raw, is_dir) -> Result<String, String>`

- **Input Format**: Raw archive entry name and directory flag.
- **Output Format**: Validated forward-slash relative path.
- **Brief Process**:
  - Trim trailing slashes on directory entries.
  - Reject empty names, leading slashes, backslashes, and drive colons.
  - Reject empty, `.`, and `..` path segments.
- **Helper Functions**: None.

### `target_path(root, dest, relative) -> (PathBuf, String)`

- **Input Format**: Workspace root, `.agents` destination, and validated relative entry.
- **Output Format**: Target path and log label.
- **Brief Process**:
  - Map `agent-guard.toml.exm` to `<root>/agent-guard.toml` with label `agent-guard.toml`.
  - Map all other entries to `<dest>/<relative>` with label `.agents/<relative>`.
- **Helper Functions**: None.

### `read_entry(reader, total)` and `write_extracted(target, label, bytes, log)`

- **Input Format**: Entry reader with bytes already extracted, target path, label, and log buffer.
- **Output Format**: Entry bytes or a written file with a `created` log line.
- **Brief Process**:
  - Cap each read by the remaining extracted-byte budget and reject overflow.
  - Create parent directories before writing.
  - Log `created <label>` after a successful write.
- **Helper Functions**: None.

### `detect_agent()`, `program_extensions()`, `locate_program()`, and `is_executable_file()`

- **Input Format**: `PATH`, `PATHEXT`, and candidate program names.
- **Output Format**: First detected `(AgentCli, PathBuf)` pair or `None`.
- **Brief Process**:
  - Split `PATH` into directories and build Windows extensions from `PATHEXT`.
  - Search `opencode`, then `claude`, then `codex`.
  - Check extension candidates on Windows and executable files on Unix.
- **Helper Functions**: None.

### `agent_command(program, cli, prompt)` and `is_batch_program(path)`

- **Input Format**: Resolved program path, CLI variant, and prompt.
- **Output Format**: Configured `Command` ready to spawn.
- **Brief Process**:
  - Build each CLI's non-interactive arguments.
  - On Windows, invoke `.cmd`/`.bat` programs through `ComSpec /C`.
  - Otherwise execute the resolved path directly.
- **Helper Functions**: None.
