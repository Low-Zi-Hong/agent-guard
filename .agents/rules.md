<!-- agent-guard-preset: rules.md@0.1.1 -->

# Repository Rules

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
- Existing caps in `.file-sizes.json` are shrink-only; never raise them.

## 3. Mirrored Specs

- Every primary source file needs a mirror: `<src_dir>/<path>.<ext>` -> `<spec_dir>/<path>.md`.
- Each spec section must include Input Format, Output Format, Brief Process, and Helper Functions.
- Update the mirror in the same task as the code change.

## 4. Pure Source Directories

- Do not place Markdown files inside source directories.
- Keep documentation in `README.md`, `AGENTS.md`, `.agents/`, or `spec/`.

## 5. Execution Discipline

- Run `agent-guard check` before finishing any task.
- Do not delete or rewrite legacy code without explicit approval.
- Mark obsolete code with `@deprecated` before removal.
- Stage explicit paths only; never use `git add .`.
- Commit only when asked and never bypass hooks.

## 6. Handoff Log

- Prepend a new entry to `.agents/handoff.md` and keep the latest three entries.

## 7. commit

- For only this repository do not do any commit to git or github. Just remind user to commit instead commit it.