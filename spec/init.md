# src/init.rs

## Purpose

Scaffolds the standardized repository architecture, installs the pre-commit hook, configures Git hooks, and writes the initial ratchet baseline.

## Types

### `InitOptions`

- **Input Format**: Parsed `--apps` names and `--force`, plus `--run`.
- **Output Format**: Options consumed by `run`.
- **Brief Process**:
  - Store the requested app names.
  - Store whether existing files may be overwritten.
  - Store whether a detected local agent CLI should run.
- **Helper Functions**: None.

## Functions

### `run(options) -> Result<(), String>`

- **Input Format**: `InitOptions` and the current working directory.
- **Output Format**: `Ok(())` after scaffolding, or a readable error string.
- **Brief Process**:
  - Resolve the project name and app layouts.
  - Load existing `agent-guard.toml` or defaults so optional AGENTS/handoff sections follow current policy.
  - Scaffold governance files and app directories, then append default forbidden paths to `.gitignore` without duplicates.
  - Refresh the `agents-exm.zip` cache and unpack it into `.agents/`, falling back to the embedded `init.md`.
  - Configure Git hooks, initialize `.file-sizes.json`, and print every log line.
  - After success, launch a detected agent CLI or print the `.agents/init.md` prompt.
- **Helper Functions**: `project_name`, `build_apps`, `AgentGuardConfig::load_or_default`, `scaffold_governance`, `scaffold_apps`, `agent_exm::prepare`, `configure_git_hooks`, `initialize_baseline`, `finish_agent_handoff`.

### `finish_agent_handoff(root, init_md_ready, run) -> Result<(), String>`

- **Input Format**: Workspace root, `.agents/init.md` readiness flag, and the `--run` flag.
- **Output Format**: `Ok(())` or a readable agent handoff error.
- **Brief Process**:
  - Fail when `--run` is requested without `.agents/init.md`.
  - Do nothing when the prompt is unavailable and `--run` is false.
  - Launch the detected agent CLI when `--run` is set; otherwise print the prompt.
- **Helper Functions**: `agent_exm::run_agent`, `agent_exm::print_prompt`.

### `project_name(root) -> String`

- **Input Format**: Workspace root path.
- **Output Format**: Final directory name, or `app` when unavailable.
- **Brief Process**:
  - Read the final path component.
  - Fall back to `app` for empty or non-UTF-8 names.
- **Helper Functions**: None.

### `build_apps(root, names, project) -> Result<Vec<AppConfig>, String>`

- **Input Format**: Workspace root, requested app names, and the project name.
- **Output Format**: Resolved multi-app layouts, a detected single-app layout, or an empty list when no source directory exists.
- **Brief Process**:
  - Use `default_apps` when no names were supplied.
  - Validate each explicit name and drop duplicates.
  - Build `AppConfig::named` entries rooted at the app name.
- **Helper Functions**: `default_apps`, `valid_app_name`, `AppConfig::named`.

### `default_apps(root, project) -> Vec<AppConfig>`

- **Input Format**: Workspace root and project name.
- **Output Format**: One root app configured with a detected source directory, or an empty list.
- **Brief Process**:
  - Detect the source directory with `detect_source_dir`.
  - Return an empty list when no source directory is present.
  - Otherwise build `AppConfig::single` and set its `src_dir`.
- **Helper Functions**: `detect_source_dir`, `AppConfig::single`.

### `detect_source_dir(root) -> Option<&'static str>`

- **Input Format**: Workspace root path.
- **Output Format**: `Some("app")` for Laravel, `Some("src")` for an existing `src/`, or `None`.
- **Brief Process**:
  - Detect Laravel when both `composer.json` and `artisan` are files.
  - Otherwise use the existing `src/` directory when present.
  - Return `None` when neither layout exists.
- **Helper Functions**: None.

### `valid_app_name(name) -> bool`

