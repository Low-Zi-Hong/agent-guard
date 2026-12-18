use std::fmt::Write;

use crate::models::AppConfig;

/// Pre-commit hook installed by `agent-guard init`.
pub const PRE_COMMIT_HOOK: &str = r#"#!/bin/sh
set -eu

if ! command -v agent-guard >/dev/null 2>&1; then
    echo "agent-guard is not installed; install it before committing." >&2
    exit 1
fi

agent-guard check
"#;

/// Repository rules installed by `agent-guard init`.
pub const RULES_TEMPLATE: &str = r#"# Repository Rules

All contributors and AI agents must follow these rules. English only.

## 1. Single AI Entry Point

- `AGENTS.md` is the only project entry point.
- `CLAUDE.md` must contain exactly one line: `Read AGENTS.md and .agents/rules.md before taking any action.`
- Do not create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files.
- Reusable workflows live in `.agents/skills/<skill-name>/SKILL.md`.

## 2. Size Budgets

- Source files: at most 600 lines.
- Functions and methods: at most 80 lines.
- Markdown files: at most 250 lines.
- CSS, HTML, and static assets are excluded from line limits.
- Never minify or collapse lines (including CSS/HTML) to satisfy limits; split into focused modules.
- Existing caps in `.file-sizes.json` are shrink-only; never raise them.
- If `.file-sizes.json` is missing, treat caps as empty and run remaining checks normally.

## 3. Mirrored Specs (opt-in)

- Every primary source file needs a mirror: `<src_dir>/<path>.<ext>` -> `<spec_dir>/<path>.md`.
- Each spec section must include Input Format, Output Format, Brief Process, and Helper Functions.
- Update the mirror in the same task as the code change.

## 4. Pure Source Directories

- Do not place Markdown files inside source directories.
- Keep documentation in `README.md`, `AGENTS.md`, `.agents/`, or `spec/`.

## 5. Execution Discipline

- Run `agent-guard check` once before finishing; do not run `count` after every edit.
- If terminal execution is disabled, report that checks were not run; never claim they passed.
- Do not delete or rewrite legacy code without explicit approval.
- Mark obsolete code with `@deprecated` before removal.
- Stage explicit paths only; never use `git add .`.
- Commit only when asked and never bypass hooks.

## 6. Handoff Log (opt-in)

- When `enforce_handoff = true` in `agent-guard.toml`, prepend a new entry to `.agents/handoff.md` and keep the latest three entries.
"#;

/// Agent skill installed by `agent-guard init`.
pub const SKILL_TEMPLATE: &str = r#"---
name: agent-guard
description: Inspect file and function size budgets, validate repository architecture guards, and synchronize managed preset Markdown files with agent-guard.
---

# agent-guard

Use this skill when you need to measure repository size budgets or validate architecture guards before finishing a task.

## Commands

### Count lines and functions

```sh
agent-guard count <paths> --json
agent-guard countline <paths> --json
```

- `count` and `countline` are aliases.
- Accepts one or more files or directories.
- Markdown reports total lines against `max_markdown_lines` or its ratchet cap.
- Source files report non-blank lines against `max_file_lines` or their ratchet cap, plus every detected function against `max_function_lines` or its ratchet cap.
- Other text files report total and non-blank lines.
- `--json` prints one structured object with `limits`, `files`, and `errors`.
- Exit code `0` means every target was readable, even when a budget is `OVER`.
- Use `count` only for targeted inspection; `check` is the completion gate.

### Validate architecture guards

```sh
agent-guard check
agent-guard check --all
agent-guard check --json
```

- `check` is the default command; it scans git-changed and untracked files, falling back to a full scan outside Git.
- `--all` scans the entire repository.
- Passing text output is exactly `OK`; failures print one line per issue with a fix hint.
- `--json` prints `{ "passed": bool, "errors": [...], "warnings": [...], "messages": [...] }`.
- Exit code `1` when `errors` is non-empty, `0` otherwise.
- `--sync` pulls newer managed presets before checking.

