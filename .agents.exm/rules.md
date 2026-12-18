<!-- agent-guard-preset: rules.md@0.1.3 -->

# Agent Rules

## 1. Session Loop
1. **Start**: Read root `AGENTS.md` and only the files you will touch. Follow its directory map; do not invent new folders.
2. **Work**: Read existing code before assuming behavior. If a requirement is ambiguous AND affects a public API or DB schema, ask before editing. Otherwise proceed and tag the guess `[ASSUMPTION]`.
3. **Finish**: Run `agent-guard check` once. If it fails, fix every reported item and re-run (max 2 retries). If you cannot run it, say "checks not run" — never claim they passed.

## 2. Code Limits
- Max **600 lines/file**, **80 lines/function** (controllers/route entries: 300 / 40). Applies to code only; CSS, HTML and static assets are excluded.
- Meet limits by splitting into focused modules. NEVER minify, collapse lines, or delete/skip tests to pass a check.
- Files in `.file-sizes.json` may only shrink. If the file is missing, treat caps as empty and run the other checks.
- No duplicate function definitions. Edit in place; never append a second copy of a function.

## 3. Boundaries
- Get human approval before: adding/upgrading/removing dependencies; changing public API contracts or DB schemas; deleting files; touching more than 3 feature directories.
- Prefer `@deprecated` (state why and the replacement) over deleting legacy code.
- Never use `--no-verify`. Run the project's build/test/lint when available.
- Never modify `.agents/rules.md`, `init.md`, `agent-guard.toml`, or `.githooks/*`.

## 4. Layout
- Governance and workflows live in `.agents/`. Root `AGENTS.md` is the only entry; `CLAUDE.md` is a 1-line pointer to it.
- No `.claude/`, `.cursor/`, `.junie/` folders or extra `AGENT.md` files.
- No `.md` files inside source directories.

## 5. Optional Modules (OFF unless enabled in `agent-guard.toml`)
- **Mirrored specs** (`<app>/spec/`): load on demand via 1-to-1 path mapping; max 250 lines/doc; document public contracts as In / Out / Flow; no stub files.
- **Decision log** (`.agents/handoff.md`): decisions only, max 2 lines each:
  `- [YYYY-MM-DD] [folder] [ACTIVE] — Choice & rejected alternative. Reason.`
  Mark replaced entries `[SUPERSEDED by YYYY-MM-DD]`, don't delete.