use std::fmt::Write;

use crate::models::{AgentGuardConfig, AppConfig, SpecMirrorMode};

/// Pre-commit hook installed by `agent-guard init`.
pub const PRE_COMMIT_HOOK: &str = r#"#!/bin/sh
set -eu

if ! command -v agent-guard >/dev/null 2>&1; then
    echo "agent-guard is not installed; install it before committing." >&2
    exit 1
fi

agent-guard check
"#;

/// Canonical repository rules installed by `agent-guard init`.
pub const RULES_TEMPLATE: &str = include_str!("../.agents.exm/rules.md");

/// Canonical initialization blueprint used when the release archive is unavailable.
pub const INIT_TEMPLATE: &str = include_str!("../.agents.exm/init.md");

/// Terse agent skill installed by `agent-guard init`.
pub const SKILL_TEMPLATE: &str = r#"---
name: agent-guard
description: Inspect file/function budgets, validate architecture guards, and sync presets.
---

# agent-guard

- `agent-guard count <paths> --json`: measure files, functions, and Markdown against limits and caps.
- `agent-guard check --json`: scan changed/untracked files; use `--all` for a full scan; `--sync` pulls presets.
- `agent-guard baseline`: grandfather intentional legacy debt as shrink-only caps; never raise caps.
- `agent-guard update [--dry-run]`: pull missing or newer configured preset Markdown files.

## Workflow
1. Run `agent-guard check` once before finishing (never `count` after every edit); use `--all` for the full repository.
2. Fix every reported issue and re-run with up to 2 retries; never minify, collapse lines, or delete/skip tests.
3. If terminal execution is disabled, report `checks not run`; never claim they passed.
"#;

/// Rolling three-entry session handoff template.
pub const HANDOFF_TEMPLATE: &str = r#"# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

- [YYYY-MM-DD] [folder] [ACTIVE] — Decision and rejected alternative. Reason.
- [YYYY-MM-DD] [folder] [ACTIVE] — Decision and rejected alternative. Reason.
- [YYYY-MM-DD] [folder] [ACTIVE] — Decision and rejected alternative. Reason.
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

/// `AGENTS.md` with optional just-in-time spec loading, repository map, and routing table.
pub fn agents_template(project: &str, apps: &[AppConfig], config: &AgentGuardConfig) -> String {
    let spec_enabled = config.spec_mirror_mode != SpecMirrorMode::Off;
    let handoff_enabled = config.enforce_handoff;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# AGENTS.md\n\nSingle entry point for AI agents working in `{project}`."
    );
    if spec_enabled {
        push_jit_spec_loading(&mut out);
    }
    push_repository_map(&mut out, apps, handoff_enabled);
    out.push_str(
        "\n## Session Loop\n\n\
         1. Read this file and `.agents/rules.md`.\n",
    );
    let mut step = 2;
    if handoff_enabled {
        push_step(
            &mut out,
            &mut step,
            "Read the latest three entries in `.agents/handoff.md`.",
        );
    }
    if spec_enabled {
        push_step(
            &mut out,
            &mut step,
            "Load only the target spec through the Repository Map; never bulk-read `spec/`.",
        );
    }
    push_step(
        &mut out,
        &mut step,
        "Finish by running `agent-guard check` once (do not run `count` after every edit); \
         `--all` scans the full repository.",
    );
    out.push_str(
        "\n## AI Routing Table\n\n\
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
         ```\n",
    );
    push_working_rules(&mut out);
    out
}

fn push_step(out: &mut String, step: &mut usize, text: &str) {
    let _ = writeln!(out, "{}. {text}", *step);
    *step += 1;
}

fn push_working_rules(out: &mut String) {
    out.push_str(
        "\n## Forbidden Dependencies\n\n\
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

fn push_repository_map(out: &mut String, apps: &[AppConfig], handoff_enabled: bool) {
    out.push_str(
        "\n## Repository Map\n\n\
         | Path | Responsibility |\n\
         | :--- | :--- |\n\
         | `<app>/src/` | Primary application source code (1:1 mirrored in `<app>/spec/`) |\n\
         | `.agents/rules.md` | Universal engineering, size-ratchet, and workflow rules |\n",
    );
    if handoff_enabled {
        out.push_str(
            "| `.agents/handoff.md` | Dual-track architectural decisions and rolling session handoff log |\n",
        );
    }
    out.push_str(
        "| `.agents/skills/` | Reusable AI workflows, including the `agent-guard` skill |\n\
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
        with:
          fetch-depth: 0

      - name: Install agent-guard v{version}
        run: |
          curl -fsSL -o agent-guard \
            {url}
          chmod +x agent-guard
          sudo mv agent-guard /usr/local/bin/agent-guard

      - name: Run agent-guard on pull request
        if: github.event_name == 'pull_request'
        run: agent-guard check --all --base origin/${{{{ github.base_ref }}}}

      - name: Run agent-guard on push
        if: github.event_name == 'push'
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