- **Input Format**: One candidate app directory name.
- **Output Format**: `true` when the name is a safe relative directory.
- **Brief Process**:
  - Reject empty names, `.`, `..`, and names starting with `.`.
  - Reject forward and backward path separators.
- **Helper Functions**: None.

### `scaffold_governance(root, project, apps, agent_config, force, log)`

- **Input Format**: Workspace root, project name, app list, loaded `AgentGuardConfig`, force flag, and log buffer.
- **Output Format**: Writes or skips root governance files.
- **Brief Process**:
  - Write `README.md`, config-aware `AGENTS.md`, `CLAUDE.md`, and `agent-guard.toml`.
  - Write embedded `.agents/rules.md`; write `.agents/handoff.md` only when `enforce_handoff = true`.
  - Write both `.gitkeep` files and create `.agents/skills/agent-guard/SKILL.md` when missing, regardless of `--force`.
  - Write the pinned `.github/workflows/agent-guard.yml` workflow.
  - Write `.githooks/pre-commit` and mark it executable.
- **Helper Functions**: `write`, `mark_executable`, `agents_template`, template builders.

### `scaffold_apps(root, apps, force, log)`

- **Input Format**: Workspace root, app list, force flag, and log buffer.
- **Output Format**: Creates each resolved app's source and spec directories; no-op when the app list is empty.
- **Brief Process**:
  - Iterate only resolved apps; skip all directory creation when `apps` is empty.
  - Ensure `<src_dir>/` and `<spec_dir>/` exist.
  - Write `<spec_dir>/.gitkeep`.
  - Write `<app>/README.md` for named apps; the root app uses the project README.
- **Helper Functions**: `ensure_dir`, `write`, `relative_path`, `AppConfig::readme_path`, `app_readme_template`.

### `ensure_dir(root, path, log)`

- **Input Format**: Workspace root, target directory, and log buffer.
- **Output Format**: Creates the directory or records a skip.
- **Brief Process**:
  - Return early when the directory already exists.
  - Create parent directories and log `created` or `skipped (exists)`.
- **Helper Functions**: `relative_path`.

### `write(root, relative, contents, force, log)`

- **Input Format**: Workspace root, relative path, contents, force flag, and log buffer.
- **Output Format**: Creates or overwrites a file, or records a skip.
- **Brief Process**:
  - Skip existing files unless `force` is set.
  - Create parent directories, write the contents, and log the outcome.
- **Helper Functions**: None.

### `relative_path(root, path) -> String`

- **Input Format**: Workspace root and an absolute or joined path.
- **Output Format**: Forward-slash relative path.
- **Brief Process**:
  - Strip the workspace prefix when possible.
  - Replace backslashes with forward slashes.
- **Helper Functions**: None.

### `configure_git_hooks(root, log)`

- **Input Format**: Workspace root and log buffer.
- **Output Format**: Updates `core.hooksPath` when `.git` exists.
- **Brief Process**:
  - Skip when `.git` is absent.
  - Run `git config core.hooksPath .githooks`.
  - Log success or a manual-command warning.
- **Helper Functions**: None.

### `initialize_baseline(root, force, log)`

- **Input Format**: Workspace root, force flag, and log buffer.
- **Output Format**: Writes `.file-sizes.json` or records a skip.
- **Brief Process**:
  - Skip an existing baseline unless `force` is set.
  - Preserve `generated` entries and choose effective limits.
  - Scan, keep only over-limit entries, save, and log cap counts.
- **Helper Functions**: `AgentGuardConfig::load_or_default`, `Config::load`, `scan_workspace`, `baseline_from_scan`, `Config::save`.

### `mark_executable(path)`

- **Input Format**: Path to the pre-commit hook.
- **Output Format**: `Ok(())` after permissions are updated.
- **Brief Process**:
  - On Unix, add execute bits to the existing mode.
  - On non-Unix platforms, do nothing.
- **Helper Functions**: None.
