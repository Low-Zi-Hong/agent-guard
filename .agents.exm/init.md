<!-- agent-guard-preset: init.md@0.1.3 -->

# Project Initialization Blueprint (agent-guard)

You are initializing a repository with standardized architecture guardrails. Execute every step in order without asking unnecessary questions. Do not modify existing business logic during initialization.

## Repository Map

`agent-guard` is a single Rust crate (edition 2024) that scaffolds and enforces repository architecture. It has no sub-applications.

| Path | Purpose |
| --- | --- |
| `src/main.rs` | CLI entrypoint and `init` / `check` / `baseline` / `update` dispatch |
| `src/init.rs` | Governance scaffolding, hooks, and baseline setup |
| `src/checks.rs` | Pointer, pure-source, and spec-mirror checks |
| `src/models.rs` | JSON and TOML configuration models |
| `src/presets.rs` | Preset Markdown version comparison and GitHub pulling |
| `src/agent_exm.rs` | Cached `agents-exm.zip` unpack, prompt, and agent launch |
| `src/scanner.rs` | Ignore-aware walker and line/function counters |
| `src/ratchet.rs` | Baseline construction and violation evaluation |
| `src/templates.rs` | English starter templates |
| `spec/` | 1:1 mirrored specs for `src/` |
| `agent-guard.toml` | Thresholds, policy flags, and app routing |
| `.file-sizes.json` | Shrink-only ratchet caps |
| `.agents/rules.md` | Canonical repository rules |
| `.agents/handoff.md` | Rolling three-entry session log |
| `.agents.exm/` | Example governance templates; not active rules |

Runtime dependencies: `clap`, `ignore`, `serde`, `serde_json`, `toml`, `ureq` (Rustls TLS). Adding, removing, or upgrading a dependency requires explicit human approval.

## Step 1: Create Core Governance Files

Create the following at the repository root if they do not exist:

1. `.agents/rules.md`: Copy the zero-nuance rulebook; keep the lowercase filename.
2. `AGENTS.md` (<= 250 lines): AI routing table, repository map, commands, forbidden dependencies, and working guidelines.
3. `CLAUDE.md` (exactly 1 line): `Read AGENTS.md and .agents/rules.md before taking any action.`
4. `README.md` (<= 250 lines): overview, scaffolded layout, configuration, checks, and development commands.
5. `agent-guard.toml`: default thresholds, presets, and app routing (see Step 3).
6. `.agents/handoff.md`: rolling three-entry template; prepend a real entry after each session.

Do not create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files. Reusable workflows belong only in `.agents/skills/<skill-name>/SKILL.md`.

## Step 2: Enforce Mirrored Specs

This repository has no sub-applications. Mirror the crate directly:

- Every primary `src/<module>.rs` must have `spec/<module>.md`.
- Required mirrors: `main`, `init`, `checks`, `models`, `presets`, `agent_exm`, `scanner`, `ratchet`, and `templates`.
- Exclude test files and standalone helper/utility files from the mirror set.
- Each primary function section must contain Input Format, Output Format, Brief Process (3-6 bullets), and Helper Functions.
- Update the matching spec in the same task whenever behavior changes.
- Keep `src/` free of stray Markdown. Never place docs in source directories.

For multi-app repositories, use `<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md`.

## Step 3: Scaffold with `agent-guard init`

1. Single-app mode (default): `agent-guard init` creates `src/` and `spec/` at the root.
2. Multi-app mode: `agent-guard init --apps backend,web,admin` creates each app root, source directory, spec directory, and per-app README.
3. Existing files are skipped and logged as `skipped (exists)`. Pass `--force` only when overwriting is intentional.
4. `init` writes `.githooks/pre-commit`, marks it executable on Unix, and runs `git config core.hooksPath .githooks` when `.git` exists.
5. `init` writes `.file-sizes.json` when missing. Use `agent-guard baseline` later to refresh shrink-only caps.
6. `agent-guard.toml` schema:

```toml
max_file_lines = 600
max_function_lines = 80
max_markdown_lines = 250
enforce_claude_pointer = true
forbid_md_in_src = true
spec_mirror_mode = "off"
enforce_handoff = false

[presets]
repo = "Low-Zi-Hong/agent-guard"
branch = "main"
auto_update_on_check = false

[[presets.files]]
local = ".agents/rules.md"
remote = ".agents.exm/rules.md"

[[apps]]
name = "root"
root = "."
src_dir = "src"
spec_dir = "spec"
```

- `spec_mirror_mode`: `"off"` (default), `"warn"`, or `"error"`.
- `enforce_handoff`: `false` by default; set `true` to require `.agents/handoff.md`.
- Managed presets start with `<!-- agent-guard-preset: <name>@<x.y.z> -->`.
- `agent-guard update [--dry-run]` pulls newer presets; `check --sync` pulls first.
- An empty `[[apps]]` list means a single app rooted at `.` with `src/` and `spec/`.
- TOML thresholds override the persisted `.file-sizes.json` limits.

## Step 4: Verification & Handoff

- Run `cargo build --release`, then `agent-guard init`, then `agent-guard check --all` once before finishing.
- Run `agent-guard update --dry-run` to confirm preset versions without writing.
- Confirm every `.md` is <= 250 lines, every source file <= 600 lines, and every function <= 80 lines. Never minify or collapse lines (including CSS/HTML) to satisfy limits; CSS, HTML, and static assets are excluded from line caps.
- If terminal execution is disabled, report that checks were not run; never claim they passed.
- Confirm `CLAUDE.md` trims to the exact pointer line.
- Confirm `src/` contains no `.md` files and every primary source file has a `spec/` mirror.
- Prepend a handoff entry: `## [YYYY-MM-DD HH:MM] <Scope> - <Status>` with Changed Files, Decisions, Guard Status, and Next Step / Traps.
- Output a concise checklist of created files and any missing project parameters requiring human confirmation.
