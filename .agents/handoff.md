# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

## [2026-12-16 12:30] Version bump to 0.1.1 - Verified

**Changed Files**:
- `Cargo.toml`, `Cargo.lock`: bumped the crate version from `0.0.1` to `0.1.1`.
- `.agents/rules.md`, `.agents.exm/rules.md`, `.agents.exm/init.md`: bumped preset headers from `0.1.0` to `0.1.1`.

**Decisions**:
- Historical handoff entries keep their original version text; only live version declarations were bumped.
- `0.0.10` / `0.0.9` ordering fixtures in `src/presets.rs` and `spec/presets.md` were left unchanged.

**Guard Status**:
- `cargo test`: 12 unit + 25 CLI + 1 self-check tests passed.
- `cargo run -- check`: pass with zero warnings.

**Next Step / Traps**:
- `agent-guard update` now treats the local preset headers as version `0.1.1`.
- Remind the user to commit; this repository does not commit automatically.

## [2026-12-16 12:00] JIT spec loading and repository map - Verified

**Changed Files**:
- `src/templates.rs`: added JIT spec-loading guidance, a Repository Map, and helper builders for generated `AGENTS.md`.
- `AGENTS.md`: added the JIT section and replaced the layout table with a module-level Repository Map.
- `spec/templates.md`: documented the new `agents_template` flow and helpers.
- `tests/cli.rs`: verified generated JIT and Repository Map sections for single- and multi-app init.

**Decisions**:
- Generated repositories must load mirrored specs on demand instead of bulk-reading `spec/`.
- The Repository Map remains the single routing table; per-app rows are generated from `AppConfig`.
- Root `AGENTS.md` routes each source module to its `spec/<module>.md` mirror.

**Guard Status**:
- `cargo test`: 12 unit + 25 CLI + 1 self-check tests passed.
- `cargo run -- check`: pass with zero warnings.

**Next Step / Traps**:
- Keep generated `AGENTS.md` under 100 lines when adding new sections.
- Do not bulk-read `spec/`; load only the mirrored spec for the target module.

## [2026-12-15 18:30] Public installers and release matrix - Verified

**Changed Files**:
- `.github/workflows/release.yml`: added macOS arm64/Intel targets, pinned `--locked`, and scoped release write permission to publishing.
- `install.sh`: added the Linux/macOS installer with OS/arch detection, curl/wget fallback, PATH guidance, and executable install.
- `install.ps1`: added the Windows installer with user PATH persistence and current-session PATH update.
- `README.md`: rewrote for public users with install commands, a three-line AI prompt, CLI reference, and configuration.
- `.agents.exm/rules.md`, `.agents.exm/init.md`: bumped preset headers from `0.0.1` to `0.1.0`.
- `.gitignore`: ignored root-level `session-*.md` transcripts.
- `session-ce8f82cd-88ec-4fb4-aa89-ed82e1b91a3c.md`: removed the tracked 11,317-line transcript (approved).
- `.file-sizes.json`: restored to empty caps after the self-check baseline run.

**Decisions**:
- Releases publish exactly four assets: Windows x86_64, Linux musl x86_64, macOS arm64, and macOS x86_64.
- Installers download the tagged `latest` asset; Linux arm64 fails with a build-from-source hint.
- The README AI prompt is exactly three lines and tells agents not to weaken limits.

**Guard Status**:
- `cargo test`: 12 unit + 24 CLI + 1 self-check tests passed.
- `cargo run -- check`: blocked by the session shell policy; `tests/self_check.rs` runs the same `baseline` + `check` flow and passed.
- `git diff --check`: pass; `README.md` is 205 lines.

**Next Step / Traps**:
- Run `cargo run -- check` in an unrestricted shell if the exact invocation is required.
- Do not commit local `session-*.md` transcripts; `.gitignore` now covers root-level files.