### Refresh the ratchet baseline

```sh
agent-guard baseline
```

- Snapshots current over-limit entries as shrink-only caps in `.file-sizes.json`.
- Use only for intentional legacy debt; never raise an existing cap.

### Pull managed presets

```sh
agent-guard update
agent-guard update --dry-run
```

- Replaces missing, invalid, or older local preset Markdown files from GitHub.
- `--dry-run` reports pending changes without writing.
- Presets are configured under `[presets]` in `agent-guard.toml`.

## Workflow

1. Run `agent-guard check` once before finishing (do not run `count` after every edit); use `--all` for a full scan.
2. Fix every reported issue; never minify or collapse lines (including CSS/HTML) to satisfy limits. CSS, HTML, and static assets are excluded from line caps.
3. Use `agent-guard baseline` only for intentional legacy debt; never raise caps.
4. If terminal execution is disabled, report that checks were not run; never claim they passed.
5. Parse `--json` output directly when machine-readable findings are needed.
"#;

/// Rolling three-entry session handoff template.
pub const HANDOFF_TEMPLATE: &str = r#"# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

## [YYYY-MM-DD HH:MM] <Scope> - <Status>

**Changed Files**:
- `<path>`: <purpose>

**Decisions**:
- <architectural boundary applied>

**Guard Status**:
- `agent-guard check`: <pass/fail>; legacy caps reduced: <count>

**Next Step / Traps**:
- <exact next action and warnings>

## [YYYY-MM-DD HH:MM] <Scope> - <Status>

**Changed Files**:
- `<path>`: <purpose>

**Decisions**:
- <architectural boundary applied>

**Guard Status**:
- `agent-guard check`: <pass/fail>; legacy caps reduced: <count>

**Next Step / Traps**:
- <exact next action and warnings>

## [YYYY-MM-DD HH:MM] <Scope> - <Status>

**Changed Files**:
- `<path>`: <purpose>

**Decisions**:
- <architectural boundary applied>

**Guard Status**:
- `agent-guard check`: <pass/fail>; legacy caps reduced: <count>

**Next Step / Traps**:
- <exact next action and warnings>
"#;

/// Project README generated for the repository root.
pub fn project_readme_template(project: &str, apps: &[AppConfig]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {project}");
    out.push_str(
        "\n<One-paragraph project overview. Replace this placeholder.>\n\n\
         ## Architecture\n\n\
         ```text\n\
         +-------------------+        +-------------------+\n\
         |     <app>         |  --->  |     <app>         |\n\
         +-------------------+        +-------------------+\n\
         ```\n\n\
         Replace this placeholder with the real service or package boundaries.\n\n\
         ## Applications\n\n\
         | App | Root | Source | Spec | README |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    for app in apps {
        let source = app_path(app, &app.src_dir);
        let spec = app_path(app, &app.spec_dir);
        let readme = app_path(app, "README.md");
        let _ = writeln!(
            out,
            "| `{}` | `{}` | `{source}/` | `{spec}/` | `{readme}` |",
            app.name, app.root
        );
    }
    out.push_str(
        "\n## Cross-App Development\n\n\
         1. Install the toolchain for each app listed in its README.\n\
         2. Copy `.env.example` to `.env` in each app that requires one.\n\
         3. Start shared dependencies first, then run each app in its own terminal.\n\
         4. Run `agent-guard check` before opening a pull request.\n\n\
         ## Environment\n\n\
         | Variable | App | Purpose |\n\
         | --- | --- | --- |\n\
         | `<NAME>` | `<app>` | <purpose> |\n\n\
         ## Commands\n\n\
         ```sh\n\
         agent-guard init --apps backend,web,admin\n\
         agent-guard count src --json\n\
         agent-guard check\n\
         agent-guard check --json\n\
         agent-guard baseline\n\
         ```\n\n\
         ## Verification\n\n\
         - Run each app's test command.\n\
         - `agent-guard check` must pass.\n",
    );
    out
}

