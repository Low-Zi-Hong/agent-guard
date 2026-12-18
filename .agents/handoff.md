# Session Handoff

Keep the three most recent entries. Prepend new entries at the top.

## [2026-12-18 12:00] v0.1.4 hardening batch 1 - Verified

**Changed Files**:
- `src/ratchet.rs`: added `CapRaise`, `cap_raises`, and `raise_refusal` for shrink-only cap-raise detection and baseline refusal.
- `src/main.rs`: added `check --base <ref>` change scoping and cap comparison, `baseline --allow-raise` refusal, and the zero-file incremental `OK (0 files checked; use --all in CI)` message; assumption diffs honor `--base`.
- `tests/hardening.rs` (new), `tests/check_modes.rs`: six hardening regressions and zero-file expectation updates.
- `.github/workflows/ci.yml` (new): CI runs `cargo test --locked` and `agent-guard check --all`.
- `Cargo.toml`, `Cargo.lock`: bumped the crate version from `0.1.3` to `0.1.4`.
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

## [2026-12-16 13:00] Cached agents-exm init flow - Verified

**Changed Files**:
- `Cargo.toml`, `Cargo.lock`: added `zip` 2.6.1 (deflate only) for release archive extraction.
- `src/agent_exm.rs` (new): caches `agents-exm.zip` under `~/.agent-guard/cache/`, checks the latest release by `tag_name`, extracts into `.agents/` (mapping `agent-guard.toml.exm` to `./agent-guard.toml`), prints the `.agents/init.md` prompt, and launches detected `opencode`/`claude`/`codex` CLIs.
- `src/init.rs`, `src/main.rs`: added `init --run`, cached extraction before baseline scanning, and prompt/agent handoff.
- `spec/agent_exm.md` (new), `spec/init.md`, `spec/main.md`: mirrored contracts for the cache, extraction, and CLI flag.
- `AGENTS.md`, `README.md`: documented the new module and init behavior.
- `tests/cli.rs`, `tests/init_agent_exm.rs`: hermetic init environment plus 9 cached-release/extraction/prompt/`--run` integration tests.

**Decisions**:
- Freshness compares only the cached release `tag_name`; metadata lives in `agents-exm.json`.
- Archive extraction rejects unsafe entries/symlinks, caps archive/extracted sizes, skips existing targets unless `--force`, and maps `agent-guard.toml.exm` to the project root.
- Release-check failures warn and fall back to a stale cache or skip extraction; `init` still succeeds offline.
- `--run` detects `opencode run`, `claude -p`, then `codex exec` on `PATH` (Windows `.cmd`/`.bat` via `ComSpec /C`).

**Guard Status**:
- `cargo test`: 16 unit + 25 CLI + 9 init_agent_exm + 1 self-check tests passed.
- `cargo run -- check`: passed with zero warnings.
- `.file-sizes.json` caps remain empty.

**Next Step / Traps**:
- The release asset must stay named `agents-exm.zip` with `init.md` at the archive root.
- Keep generated `.agents/init.md` within the Markdown line budget.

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

