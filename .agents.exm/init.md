<!-- agent-guard-preset: init.md@0.1.5 -->

# Project Initialization Blueprint

Initialize this repository with standardized `agent-guard` guardrails. Execute steps in order without unnecessary questions. Do not modify existing business logic or legacy code.

## Step 1: Inspect the Repository
Scan the repo root and manifest files (`package.json`, `Cargo.toml`, `pyproject.toml`, etc.) to identify:
- Where source code actually lives (`src/`, `app/`, `routes/`, `<app>/src/`, or the repo root) and whether the layout is single-app or multi-app.
- Existing build, test, and lint commands.
- Existing runtime dependencies (do NOT add, remove, or upgrade dependencies).

## Step 2: Scaffold
1. If `agent-guard.toml` is missing, run `agent-guard init` (multi-app: `agent-guard init --apps a,b`). It creates the governance files, `.githooks/pre-commit`, and a baseline `.file-sizes.json` that grandfathers every existing oversized file and function. Existing files are skipped; pass `--force` only when overwriting is explicitly requested.
2. If `agent-guard` is unavailable or terminal access is disabled, create the files in Step 3 manually and report that the baseline was not generated.
3. Fix the layout to match Step 1:
   - Set each `[[apps]]` block's `src_dir` and `spec_dir` to the real source and spec directories. Do not leave the default `src_dir = "src"` if the project does not use it.
   - Delete empty directories (e.g. `src/`, `spec/`) that scaffolding created but the project does not use. Never delete a non-empty directory.

## Step 3: Core Governance Files
Create only missing files; never overwrite existing ones:
1. `.agents/rules.md`: Copy the canonical rulebook (keep the lowercase filename).
2. `AGENTS.md` (<= 250 lines): Directory map, key commands, boundaries, and entry routing based on Step 1. If `init` generated it, edit it to match the real project and remove any section about a module that is OFF (spec loading, handoff).
3. `CLAUDE.md` (exactly 1 line): `Read AGENTS.md and .agents/rules.md before taking any action.`
4. `README.md` (<= 250 lines): Project overview, setup, and check commands (create only if missing).
5. `agent-guard.toml`: Default configuration:

```toml
max_file_lines = 600
max_function_lines = 80
max_markdown_lines = 250
max_line_length = 200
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

# One [[apps]] block per source root found in Step 1. Example:
# [[apps]]
# name = "api"
# root = "."
# src_dir = "routes"
# spec_dir = "spec"
```

Layout rules:
- Do NOT create `.claude/`, `.cursor/`, `.junie/`, or duplicate `AGENT.md` files.
- Reusable workflows live only in `.agents/skills/<skill-name>/SKILL.md`.
- Keep source directories free of stray `.md` files.

## Step 4: Optional Modules (OFF by Default)
Execute these only if explicitly enabled in `agent-guard.toml`:
- Mirrored specs (`spec_mirror_mode = "warn"` or `"error"`): Map `<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md` (exclude tests and standalone helpers). Max 250 lines/doc; document public contracts as In / Out / Flow.
- Decision log (`enforce_handoff = true`): Create `.agents/handoff.md`. Log decisions only, max 2 lines each: `- [YYYY-MM-DD] [folder] [ACTIVE] — Choice & rejected alternative. Reason.` Mark replaced entries `[SUPERSEDED by YYYY-MM-DD]` instead of deleting.

## Step 5: Verify
1. Confirm `git config --get core.hooksPath` prints `.githooks`; if it is empty and `.git` exists, run `git config core.hooksPath .githooks`. Ensure `.githooks/pre-commit` is executable on Unix.
2. Confirm `.file-sizes.json` exists. If missing, run `agent-guard baseline` once. Violations that already exist are grandfathered by this baseline; do NOT refactor them during initialization.
3. Run `agent-guard check --all` once before finishing:
   - Fix a `FAIL` only if it is in a file you created or changed during initialization (max 2 retries).
   - If a legacy file fails, report it in the checklist instead of refactoring it.
   - Never minify or collapse lines (or delete/skip tests) to pass checks.
   - CSS, HTML, and static assets are excluded from line caps.
4. If terminal execution is disabled, state `"checks not run"`. Never claim they passed.
5. Output a concise checklist of created/skipped files, the `[[apps]]` layout you chose, and any missing project details that need human confirmation.