/// Per-application README generated for every app root.
pub fn app_readme_template(app: &AppConfig) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# {}", app.name);
    out.push_str(
        "\n## Overview\n\n\
         <Describe the app responsibilities and boundaries.>\n\n\
         ## Environment\n\n\
         ```sh\n\
         cp .env.example .env\n\
         ```\n\n\
         | Variable | Purpose |\n\
         | --- | --- |\n\
         | `<NAME>` | <purpose> |\n\n\
         ## Setup\n\n\
         ```sh\n\
         <install command>\n\
         ```\n\n\
         ## Run\n\n\
         ```sh\n\
         <run command>\n\
         ```\n\n\
         ## Test\n\n\
         ```sh\n\
         <test command>\n\
         ```\n\n\
         ## Notes\n\n",
    );
    let _ = writeln!(out, "- Source: `{}/`", app.src_dir);
    let _ = writeln!(out, "- Spec: `{}/`", app.spec_dir);
    let _ = writeln!(out, "- Do not place Markdown files in `{}/`.", app.src_dir);
    out
}

/// `AGENTS.md` with just-in-time spec loading, the repository map, and the AI routing table.
pub fn agents_template(project: &str, apps: &[AppConfig]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# AGENTS.md\n\nSingle entry point for AI agents working in `{project}`."
    );
    push_jit_spec_loading(&mut out);
    push_repository_map(&mut out, apps);
    out.push_str(
        "\n## Session Loop\n\n\
         1. Read this file and `.agents/rules.md`.\n\
         2. Read the latest three entries in `.agents/handoff.md`.\n\
         3. Load only the target spec through the Repository Map; never bulk-read `spec/`.\n\
         4. Finish by running `agent-guard check` once (do not run `count` after every edit); `--all` scans the full repository.\n\n\
         ## AI Routing Table\n\n\
         | App | Root | Source | Spec | README |\n\
         | --- | --- | --- | --- | --- |\n",
    );
    for app in apps {
        let source = app_path(app, &app.src_dir);
        let spec = app_path(app, &app.spec_dir);
        let readme = app_path(app, "README.md");
        let _ = writeln!(
            out,
            "| `{}` | `{}` | `{source}/` | `{spec}/` | `{readme}` |",
            app.name, app.root
        );
    }
    out.push_str(
        "\n## Commands\n\n\
         ```sh\n\
         cargo build --release\n\
         agent-guard init --apps backend,web,admin\n\
         agent-guard count src --json\n\
         agent-guard check\n\
         agent-guard check --all\n\
         agent-guard check --json\n\
         agent-guard update\n\
         agent-guard baseline\n\
         ```\n\n\
         ## Forbidden Dependencies\n\n\
         - No new package, framework, database, or service without explicit human approval.\n\
         - No duplicate AI configuration directories or files.\n\
         - No Markdown files inside source directories.\n\
         - No raised ratchet caps.\n\n\
         ## Working Rules\n\n\
         - English only in code, comments, docs, and generated templates.\n\
         - Keep every source file under 600 lines and every function under 80 lines.\n\
         - Keep every Markdown file under 250 lines.\n\
         - Never minify or collapse lines (including CSS/HTML) to satisfy limits; CSS, HTML, and static assets are excluded from line caps.\n\
         - If terminal execution is disabled, report that checks were not run; never claim they passed.\n\
         - Update the mirrored spec when behavior changes.\n\
         - Stage explicit paths only; never use `git add .`.\n\
         - Commit only when asked and never bypass hooks.\n",
    );
    out
}

