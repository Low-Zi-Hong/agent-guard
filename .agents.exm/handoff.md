# Architectural Decisions Log

> **Rule**: Do NOT log routine task summaries (use `git log` for file history). Record ONLY durable architectural choices ("we picked X over Y because Z"). Entries never expire by count—only when explicitly superseded.

## Active & Historical Decisions
<!-- Format: - [YYYY-MM-DD] [relative/folder/path] [ACTIVE | SUPERSEDED by YYYY-MM-DD] — Choice & rejected option. Core reason (max 2 lines). -->

- [2026-12-16] [src/ratchet.rs] [ACTIVE] — Store legacy line caps in `.file-sizes.json` instead of inline file headers. Keeps source files clean and lets `agent-guard` enforce shrink-only ratchets across any language.
