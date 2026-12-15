# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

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

## [2026-12-15 17:30] Count, JSON check, and skill - Verified

**Changed Files**:
- `src/count.rs`, `spec/count.md`: added `count`/`countline` with text and JSON budget reports.
- `src/main.rs`: added `Count`, `check --json`, structured `Finding` reports, and preset sync wiring.
- `src/models.rs`, `src/checks.rs`: added `Finding`, violation detail/finding helpers, and removed dead code.
- `src/scanner.rs`: added public `FunctionSpan`, `function_spans`, and `keep_entry`.
- `src/presets.rs`: parse headers from the first non-empty line and extended tests.
- `src/templates.rs`, `src/init.rs`: added `SKILL_TEMPLATE` and scaffold `.agents/skills/agent-guard/SKILL.md`.
- `.agents.exm/skills/agent-guard/SKILL.md`, `.agents/skills/agent-guard/SKILL.md`: added the agent skill.
- `spec/`: added `count`; updated `main`, `models`, `checks`, `init`, `scanner`, `templates`, and `presets`.
- `tests/cli.rs`: added count, `check --json`, and skill scaffold tests.
- `README.md`, `AGENTS.md`: documented the new commands and skill.

**Decisions**:
- Ratchet details remain dynamic; starter rules no longer hardcode a preset version.
- `check --json` emits `passed`, `errors`, `warnings`, and `messages` with no extra stdout.
- `count` exits `0` when all targets are readable even if a budget is `OVER`.

**Guard Status**:
- `cargo test`: 12 unit + 24 CLI + 1 self-check tests passed.
- `cargo check --all-targets`: pass with zero warnings.
- `cargo run -- check`: blocked by session shell policy; `tests/self_check.rs` covers the same check.

**Next Step / Traps**:
- Run `cargo run -- check` in an unrestricted shell if an exact invocation is required.
- Bump `.agents.exm/rules.md` only when changing canonical rules content.

## [2026-12-15 16:30] Markdown budget 250 - Verified

**Changed Files**:
- `src/models.rs`: raised `MAX_MARKDOWN_LINES` from 150 to 250.
- `src/templates.rs`: generated rules, AGENTS guidance, and `agent-guard.toml` now use 250.
- `agent-guard.toml`, `.file-sizes.json`: raised the Markdown limit to 250.
- `.agents/rules.md`, `.agents.exm/rules.md`, `.agents.exm/init.md`, `.agents.exm/agent-guard.toml.exm`: documented the 250-line budget.
- `README.md`, `AGENTS.md`, `spec/models.md`: aligned public docs and mirrors.
- `tests/cli.rs`: updated the expected baseline limit.

**Decisions**:
- The rulebook raised the Markdown cap to 250; code defaults, config, and templates now match.
- Preset headers stay at `0.0.1`; no version bump was requested.

**Guard Status**:
- `cargo check --locked --all-targets`: pass with zero warnings.
- `cargo test --locked`: 25 tests passed (9 unit, 15 CLI, 1 self-check).
- `cargo run -- check`: blocked by the session shell policy; `tests/self_check.rs` covers the same check.

**Next Step / Traps**:
- Run `agent-guard check` in an unrestricted shell if an exact invocation is required.
- `.agents.exm/rules.md` changed at the same `0.0.1` version; bump the header before distributing the 250-line rule to other repositories.