fn push_jit_spec_loading(out: &mut String) {
    out.push_str(
        "\n## Just-In-Time Spec Loading (Save Tokens — Do NOT Bulk-Read `spec/`)\n\n\
         Never scan or read the entire `spec/` directory upfront. Load mirrored specs strictly on demand using 1-to-1 path mapping (`<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md`):\n\n\
         1. **Before Modifying a File**: Read ONLY its mirrored `<app>/spec/<path>.md` first to check existing contracts, then open the source file.\n\
         2. **Before Calling/Importing Another Module**: Read ONLY that module's \
         `<app>/spec/<path>.md` (`In / Out / Flow`). Do **NOT** read the raw source file of a \
         dependency unless its spec is missing or broken.\n\
         3. **Directory Map Routing**: Use the Repository Map below to locate the right module first—never grep or read unrelated directories.\n",
    );
}

fn push_repository_map(out: &mut String, apps: &[AppConfig]) {
    out.push_str(
        "\n## Repository Map\n\n\
         | Path | Responsibility |\n\
         | :--- | :--- |\n\
         | `<app>/src/` | Primary application source code (1:1 mirrored in `<app>/spec/`) |\n\
         | `.agents/rules.md` | Universal engineering, size-ratchet, and workflow rules |\n\
         | `.agents/handoff.md` | Dual-track architectural decisions and rolling session handoff log |\n\
         | `.agents/skills/` | Reusable AI workflows, including the `agent-guard` skill |\n\
         | `agent-guard.toml` | Thresholds, policy flags, and app routing |\n\
         | `.file-sizes.json` | Shrink-only ratchet caps |\n",
    );
    for app in apps {
        let source = app_path(app, &app.src_dir);
        let spec = app_path(app, &app.spec_dir);
        let _ = writeln!(
            out,
            "| `{source}/` | Application source for `{}` (1:1 mirrored in `{spec}/`) |",
            app.name
        );
    }
}

/// `agent-guard.toml` with thresholds, checks, and app routing.
pub fn agent_config_template(apps: &[AppConfig]) -> String {
    let mut out = String::from(
        "# agent-guard configuration.\n\
         max_file_lines = 600\n\
         max_function_lines = 80\n\
         max_markdown_lines = 250\n\
         max_line_length = 200\n\
         forbidden_paths_mode = \"error\"\n\
         enforce_claude_pointer = true\n\
         pointer_files = [\"CLAUDE.md\"]\n\
         forbid_md_in_src = true\n\
         spec_mirror_mode = \"off\"\n\
         enforce_handoff = false\n\
         \n\
         [presets]\n\
         repo = \"Low-Zi-Hong/agent-guard\"\n\
         branch = \"main\"\n\
         auto_update_on_check = false\n\
         \n\
         [[presets.files]]\n\
         local = \".agents/rules.md\"\n\
         remote = \".agents.exm/rules.md\"\n",
    );
    for app in apps {
        let _ = writeln!(
            out,
            "\n[[apps]]\nname = {:?}\nroot = {:?}\nsrc_dir = {:?}\nspec_dir = {:?}",
            app.name, app.root, app.src_dir, app.spec_dir
        );
    }
    out
}

/// GitHub Actions workflow installed by `agent-guard init`.
pub fn agent_guard_workflow_template() -> String {
    let version = env!("CARGO_PKG_VERSION");
    let url = format!(
        "https://github.com/Low-Zi-Hong/agent-guard/releases/download/v{version}/agent-guard-linux-x86_64"
    );
    format!(
        r#"name: agent-guard

on:
  push:
    branches: ["main"]
  pull_request:

permissions:
  contents: read

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - name: Check out repository
        uses: actions/checkout@v4

      - name: Install agent-guard v{version}
        run: |
          curl -fsSL -o agent-guard \
            {url}
          chmod +x agent-guard
          sudo mv agent-guard /usr/local/bin/agent-guard

      - name: Run agent-guard
        run: agent-guard check --all
"#
    )
}

fn app_path(app: &AppConfig, child: &str) -> String {
    if app.root == "." {
        child.to_string()
    } else if child.is_empty() {
        app.root.clone()
    } else {
        format!("{}/{}", app.root, child)
    }
}
