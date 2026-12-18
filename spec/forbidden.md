# src/forbidden.rs

## Purpose

Detects Git-tracked tool-specific files and directories that must stay untracked, reports them as `forbidden_path` findings in `warn` or `error` mode, skips outside Git with an INFO line, and appends the default entries to `.gitignore` during `init`.

## Constants

- `DEFAULT_FORBIDDEN_PATHS`: default forbidden directories and files (`.claude/`, `.cursor/`, `.gemini/`, `.junie/`, `.windsurf/`, `.roo/`, `.continue/`, `.agent/`, `.clinerules`, `.cursorrules`, `.windsurfrules`, `.github/copilot-instructions.md`, `AGENT.md`, `.aider*`).
- `RULE`: `FORBIDDEN`; `RULE_ID`: `forbidden_path`; `HINT`: `git rm --cached it and add to .gitignore`.
- `SKIPPED_INFO`: `INFO forbidden_paths skipped (not a git repository)`.
- `GEMINI_FILE`: `GEMINI.md`, forbidden only when not listed in effective `pointer_files`.

## Functions

### `check(root, config, report)`

- **Input Format**: Workspace root, loaded `AgentGuardConfig`, and shared policy report.
- **Output Format**: Adds `forbidden_path 1/0` errors in `error` mode or warnings in `warn` mode, or one INFO line outside Git.
- **Brief Process**:
  - Return immediately when `forbidden_paths_mode` is `Off`.
  - List Git-tracked files with `git ls-files`; emit `SKIPPED_INFO` and return when Git fails.
  - Build default patterns, conditionally add `GEMINI.md`, and append `forbidden_paths_extra`.
  - Skip paths matched by `forbidden_paths_allow` or no forbidden pattern.
  - Push an error or warning per matched path with the exact `git rm --cached` hint.
- **Helper Functions**: `tracked_files`, `forbidden_patterns`, `allowed`, `matches_pattern`, `PolicyViolation::with_diagnostic`.

### `tracked_files(root) -> Option<Vec<String>>`

- **Input Format**: Workspace root directory.
- **Output Format**: Sorted, deduplicated tracked relative paths, or `None` outside a Git repository.
- **Brief Process**:
  - Run `git ls-files` in the workspace root.
  - Return `None` on spawn or exit failure.
  - Trim non-empty lines, sort, and deduplicate paths.
- **Helper Functions**: `Command`.

### `forbidden_patterns(config) -> Vec<String>`

- **Input Format**: Loaded `AgentGuardConfig`.
- **Output Format**: Ordered list of pattern strings to match tracked paths.
- **Brief Process**:
  - Start with every entry in `DEFAULT_FORBIDDEN_PATHS`.
  - Add `GEMINI.md` when it is absent from `effective_pointer_files()`.
  - Append every `forbidden_paths_extra` entry.
- **Helper Functions**: `AgentGuardConfig::effective_pointer_files`.

### `allowed(path, allow) -> bool` and `matches_pattern(pattern, path) -> bool`

- **Input Format**: Repository-relative path and a configured pattern or allow list.
- **Output Format**: `true` when the pattern matches the path or the path is allowed.
- **Brief Process**:
  - Normalize separators and strip leading `./`.
  - Match trailing-slash directory patterns by path component so `.agent/` does not match `.agents/`.
  - Match slash-containing patterns by full path (wildcards supported) and basename patterns by file name.
  - Support `*` and `?` wildcards through `wildcard_match`.
- **Helper Functions**: `normalize`, `has_wildcard`, `wildcard_match`.

### `wildcard_match(pattern, text) -> bool`

- **Input Format**: One wildcard pattern and one text value.
- **Output Format**: `true` when the entire text matches the pattern.
- **Brief Process**:
  - Walk characters while tracking the last `*` position and backtrack mark.
  - Match `?` against any single character.
  - Return whether the pattern is exhausted after collapsing trailing `*`.
- **Helper Functions**: None.

### `append_gitignore(root, log) -> Result<(), String>`

- **Input Format**: Workspace root and mutable init log buffer.
- **Output Format**: Creates or appends `.gitignore`, or records a skip; returns readable I/O errors.
- **Brief Process**:
  - Read existing `.gitignore` when present and collect trimmed lines.
  - Append only `DEFAULT_FORBIDDEN_PATHS` entries not already present.
  - Preserve existing content and add a newline before appending when needed.
  - Log `created .gitignore`, `updated .gitignore`, or `skipped (exists) .gitignore`.
- **Helper Functions**: `DEFAULT_FORBIDDEN_PATHS`.
