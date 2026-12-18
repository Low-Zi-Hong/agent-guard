# AGENTS.md

Single entry point for AI agents working in `agent-guard`. All contributors must follow [.agents/rules.md](.agents/rules.md).

## Mandatory Rules (Summary)

1. **Single AI configuration source**: Do not create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files. Reusable workflows belong only in `.agents/skills/<skill-name>/SKILL.md`.
2. **Code size limits**: No source file above 600 lines. No function or method above 80 lines. No code line above 200 characters (configurable `max_line_length`). No Markdown file above 250 lines.
3. **Mirrored documentation**: Every primary source file must have `spec/<relative-path>.md` (source extension replaced by `.md`), excluding tests and standalone helpers.
4. **Spec format**: Each primary function section needs Input Format, Output Format, Brief Process (3-6 bullets), and Helper Functions.
5. **Pure source directories**: Never place Markdown files inside `src/`.
6. **Execution discipline**: Get approval before deleting files or altering schemas. Verify with build, test, and check.
7. **Handoff log**: Prepend one entry to `.agents/handoff.md` per session and keep the latest three.

## Just-In-Time Spec Loading (Save Tokens — Do NOT Bulk-Read `spec/`)

Never scan or read the entire `spec/` directory upfront. Load mirrored specs strictly on demand using 1-to-1 path mapping (`<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md`):

1. **Before Modifying a File**: Read ONLY its mirrored `<app>/spec/<path>.md` first to check existing contracts, then open the source file.
2. **Before Calling/Importing Another Module**: Read ONLY that module's `<app>/spec/<path>.md` (`In / Out / Flow`). Do **NOT** read the raw source file of a dependency unless its spec is missing or broken.
3. **Directory Map Routing**: Use the Repository Map below to locate the right module first—never grep or read unrelated directories.

## Repository Map

| Path | Responsibility |
| :--- | :--- |
| `src/main.rs` | CLI entrypoint, subcommand dispatch, and check orchestration (`spec/main.md`) |
| `src/models.rs` | JSON/TOML configuration, limits, findings, and app routing (`spec/models.md`) |
| `src/init.rs` | Governance scaffolding, Git hooks, skill, and baseline setup (`spec/init.md`) |
| `src/templates.rs` | English starter templates and template builders (`spec/templates.md`) |
| `src/presets.rs` | Managed preset version comparison and GitHub synchronization (`spec/presets.md`) |
| `src/agent_exm.rs` | `agents-exm.zip` release cache, safe unpack, prompt, and local agent launch (`spec/agent_exm.md`) |
| `src/count.rs` | File, function, and Markdown budget counter (`spec/count.md`) |
| `src/cleaner.rs` | Syntax-aware comment, quote, regex, and Python triple-quote line cleaner (`spec/cleaner.md`) |
| `src/scanner.rs` | Ignore-aware workspace walker, line/function counters, and unsupported-language tracking (`spec/scanner.md`) |
| `src/line_length.rs` | Configurable `max_line_length` policy for supported source files (`spec/line_length.md`) |
| `src/checks.rs` | Pointer-file, pure-source, spec-mirror/cleanliness, handoff, and forbidden-path policy checks (`spec/checks.md`) |
| `src/forbidden.rs` | Git-tracked forbidden tool paths and `.gitignore` appending (`spec/forbidden.md`) |
| `src/ratchet.rs` | Baseline construction and shrink-only violation evaluation (`spec/ratchet.md`) |
| `src/tamper.rs` | `HEAD` cap/`max_*` tamper protection and baseline guards (`spec/tamper.md`) |
| `src/diagnostics.rs` | Terse diagnostic formatting, text report printer, and `[ASSUMPTION]` counter (`spec/diagnostics.md`) |
| `spec/` | 1:1 mirrored specs for `src/`; load on demand only |
| `tests/` | End-to-end CLI tests (excluded from spec mirrors) |
| `agent-guard.toml` | Thresholds, policy flags, presets, and app routing |
| `.file-sizes.json` | Shrink-only ratchet caps |
| `.agents/rules.md` | Universal engineering, size-ratchet, and workflow rules |
| `.agents/handoff.md` | Dual-track architectural decisions and rolling session handoff log |
| `.github/workflows/ci.yml` | CI tests and `agent-guard check --all` |
| `.github/workflows/release.yml` | Tag-driven release builds |

## AI Routing Table

| App | Root | Source | Spec | README |
| --- | --- | --- | --- | --- |
| `agent-guard` | `.` | `src/` | `spec/` | `README.md` |

## Project Overview

`agent-guard` is a Rust CLI that scaffolds and enforces the standardized repository architecture. `init` writes governance files, app directories, hooks, a skill, a pinned CI workflow, `.gitignore` forbidden entries, and a baseline. `count` measures file and function budgets with text or JSON output. `check` runs the size ratchet, configurable `max_line_length` policy on supported source files, `HEAD` cap/`max_*` tamper protection, and the pointer-file, pure-source, forbidden-path, and opt-in spec-mirror/cleanliness/handoff checks, measuring non-excluded text files and summarizing unsupported code languages with `INFO skipped`; it scans changed/untracked files by default, prints strictly `OK` on stdout with optional INFO lines on stderr (`0 files checked`, `skipped`, `assumptions`), emits `<LEVEL> <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>` findings to stderr, and supports `--all` and `--json`. `update` pulls newer managed preset Markdown files from GitHub.

## Commands

```sh
cargo build --release        # Build the release binary
cargo run -- init            # Scaffold a single-app repository
cargo run -- init --apps backend,web,admin
cargo run -- init --force    # Overwrite existing scaffold files
cargo run -- init --run      # Scaffold, unpack cached templates, and run a detected agent CLI
cargo run -- count src --json
cargo run -- check           # Run incremental ratchet and policy checks
cargo run -- check --all     # Scan the entire repository
cargo run -- check --json    # Emit machine-readable check findings
cargo run -- check --sync    # Pull newer presets, then run checks
cargo run -- update --dry-run
cargo run -- baseline        # Refresh shrink-only caps
```

`agent-guard check` is the default when no subcommand is given. Do not run benchmarks unless explicitly requested.

## Working Guidelines

- Preserve existing production behavior unless the task explicitly changes it.
- Keep new guards modular; keep files and functions below their limits.
- Update the matching `spec/` mirror when a function's behavior changes.
- Use English for code, comments, docs, CLI messages, and generated templates.
- Never minify or collapse lines (including CSS/HTML) to satisfy limits, and keep code lines within `max_line_length` (default 200); CSS/HTML/static assets are excluded from line caps.
- Run `agent-guard check` once before finishing; if terminal execution is disabled, report that checks were not run.
- Stage explicit file paths only; never use `git add .`.
- Do not commit unless asked, use the repository's commit convention, and never bypass hooks.

## Forbidden Dependencies

- No new crate, framework, database, or service without explicit human approval.
- Do not add alternative configuration formats; `agent-guard.toml` and `.file-sizes.json` are canonical.
- Do not raise a ratchet cap or add a cap for new code.
- Do not create tool-specific AI configuration directories or duplicate rulebooks.
