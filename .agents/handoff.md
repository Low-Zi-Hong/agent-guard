# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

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

## [2026-12-18 14:30] v0.1.4 hardening batch 2 - Verified

**Changed Files**:
- `src/cleaner.rs` (new): stateful syntax-aware line cleaner extracted from scanner, with JS-like regex handling and Python `"""`/`'''` multiline triple-quote state.
- `src/scanner.rs`: added `.mjs`, `.cjs`, `.mts` as supported source extensions; classification helpers for lockfiles, generated/minified assets, excluded static/binary extensions, non-code text, and unsupported code languages; language-agnostic file limits and unsupported-file counts.
- `src/line_length.rs` (new): configurable `max_line_length` policy with comment, long-URL, path/line ignore-pattern, lockfile, minified-asset, and binary exemptions plus terse `line_length` diagnostics.
- `src/models.rs`, `agent-guard.toml`, `src/templates.rs`: added `max_line_length` (default `200`) and `line_length_ignore` config with serde aliases.
- `src/diagnostics.rs`, `src/main.rs`: wired line-length and unsupported findings; added `INFO skipped <N> unsupported files (...)` text summary before `INFO assumptions`, leaving JSON unchanged.
- `spec/cleaner.md`, `spec/line_length.md` (new), `spec/scanner.md`, `spec/models.md`, `spec/main.md`, `spec/diagnostics.md`, `spec/templates.md`: synced mirrored contracts.
- `tests/hardening.rs`: six new regressions for `.mjs`/`.cjs`/`.mts`, unsupported-language summaries and file limits, line-length exemptions/minified failure, custom limits, and Python triple-quoted docstrings.
- `AGENTS.md`, `README.md`, `.agents/handoff.md`: updated architecture map, user docs, and session log.

**Decisions**:
- `.mjs`, `.cjs`, and `.mts` receive full JS/TS function parsing and file/line limits.
- Unsupported code languages receive language-agnostic file line limits and one aggregated `INFO skipped` summary keyed by lowercase extension; lockfiles, generated/minified assets, CSS, HTML, static assets, and binaries are skipped entirely.
- `max_line_length = 0` disables the line-length policy; pure comments, long URL spans, and substring or `*`/`?` wildcard patterns in `line_length_ignore` are exempt.
- Python triple-quote state preserves whitespace-only lines so multiline docstrings do not hide functions or corrupt indentation-based spans.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test -q`: 88 passed, 0 failed (22 unit, 19 check_modes, 25 cli, 12 hardening, 9 init_agent_exm, 1 self_check).
- `cargo run -- check --all`: `OK`; stderr reports `INFO skipped 2 unsupported files (.ps1 ×1, .sh ×1)` for the repository install scripts.

**Next Step / Traps**:
- Changes are uncommitted; stage explicit paths when asked to commit.
- Keep `spec/cleaner.md` and `spec/line_length.md` in sync with any cleaner or line-length changes.

## [2026-12-18 12:00] v0.1.4 hardening batch 1 - Verified

**Changed Files**:
- `src/ratchet.rs`: added `CapRaise`, `cap_raises`, and `raise_refusal` for shrink-only cap-raise detection and baseline refusal.
- `src/main.rs`: added `check --base <ref>` change scoping and cap comparison, `baseline --allow-raise` refusal, and the zero-file incremental `OK (0 files checked; use --all in CI)` message; assumption diffs honor `--base`.
- `tests/hardening.rs` (new), `tests/check_modes.rs`: six hardening regressions and zero-file expectation updates.
- `.github/workflows/ci.yml` (new): CI runs `cargo test --locked` and `agent-guard check --all`.
- `Cargo.toml`, `Cargo.lock`: bumped the crate version from `0.1.3` to `0.1.4`.
- `.agents/rules.md`, `.agents.exm/rules.md`, `src/agent_exm.rs`: updated preset headers and release fixture tag to `0.1.4` / `v0.1.4`.
- `spec/main.md`, `spec/ratchet.md`, `README.md`, `AGENTS.md`: synced contracts, CLI docs, and workflow map.

**Decisions**:
- Cap-raise checks compare `.file-sizes.json` against `--base` (default `HEAD`); lowering, removing, and adding caps are allowed.
- Incremental scans use `git diff --name-only <ref>` plus untracked files; zero selected files prints the CI hint in text mode only, leaving JSON unchanged.
- `baseline` refuses cap increases unless `--allow-raise` is passed.

**Guard Status**:
- `cargo check --all-targets`: passed.
- `cargo test`: 19 unit + 19 check_modes + 25 cli + 6 hardening + 9 init_agent_exm + 1 self_check tests passed (79 total).
- `cargo run -- check --all`: `OK`.

**Next Step / Traps**:
- P0-3, P0-4, and P0-5 remain pending for later batches.
- Changes are uncommitted; stage explicit paths when asked to commit.

