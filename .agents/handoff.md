# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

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

## [2026-12-19 12:00] v0.1.5 Part A app paths, config errors, init defaults - Verified

**Changed Files**:
- `src/checks.rs`: missing app `root`/`src_dir` warnings, `spec_mirror_mode` gating, and `src_unreadable` for unreadable existing source directories.
- `src/models.rs`: `CONFIG agent-guard.toml:<line>` parse and unknown-enum diagnostics with line extraction.
- `src/main.rs`: map config load failures to exit code `2` while keeping policy failures at `1`.
- `src/diagnostics.rs`: raw-lead diagnostic rendering for config-path warnings.
- `src/init.rs`: detect Laravel `app/` source directories, keep existing `src/` layouts, and skip source/spec/apps scaffolding when no source directory exists.
- `spec/models.md`, `spec/main.md`, `spec/checks.md`, `spec/diagnostics.md`, `spec/init.md`: synced mirrored contracts.
- `tests/v015_part_a.rs` (new), `tests/cli.rs`: Part A acceptance coverage and updated init fixtures.

**Decisions**:
- Missing app source directories warn as `apps.<name> src_dir '<dir>' not found` only when `spec_mirror_mode != "off"`; `md-in-src` is skipped and the check still exits `0`.
- Invalid `agent-guard.toml` parse/enum errors emit the `CONFIG` diagnostic on stderr and exit `2`; ordinary policy findings stay at `1`.
- Default `init` sets `src_dir = "app"` for Laravel (`composer.json` + `artisan`), uses `src/` when present, and writes no `src/`, `spec/`, or `[[apps]]` block when neither exists.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 120 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check, 22 v014, 10 v015_part_a).
- `cargo run -- check --all`: `OK`; stderr reports `INFO skipped 3 unsupported files (.code-workspace ×1, .ps1 ×1, .sh ×1)`.

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths when asked to commit.
- Re-run `cargo test` and `agent-guard check --all` after further edits; keep `spec/checks.md` aligned if unreadable-source rules change.

## [2026-12-18 16:00] v0.1.4 finalized scope items - Verified

**Changed Files**:
- `src/forbidden.rs` (new): git-tracked forbidden paths (`forbidden_path`), `warn`/`error`/`off` modes, non-git INFO skip, extra/allow patterns, and `.gitignore` appending.
- `src/tamper.rs` (new): `HEAD` cap/`max_*` tamper protection (`cap_raised`, `cap_added`, `limit_raised`), `AGENT_GUARD_ALLOW_RAISE=1` override, and baseline new-file/HEAD-raise guards.
- `src/checks.rs`: `pointer_files` enforcement with `enforce_claude_pointer` compatibility, spec orphan/stub cleanliness, policy INFO lines, and forbidden-path wiring.
- `src/line_length.rs`: supported-source-only scope, `class=`/`className=`/URL exemptions, one finding per file with `(+N more)`, and `split the line; do not minify` hint.
- `src/models.rs`, `src/diagnostics.rs`, `src/main.rs`, `src/ratchet.rs`, `src/scanner.rs`, `src/init.rs`, `src/templates.rs`: config fields, `Diagnostic::with_more`, zero-file stdout/stderr split, `cap_raised` id, pinned CI workflow generation, and `.gitignore` init hook.
- `spec/forbidden.md`, `spec/tamper.md` (new) plus affected specs, `README.md`, and `AGENTS.md`.
- `tests/v014.rs` (new), `tests/hardening.rs`, `tests/check_modes.rs`, `tests/cli.rs`: regressions for items 1-6 and updated contracts.

**Decisions**:
- `forbidden_paths_mode` defaults to `off` in code for backward compatibility; `init` writes `"error"`. `GEMINI.md` is forbidden unless listed in effective `pointer_files`.
- Spec cleanliness is active only when `spec_mirror_mode != "off"`; orphan specs follow mode, stubs under 5 non-blank lines always warn.
- Cap/limit tamper checks skip when `HEAD` cannot be resolved; `AGENT_GUARD_ALLOW_RAISE=1` only bypasses `max_*` raises.
- Incremental zero-file checks print strictly `OK` on stdout and `INFO 0 files checked; use --all in CI` on stderr; JSON output is unchanged.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 110 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check, 22 v014).
- `cargo run -- check --all`: `OK`; stderr reports `INFO skipped 2 unsupported files (.ps1 ×1, .sh ×1)`.

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths when asked to commit.
- Keep new specs `spec/forbidden.md` and `spec/tamper.md` synchronized with any behavior change.
