# src/templates.rs

## Purpose

Stores English templates and template builders written by `agent-guard init`.

## Constants

### `PRE_COMMIT_HOOK`

- **Input Format**: Compile-time string constant.
- **Output Format**: POSIX shell hook content.
- **Brief Process**:
  - Use `set -eu` for fail-fast behavior.
  - Verify `agent-guard` is available on `PATH`.
  - Run `agent-guard check` before every commit.
- **Helper Functions**: None.

### `RULES_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Starter `.agents/rules.md` content.
- **Brief Process**:
  - Start without a preset version header so `update` replaces the starter dynamically.
  - Summarize the single AI entry point, size budgets, CSS/HTML exclusion, and no-minify rule.
  - Document optional mirrored specs and handoff log, pure source directories, and missing-baseline behavior.
  - State run-check-once, terminal-disabled honesty, and commit discipline.
- **Helper Functions**: None.

### `SKILL_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Agent skill Markdown with YAML frontmatter.
- **Brief Process**:
  - Declare `name: agent-guard` and a description.
  - Document `count <paths> --json` and `countline` as targeted inspection tools.
  - Document terse `check`/`check --all`, `check --json`, `baseline`, and `update`.
  - Describe incremental defaults, JSON fields, exit codes, and no-minify/terminal-disabled workflow rules.
- **Helper Functions**: None.

### `HANDOFF_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Rolling three-entry `.agents/handoff.md` template.
- **Brief Process**:
  - Show the exact entry heading.
  - Include Changed Files, Decisions, Guard Status, and Next Step sections.
  - Repeat three placeholder entries.
- **Helper Functions**: None.

## Functions

### `project_readme_template(project, apps) -> String`

- **Input Format**: Project name and resolved app list.
- **Output Format**: Root `README.md` content.
- **Brief Process**:
  - Add the overview and architecture-diagram placeholders.
  - Render the app table with root, source, spec, and README paths.
  - Add cross-app development, environment, commands, and verification sections.
- **Helper Functions**: `app_path`.

### `app_readme_template(app) -> String`

- **Input Format**: One `AppConfig`.
- **Output Format**: `<app>/README.md` content.
- **Brief Process**:
  - Add overview, environment, setup, run, and test placeholders.
  - Document the source and spec directories.
  - Remind contributors not to place Markdown in the source directory.
- **Helper Functions**: None.

### `agents_template(project, apps) -> String`

- **Input Format**: Project name and resolved app list.
- **Output Format**: Root `AGENTS.md` content with just-in-time spec loading and the repository map.
- **Brief Process**:
  - Render the Just-In-Time Spec Loading rules and Repository Map near the top.
  - Document the session loop, per-app routing table, and `check`/`check --all` commands.
  - List forbidden dependencies, no-minify/CSS exclusion, terminal-disabled honesty, and working rules.
- **Helper Functions**: `app_path`, `push_jit_spec_loading`, `push_repository_map`.

### `push_jit_spec_loading(out)`

- **Input Format**: Mutable `AGENTS.md` buffer.
- **Output Format**: Appends the Just-In-Time Spec Loading section.
- **Brief Process**:
  - Forbid bulk-reading the `spec/` directory.
  - State the 1-to-1 source-to-spec path mapping.
  - List the modify, dependency, and directory-routing rules.
- **Helper Functions**: None.

### `push_repository_map(out, apps)`

- **Input Format**: Mutable `AGENTS.md` buffer and resolved app list.
- **Output Format**: Appends the Repository Map table.
- **Brief Process**:
  - Write the required source, rules, and handoff rows.
  - Add one source row per app with its mirrored spec directory.
  - Keep one responsibility per path.
- **Helper Functions**: `app_path`.

### `agent_config_template(apps) -> String`

- **Input Format**: Resolved app list.
- **Output Format**: `agent-guard.toml` content.
- **Brief Process**:
  - Write the default thresholds and policy flags, including `max_line_length = 200`.
  - Set `forbidden_paths_mode = "error"` and `pointer_files = ["CLAUDE.md"]` while keeping `enforce_claude_pointer = true`.
  - Set opt-in defaults `spec_mirror_mode = "off"` and `enforce_handoff = false`.
  - Emit `[presets]` with the default GitHub repository and rules mapping.
  - Emit one `[[apps]]` table per app with `name`, `root`, `src_dir`, and `spec_dir`.
- **Helper Functions**: None.

### `agent_guard_workflow_template() -> String`

- **Input Format**: Compile-time package version.
- **Output Format**: `.github/workflows/agent-guard.yml` content.
- **Brief Process**:
  - Pin the release download URL to `v<CARGO_PKG_VERSION>` and the Linux x86_64 asset.
  - Install the binary into `/usr/local/bin/agent-guard`.
  - Run `agent-guard check --all` on push to `main` and pull requests.
- **Helper Functions**: None.

### `app_path(app, child) -> String`

- **Input Format**: One app and a child path (or `README.md`).
- **Output Format**: Repository-relative path using forward slashes.
- **Brief Process**:
  - Return `child` unchanged for the root app.
  - Prefix `child` with `app.root` for named apps.
  - Return `app.root` when the child is empty.
- **Helper Functions**: None.
