# AGENTS.md

Single entry point for AI agents working in this repository. All contributors must follow [.agents/RULE.md](.agents/RULE.md).

## Mandatory Rules (Summary)

1. **Single AI configuration source**: Do not create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files. Reusable workflows belong only in `.agents/skills/<skill-name>/SKILL.md`. `CLAUDE.md` must remain a one-line pointer to this file.
2. **Code size limits**: No source file may exceed 600 lines. No function or method may exceed 80 lines.
3. **Mirrored documentation**: Every primary source file must have a matching spec under `docs/specs/<relative-path>.md` (with the source extension replaced by `.md`), excluding tests and standalone helper/utility files. Every markdown file must stay at or below 150 lines.
4. **Spec format**: Each primary function section in a mirrored spec must include Input Format, Output Format, Brief Process (3–6 bullets), and Helper Functions.
5. **Execution discipline**: Get approval before deleting files or altering schemas. Verify with build, test, and lint checks. Mark obsolete code with `@deprecated` before deleting it, and omit deprecated code from specs until removed.

## Project Overview

`agent-guard` is a Rust CLI that enforces repository quality budgets as ratchets. The first implemented guard checks file length, function length, and markdown length against a committed `.file-sizes.json` baseline.

## Layout

| Path | Purpose |
| --- | --- |
| `src/main.rs` | CLI entrypoint, `init`/`check`/`baseline` orchestration |
| `src/models.rs` | Serde configuration, limits, caps, and violation models |
| `src/scanner.rs` | Ignore-aware walker and line/function counters |
| `src/ratchet.rs` | Baseline construction and violation evaluation |
| `src/templates.rs` | Pre-commit hook and starter rules templates |
| `docs/specs/src/*.md` | Mirrored specs for every source file |
| `.agents/RULE.md` | Canonical repository rules |
| `.agents/skills/` | Allowed location for reusable workflows |
| `README.md` | Human-facing overview and usage |
| `CLAUDE.md` | One-line pointer to this file |
| `.file-sizes.json` | Generated baseline caps (do not hand-edit unnecessarily) |
| `.github/workflows/release.yml` | Tag-driven release builds |

## Commands

```sh
cargo check             # Type-check the crate
cargo test              # Run tests
cargo run -- init       # Install hooks, rules, and initial baseline
cargo run -- baseline   # Generate/refresh .file-sizes.json
cargo run -- check      # Run the ratchet check (default)
```

Do not run benchmarks unless explicitly requested.

## Working Guidelines

- Preserve existing production behavior unless the task explicitly changes it.
- Add new guards as modular functions or modules; keep files and functions below their limits.
- When adding or changing a source file, create or update its mirrored spec under `docs/specs/`.
- Keep every markdown file under 150 lines.
- Prefer focused changes and leave unrelated code untouched.
- Do not stage or commit unless asked; when committing, use the repository's commit naming convention and do not bypass git hooks.
- Stage only explicit file paths, never `git add .`.

## Agent Skills

Reusable workflows must live in `.agents/skills/<skill-name>/SKILL.md`. No skills are defined yet; add one when a multi-step workflow becomes reusable.
