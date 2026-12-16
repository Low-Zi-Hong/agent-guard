<!-- agent-guard-preset: rules.md@0.1.1 -->

# Universal Engineering & Documentation Rules

All AI agents and contributors MUST follow these structural rules across the repository. Subjective interpretation is prohibited.

## 1. AI Configuration & Session Loop (Single Source of Truth)
- **No Tool-Specific Clutter**: Do NOT create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files.
- **Unified Location**: All governance files and reusable workflows live exclusively in `.agents/` (e.g., `.agents/rules.md`, `.agents/handoff.md`, `.agents/skills/<skill-name>/SKILL.md`).
- **Single Entry**: Root `AGENTS.md` is the sole project entry point; `CLAUDE.md` must remain a 1-line pointer to `AGENTS.md`.
- **Sub-App Independence**: Every sub-application (`<app>/`) MUST maintain its own human-facing `<app>/README.md` (setup/run commands only) and AI-facing `<app>/spec/` directory. Source folders (`app/`, `src/`, etc.) must contain zero stray `.md` files.
- **Mandatory Session Loop**:
  1. **Start (Targeted Lookup)**: Read root `AGENTS.md`, search `.agents/handoff.md` ONLY for `[ACTIVE]` decisions matching your target folder/file path (skip unrelated history), and load ONLY the target module's `<app>/README.md` and mirrored `<app>/spec/` contract.
  2. **Execute**: Place files strictly according to the directory map in `AGENTS.md`. Do NOT invent new folders or layers.
  3. **Finish**: Update `.agents/handoff.md` **ONLY if** you made/superseded an architectural decision (or resolved a subtle guard/CI trap), then pass `agent-guard`.

## 2. Code Size Limits (Ratchet Enforced)
- **Max File Length**: Any single source file MUST NOT exceed **600 lines** (Controllers / route entries <= **300 lines**).
- **Max Function Length**: Any single function or method MUST NOT exceed **80 lines** (Controller methods <= **40 lines**).
- **Legacy Caps**: Existing oversized files tracked in `.file-sizes.json` are ratchet-only (line count may shrink, never grow).

## 3. Mirrored Documentation (`<app>/spec/`)
- **Just-In-Time Loading (Save Tokens)**: Never scan or bulk-read the entire `<app>/spec/` directory upfront. Load mirrored `.md` specs strictly on demand via 1-to-1 path mapping (`<app>/src/<path>.<ext>` -> `<app>/spec/<path>.md`). When calling or importing another module, read ONLY its mirrored `<app>/spec/` contract—do NOT read raw source files of dependencies unless the spec is missing.
- **Max Doc Length**: Every `.md` file in the repository (`README.md`, `AGENTS.md`, `.agents/*.md`, `<app>/spec/**/*.md`) MUST NOT exceed **250 lines**.
- **1-to-1 Mirrored Path**: Every primary source file must have a mirrored `.md` spec under `<app>/spec/<relative-path>.md` (e.g., `<app>/src/services/AuthService.ts` -> `<app>/spec/src/services/AuthService.md`), **excluding** test files and standalone helper/utility files.
- **Public Contract Focus**: Write detailed sections ONLY for **public functions/endpoints**. Summarize data structures, constants, and internal private helpers as single-line bullets at the top of the file.
- **Sync on Edit**: Whenever a public function's behavior or signature changes, update its mirrored `.md` file in the same task, then run `agent-guard` (or the line-count tool) to verify exact line counts—never guess line counts via repeated partial reads.

## 4. Function Spec Format (Inside Each Mirrored `.md`)
Every **public** function in the source file must have a compact section in its mirrored `.md`:
- **In**: Parameters, expected types/shapes, and constraints.
- **Out**: Return shape, state mutations, or error responses.
- **Flow**: 1–3 concise steps plus invoked helper names (e.g., `Validate path -> fetch remote -> write file (helpers: validate_relative, fetch_remote)`).

## 5. Circuit Breakers & Execution Discipline
- **Lookup First, Tag Fallbacks (Anti-Guessing)**: Always inspect existing code, `<app>/spec/`, and `.agents/handoff.md` before assuming behavior. Whenever requirements, field meanings, or edge cases remain ambiguous, **STOP and ask the user** concise clarifying questions before editing any file. If minor fallback inference is unavoidable, explicitly tag every assumption with `[ASSUMPTION]` in your response for human review.
- **Scoped Sub-Agent Dispatch**: Do NOT load `.md` files from unrelated sub-applications. For cross-app tasks, follow `.agents/skills/task-dispatch/SKILL.md` to spawn isolated sub-agents with domain-only context.
- **Spec-First & Dependency Lock**: Never invent/rename public API routes or JSON fields unless defined in `<app>/spec/`. Adding, upgrading, or removing packages requires explicit human approval.
- **Stop & Escalate Immediately** if a task requires: (a) modifying > 3 feature directories at once, (b) altering public API contracts or DB schemas, or (c) resolving undocumented legacy coupling that breaks existing tests.
- **Plan Before Destructive Actions**: List exact file paths and wait for explicit approval before deleting files or altering schemas.
- **Deprecate Before Deleting Legacy Code**: Do NOT immediately delete unused legacy files/functions unless approved. Mark them with a standardized `@deprecated` comment (stating why it is obsolete and what replaced it), and omit them from `<app>/spec/` until purged.
- **Verify & Log Guard Traps Before Done**: Run `agent-guard` along with relevant test, build, and lint checks before concluding any task (never bypass hooks with `--no-verify`). If `agent-guard` or CI blocks a change due to a subtle repo trap, record a concise `[ACTIVE]` constraint for that path in `.agents/handoff.md` so future agents don't repeat it.
- **Immutable Governance Files (Strictly Forbidden)**: AI agents MUST NEVER modify, delete, rename, or bypass `.agents/rules.md`, `init.md`, `agent-guard.toml`, or `.githooks/*`. Any change to governance rules or guard thresholds requires direct manual execution by the human owner.

## 6. Architectural Decision Log Format (`.agents/handoff.md`)
- **Decisions Only (No Session Fluff)**: Do NOT log routine file changes or session summaries (use `git log` for file history). Update `.agents/handoff.md` ONLY when making or superseding an architectural choice, or recording a subtle guard/CI constraint.
- **Entry Format**: Prepend new entries at the top of `.agents/handoff.md` (max 2 lines per entry) using exact bracketed tags:
  - `- [YYYY-MM-DD] [relative/folder/path] [ACTIVE] — Choice & rejected alternative. Core reason.`
- **Superseding Decisions**: Never delete old decisions; change their status tag to `[SUPERSEDED by YYYY-MM-DD]` when replaced by a newer choice.