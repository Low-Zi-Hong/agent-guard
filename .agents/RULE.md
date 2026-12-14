# Universal Engineering & Documentation Rules

All AI agents and contributors MUST follow these structural rules across the repository.

## 1. AI Configuration Standard (Single Source of Truth)
- **No Tool-Specific Clutter**: Do NOT create `.claude/`, `.junie/`, `.cursor/`, or duplicate `AGENT.md` files.
- **Unified Location**: All reusable workflows live exclusively in `.agents/skills/<skill-name>/SKILL.md`.
- **Single Entry**: Root `AGENTS.md` is the sole project entry point; `CLAUDE.md` must remain a 1-line pointer to `AGENTS.md`.

## 2. Code Size Limits (Modularity)
- **Max File Length**: Any single source file MUST NOT exceed **600 lines**. Split oversized files into cohesive modules.
- **Max Function Length**: Any single function or method MUST NOT exceed **80 lines**. Extract complex sub-steps into focused helper functions.

## 3. Mirrored Documentation (`docs/specs/`)
- **Max Doc Length**: Every `.md` file in the repository MUST NOT exceed **150 lines**.
- **1-to-1 Mirrored Path**: Every primary source file must have a mirrored `.md` spec under `docs/specs/<relative-path>.md` (e.g., `laravel/app/Services/AuthService.php` -> `docs/specs/laravel/app/Services/AuthService.md`), **excluding** test files and standalone helper/utility files.
- **Sync on Edit**: Whenever a function's behavior, signature, or flow changes, update its mirrored `.md` file in the same task.

## 4. Function Spec Format (Inside Each Mirrored `.md`)
Every primary function in the source file must have a dedicated section in its mirrored `.md` containing:
- **Input Format**: Parameters, expected types/shapes, and constraints.
- **Output Format**: Return shape, state mutations, or error responses.
- **Brief Process**: Concise step-by-step logic summary (3–6 bullet points max).
- **Helper Functions**: Standalone helper functions do NOT get separate `.md` files; document them briefly inside the calling function's section where they are invoked.

## 5. Execution & Verification Discipline
- **Plan Before Destructive Actions**: Always list exact file paths and wait for explicit approval before deleting files or altering schemas.
- **Verify Before Done**: Run the relevant test, build, and lint checks before concluding any task.
- **Deprecate Before Deleting Legacy Code**: Do NOT immediately delete unused functions or files left over from prior iterations unless explicitly approved. Mark them at the top of the file or right above the function with a standardized `@deprecated` comment (stating why it is obsolete and what replaced it), and omit them from `<app>/spec/` docs until purged.