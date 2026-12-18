<!-- agent-guard-preset: rules.md@0.1.3 -->

# Universal Engineering & Agent Rules

All AI agents and contributors MUST follow these rules. Subjective interpretation is prohibited.

## 1. Layout & Session Loop (Single Source of Truth)
- **No Tool-Specific Clutter**: Do NOT create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files.
- **Unified Location**: Governance files and reusable workflows live exclusively in `.agents/` (e.g., `.agents/rules.md`, `.agents/skills/<name>/SKILL.md`).
- **Single Entry**: Root `AGENTS.md` is the sole entry point; `CLAUDE.md` must remain a 1-line pointer to `AGENTS.md`.
- **Clean Source Folders**: Source directories (`src/`, `app/`, etc.) must contain zero stray `.md` files.
- **Session Loop (Minimal Turns)**:
  1. **Start**: Read root `AGENTS.md` and only the target files. If `.agents/handoff.md` is enabled, grep only `[ACTIVE]` entries matching the target folder path.
  2. **Execute**: Follow the directory map in `AGENTS.md`; do NOT invent new folders or layers.
  3. **Finish**: Run `agent-guard check` **once** before finishing (do NOT run line-count checks after every file edit). If terminal access is disabled, explicitly report that automated checks were not run—never claim they passed.

## 2. Code Size Limits (Ratchet Enforced)
- **Limits**: Max **600 lines/file** (controllers/route entries <= **300**); max **80 lines/function** (controller methods <= **40**).
- **Scope & No Minifying**: Line limits apply to logic/code files only (**excluding CSS, HTML, and static assets**). NEVER collapse multi-line code or styles onto single lines to pass a limit—split into focused modules instead.
- **Legacy Caps**: Oversized files in `.file-sizes.json` are shrink-only ratchets (never grow). If `.file-sizes.json` is missing, treat caps as empty and run remaining checks normally.

## 3. Circuit Breakers & Execution Discipline
- **Lookup First, Tag Fallbacks (Anti-Guessing)**: Inspect existing code (and enabled specs/decisions) before assuming behavior. If requirements or edge cases are ambiguous, **STOP and ask** concise clarifying questions before editing. If minor fallback inference is unavoidable, tag it with `[ASSUMPTION]`.
- **Dependency Lock**: Adding, upgrading, or removing packages requires explicit human approval.
- **Stop & Escalate Immediately** if a task requires: (a) modifying **> 3 feature directories** at once, (b) altering public API contracts or DB schemas, or (c) fixing undocumented legacy coupling that breaks existing tests.
- **Safe Legacy Changes**: List exact paths and get approval before deleting files or altering schemas. Prefer marking unused legacy code with `@deprecated` (stating why and what replaced it) rather than deleting immediately.
- **No Bypass & Honest Verification**: Never bypass hooks with `--no-verify`. Run relevant build/test/lint checks alongside `agent-guard check` when terminal access is available.
- **Immutable Governance Files**: AI agents MUST NEVER modify, delete, rename, or bypass `.agents/rules.md`, `init.md`, `agent-guard.toml`, or `.githooks/*`.

## 4. Optional Modules (OFF by Default)
Enable these only when explicitly turned on in `agent-guard.toml` or `AGENTS.md`:
- **Mirrored Specs (`<app>/spec/`)**: When enabled, never bulk-read `spec/` upfront—load on demand via 1-to-1 path mapping (`<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md`). Max **250 lines/doc**; exclude tests and standalone helpers; no one-line stubs. Document public functions/contracts with **In / Out / Flow** (1–3 steps + helpers).
- **Architectural Decisions (`.agents/handoff.md`)**: When enabled, log **decisions only** (no routine session summaries; use `git log` for file history). Prepend max 2-line entries:
  - `- [YYYY-MM-DD] [relative/folder/path] [ACTIVE] — Choice & rejected alternative. Core reason.`
  - When replaced, change status to `[SUPERSEDED by YYYY-MM-DD]` instead of deleting.
