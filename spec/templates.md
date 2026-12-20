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

- **Input Format**: Compile-time `include_str!` constant from `.agents.exm/rules.md`.
- **Output Format**: Canonical `.agents/rules.md` preset identical byte-for-byte to `.agents.exm/rules.md`.
- **Brief Process**:
  - Embed the versioned canonical rules preset including its `agent-guard-preset` header.
  - Document session loop, size budgets without framework-specific controller/route limits, CSS/HTML exclusion, and no-minify rules.
  - Keep boundaries, layout, and optional module instructions aligned with the canonical file.
- **Helper Functions**: None.

### `INIT_TEMPLATE`

- **Input Format**: Compile-time `include_str!` constant from `.agents.exm/init.md`.
- **Output Format**: Canonical `.agents/init.md` initialization blueprint preset.
- **Brief Process**:
  - Embed the versioned canonical blueprint including its `agent-guard-preset` header.
  - Supply `.agents/init.md` when the release archive or cache is unavailable.
- **Helper Functions**: None.

### `SKILL_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Terse agent skill Markdown with YAML frontmatter, at most 20 lines.
- **Brief Process**:
  - Declare `name: agent-guard` and a concise description.
  - Summarize `count <paths> --json`, `check --json`/`--all`/`--sync`, `baseline`, and `update [--dry-run]`.
  - Require running `check` once before finishing, fixing issues with up to 2 retries, never minifying or deleting tests, and reporting `checks not run` when terminal execution is disabled.
- **Helper Functions**: None.

### `HANDOFF_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Rolling three-entry `.agents/handoff.md` template.
- **Brief Process**:
  - Show the heading and prepend-at-top instruction.
  - Include three placeholder decision lines in the `- [YYYY-MM-DD] [folder] [ACTIVE] — ...` format.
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

### `agents_template(project, apps, config) -> String`

- **Input Format**: Project name, resolved app list, and loaded `AgentGuardConfig`.
- **Output Format**: Root `AGENTS.md` content with optional spec/handoff sections.
- **Brief Process**:
  - Render Just-In-Time Spec Loading only when `spec_mirror_mode != off`.
  - Render Repository Map with the handoff row only when `enforce_handoff = true`.
  - Number session loop steps dynamically, including handoff and spec steps only when enabled.
  - Add the routing table, commands, and working rules.
- **Helper Functions**: `app_path`, `push_jit_spec_loading`, `push_repository_map`, `push_step`, `push_working_rules`.

### `push_step(out, step, text)`

- **Input Format**: Mutable `AGENTS.md` buffer, mutable step counter, and step text.
- **Output Format**: Appends one numbered session-loop line and increments the counter.
- **Brief Process**:
  - Write `{step}. {text}` as a line.
  - Increment the step number.
- **Helper Functions**: None.

### `push_working_rules(out)`

- **Input Format**: Mutable `AGENTS.md` buffer.
- **Output Format**: Appends the Forbidden Dependencies and Working Rules sections.
- **Brief Process**:
  - List dependency, duplicate-config, pure-source, and ratchet rules.
  - List English-only, size, no-minify, terminal-disabled honesty, spec-update, staging, and hook rules.
- **Helper Functions**: None.

### `push_jit_spec_loading(out)`

- **Input Format**: Mutable `AGENTS.md` buffer.
- **Output Format**: Appends the Just-In-Time Spec Loading section.
- **Brief Process**:
  - Forbid bulk-reading the `spec/` directory.
  - State the 1-to-1 source-to-spec path mapping.
  - List the modify, dependency, and directory-routing rules.
- **Helper Functions**: None.

### `push_repository_map(out, apps, handoff_enabled)`

- **Input Format**: Mutable `AGENTS.md` buffer, resolved app list, and handoff-enabled flag.
- **Output Format**: Appends the Repository Map table.
- **Brief Process**:
  - Write the source and rules rows, plus the handoff row only when enabled.
  - Add skill, config, and ratchet rows, then one source row per app with its mirrored spec directory.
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
  - Check out the repository with `fetch-depth: 0`.
  - Pin the release download URL to `v<CARGO_PKG_VERSION>` and the Linux x86_64 asset, installing into `/usr/local/bin/agent-guard`.
  - On pull requests run `agent-guard check --all --base origin/${{ github.base_ref }}`; on push run `agent-guard check --all`.
- **Helper Functions**: None.

### `app_path(app, child) -> String`

- **Input Format**: One app and a child path (or `README.md`).
- **Output Format**: Repository-relative path using forward slashes.
- **Brief Process**:
  - Return `child` unchanged for the root app.
  - Prefix `child` with `app.root` for named apps.
  - Return `app.root` when the child is empty.
- **Helper Functions**: None.
