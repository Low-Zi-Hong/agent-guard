# AGENTS.md

Single entry point for AI agents working in `agent-guard`. All contributors must follow [.agents/rules.md](.agents/rules.md).

## Mandatory Rules (Summary)

1. **Single AI configuration source**: Do not create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files. Reusable workflows belong only in `.agents/skills/<skill-name>/SKILL.md`.
2. **Code size limits**: No source file above 600 lines. No function or method above 80 lines. No Markdown file above 250 lines.
3. **Mirrored documentation**: Every primary source file must have `spec/<relative-path>.md` (source extension replaced by `.md`), excluding tests and standalone helpers.
4. **Spec format**: Each primary function section needs Input Format, Output Format, Brief Process (3-6 bullets), and Helper Functions.
5. **Pure source directories**: Never place Markdown files inside `src/`.
6. **Execution discipline**: Get approval before deleting files or altering schemas. Verify with build, test, and check.
7. **Handoff log**: Prepend one entry to `.agents/handoff.md` per session and keep the latest three.

## AI Routing Table

| App | Root | Source | Spec | README |
| --- | --- | --- | --- | --- |
| `agent-guard` | `.` | `src/` | `spec/` | `README.md` |

## Project Overview

`agent-guard` is a Rust CLI that scaffolds and enforces the standardized repository architecture. `init` writes governance files, app directories, hooks, a skill, and a baseline. `count` measures file and function budgets with text or JSON output. `check` runs the size ratchet plus the `CLAUDE.md` pointer, pure-source, and spec-mirror checks, with optional JSON output. `update` pulls newer managed preset Markdown files from GitHub.

## Layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | CLI entrypoint and subcommand dispatch |
| `src/init.rs` | Scaffolding, hooks, skill, and baseline setup |
| `src/count.rs` | File, function, and Markdown budget counter |
| `src/checks.rs` | Pointer, pure-source, and spec-mirror policy checks |
| `src/models.rs` | JSON and TOML configuration models |
| `src/presets.rs` | Preset Markdown version comparison and GitHub pulling |
| `src/scanner.rs` | Ignore-aware walker and line/function counters |
| `src/ratchet.rs` | Baseline construction and violation evaluation |
| `src/templates.rs` | English starter templates |
| `tests/` | End-to-end CLI tests (excluded from spec mirrors) |
| `agent-guard.toml` | Thresholds, policy flags, presets, and app routing |
| `.file-sizes.json` | Shrink-only ratchet caps |
| `spec/` | 1:1 mirrored specs for `src/` |
| `.agents/rules.md` | Canonical repository rules |
| `.agents/handoff.md` | Rolling session log |
| `.github/workflows/release.yml` | Tag-driven release builds |

## Commands

```sh
cargo build --release        # Build the release binary
cargo run -- init            # Scaffold a single-app repository
cargo run -- init --apps backend,web,admin
cargo run -- init --force    # Overwrite existing scaffold files
cargo run -- count src --json
cargo run -- check           # Run ratchet and architecture checks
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
- Stage explicit file paths only; never use `git add .`.
- Do not commit unless asked, use the repository's commit convention, and never bypass hooks.

## Forbidden Dependencies

- No new crate, framework, database, or service without explicit human approval.
- Do not add alternative configuration formats; `agent-guard.toml` and `.file-sizes.json` are canonical.
- Do not raise a ratchet cap or add a cap for new code.
- Do not create tool-specific AI configuration directories or duplicate rulebooks.
