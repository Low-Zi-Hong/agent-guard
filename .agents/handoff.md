# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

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

## [2026-12-15 15:30] Preset sync - Verified

**Changed Files**:
- `Cargo.toml`: kept `0.0.1` and added `ureq` with Rustls TLS.
- `src/models.rs`: added `PresetsConfig` and `PresetFileConfig` plus defaults.
- `src/presets.rs`: added header parsing, version comparison, GitHub fetch, sync, and unit tests.
- `src/main.rs`: added `update [--dry-run]` and `check [--sync]` wiring.
- `src/templates.rs`: added the preset header and generated `[presets]` config.
- `spec/`: mirrored `presets` and updated `main`, `models`, and `templates`.
- `.agents/rules.md`, `.agents.exm/init.md`: added and corrected preset headers.
- `.agents.exm/agent-guard.toml.exm`: replaced the malformed example with a valid preset config.
- `README.md`, `AGENTS.md`: documented preset commands and configuration.

**Decisions**:
- Presets are fetched from GitHub raw URLs; canonical rules content is never embedded in Rust.
- `check` fetches only with `--sync` or `auto_update_on_check = true`.
- Explicit `--sync` failures fail the check; automatic sync failures warn and continue offline.

**Guard Status**:
- `cargo check`: pass with zero warnings.
- `cargo test`: 9 unit, 15 CLI, and 1 self-check test passed.
- `agent-guard check`: pass through `tests/self_check.rs`; direct `cargo run` is blocked by the session shell policy.

**Next Step / Traps**:
- Run `cargo run -- check` in an unrestricted shell if an exact invocation is required.
- `agent-guard update` needs network access to `raw.githubusercontent.com`.
