# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

## [2026-12-20 12:30] v0.1.5 Part F known limitations and version bump - Verified

**Changed Files**:
- `README.md`: added Known Limitations covering unmeasured anonymous/closure functions, hardcoded skipped directories, and JSON/text rule-name differences.
- `Cargo.toml`, `Cargo.lock`: bumped package version to `0.1.5`.
- `.agents.exm/rules.md`, `.agents.exm/init.md`, `.agents/rules.md`: updated preset headers to `0.1.5`.
- `src/agent_exm.rs`: updated embedded release-parse test fixture tag to `v0.1.5`.

**Decisions**:
- Preset headers and embedded template versions advance with the package version; historical `tests/v014.rs` remains labeled v0.1.4.
- Known Limitations documents current scanner and JSON behavior without changing production logic.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 139 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check, 22 v014, 10 v015_part_a, 7 v015_part_bc, 12 v015_part_de).
- `cargo run --quiet -- --version`: `agent-guard 0.1.5`.
- `cargo run --quiet -- check --all`: `OK`.

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths only when asked to commit.
- Keep README Known Limitations aligned if scanner skip rules or JSON rule naming change.

## [2026-12-20 12:00] v0.1.5 Parts D and E tamper hardening and embedded presets - Verified

**Changed Files**:
- `src/tamper.rs`: added config loosening checks, CI-aware allow-raise, `max_line_length`-to-zero detection, and baseline `HEAD` line-count refusal.
- `src/models.rs`: `ForbiddenPathsMode` now defaults to `Warn`.
- `src/templates.rs`: embedded canonical rules/init templates, conditional `AGENTS.md` sections and handoff creation, terse skill, and `fetch-depth: 0` workflow with event-specific check commands.
- `src/init.rs`: loads existing config before scaffolding to include optional spec/handoff content and writes handoff only when enabled.
- `src/agent_exm.rs`: falls back to embedded init template when cache/archive is unavailable.
- `src/presets.rs`, `src/main.rs`: built-in preset drift INFO helper wired into check output.
- `.agents.exm/rules.md`, `.agents/rules.md`: removed unenforced controller/route lines.
- `spec/tamper.md`, `spec/models.md`, `spec/templates.md`, `spec/init.md`, `spec/presets.md`, `spec/main.md`, `spec/agent_exm.md`, `README.md`: synced contracts and docs.
- `tests/v015_part_de.rs` (new) and existing suites: D/E acceptance tests plus fixtures pinned to `forbidden_paths_mode = "off"` and updated embedded/default-template expectations.

**Decisions**:
- `config_loosened` triggers only on error to warn/off, list additions (`forbidden_paths_allow`/`line_length_ignore`), `pointer_files` removal, or `enforce_claude_pointer` true to false; tightening passes.
- `AGENT_GUARD_ALLOW_RAISE=1` applies locally only; CI (`CI=true` or `GITHUB_ACTIONS=true`) ignores it and emits `INFO ALLOW_RAISE ignored in CI`.
- `baseline` refuses new caps above `HEAD` line counts (Markdown total lines, other files non-blank lines) unless `--allow-raise`; absent-file refusal remains first.
- Embedded `.agents.exm/rules.md` and `.agents.exm/init.md` replace starter templates; archive-provided `init.md` is preserved when present, otherwise embedded fallback is written.
- `AGENTS.md` omits JIT spec loading when spec mode is off and omits handoff content unless `enforce_handoff = true`; `.agents/handoff.md` is created only when enabled.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 139 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check, 22 v014, 10 v015_part_a, 7 v015_part_bc, 12 v015_part_de).
- `cargo run -- check --all`: `OK`; stderr empty.

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths only when asked to commit.
- Part F and release notes remain deferred; keep embedded template headers aligned with `.agents.exm/` when versioning.

## [2026-12-19 13:30] v0.1.5 Parts B and C line-length policy and INFO cleanup - Verified

**Changed Files**:
- `src/models.rs`: added `line_length_mode` (`error`/`warn`/`off`, default `error`) via `LineLengthMode`.
- `src/line_length.rs`: added exemptions (`class:list`, `cva(`, `cn(`, `clsx(`, `twMerge(`, `data:`, `base64,`, `d="`), directory-prefix and `*`/`**` ignore matching, unmatched-pattern INFO under `--all`, warn/off routing, and structured report buffers.
- `src/diagnostics.rs`: omit `(+0 more)` and gate `INFO skipped` through `show_skipped`.
- `src/scanner.rs`: excluded `.example`, `.rules`, `.webmanifest`, `.sh`, `.ps1`, `.lock`, `.code-workspace`, and existing non-code config/doc extensions from unsupported-language summaries.
- `src/main.rs`: added `check --verbose`, passed `--all`/`--verbose` gating, merged line-length warnings and INFO lines, and preserved exit codes.
- `spec/line_length.md`, `spec/models.md`, `spec/main.md`, `spec/diagnostics.md`, `spec/scanner.md`, `README.md`: synced contracts and user docs.
- `tests/v015_part_bc.rs` (new), `tests/hardening.rs`: Part B/C acceptance tests and updated expectations for omitted `(+0 more)` and `.sh` exclusion.

**Decisions**:
- `line_length_ignore` non-glob entries match complete path/directory prefixes after stripping trailing `/`; globs treat single `*`/`?` as segment-local and `**`/`**/` as directory-spanning.
- Unmatched ignore-pattern INFO is emitted only in `--all`; `INFO skipped` requires `--all` or `--verbose`; `INFO 0 files checked` remains unchanged for clean empty incremental scans.
- `Diagnostic::render` suppresses the `more` suffix when the count is zero.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 127 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check, 22 v014, 10 v015_part_a, 7 v015_part_bc).
- `cargo run -- check --all`: `OK`; stderr empty (`.sh`, `.ps1`, and `.code-workspace` are no longer summarized).

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths only when asked to commit.
- Keep `spec/line_length.md` aligned with prefix/glob matching and unmatched INFO behavior; Parts D-F remain out of scope.




