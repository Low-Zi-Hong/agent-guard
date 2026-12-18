# agent-guard

`agent-guard` is a standalone, cross-platform CLI that keeps repository architecture and size budgets enforceable. It scaffolds governance files, records shrink-only size ratchets, checks spec mirrors, and syncs versioned Markdown presets. It ships as a single binary with no runtime dependencies.

## What It Does

- **Size ratchets** — 600-line source files, 80-line functions, and 250-line Markdown documents. Existing debt can be grandfathered, but every cap may only shrink: `check` fails on any cap increase and `baseline` refuses raises without `--allow-raise`.
- **Architecture scaffolding** — `agent-guard init` writes `AGENTS.md`, `CLAUDE.md`, repository rules, a pre-commit hook, app directories, and an initial baseline.
- **Spec mirror checks** — optional (off by default): every primary source file can require a matching document under `spec/`, so behavior and documentation stay aligned.
- **Versioned preset sync** — managed Markdown presets carry a version header and can be pulled from GitHub without embedding rules in the binary.
- **AI skill discovery** — `init` writes `.agents/skills/agent-guard/SKILL.md`, which Claude Code, Cursor, and OpenCode can discover automatically.

Works on Windows, macOS, and Linux.

## Quick Install

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/Low-Zi-Hong/agent-guard/main/install.ps1 | iex
```

The Windows installer places the binary in `%LOCALAPPDATA%\agent-guard\bin`, adds that directory to your user `PATH`, and updates the current session.

### macOS and Linux

```sh
curl -fsSL https://raw.githubusercontent.com/Low-Zi-Hong/agent-guard/main/install.sh | sh
```

The shell installer uses `/usr/local/bin` when it is writable, otherwise `$HOME/.local/bin`. It prints PATH instructions when the install directory is not already on your `PATH`.

### Rust Users

```sh
cargo install --git https://github.com/Low-Zi-Hong/agent-guard
```

No Rust toolchain is required for the prebuilt binaries. Every tagged release publishes these assets:

| Platform | Release asset |
| --- | --- |
| Windows x86_64 | `agent-guard-windows-x86_64.exe` |
| Linux x86_64 (static musl) | `agent-guard-linux-x86_64` |
| macOS Apple Silicon | `agent-guard-macos-aarch64` |
| macOS Intel | `agent-guard-macos-x86_64` |

## AI Agent Zero-Config Prompt

Give this three-line prompt to Claude Code, Cursor, or OpenCode:

```text
Install agent-guard for this operating system using the one-line installer from https://github.com/Low-Zi-Hong/agent-guard#quick-install.
Run `agent-guard init` in this repository and review every file it creates.
Run `agent-guard check` and fix any reported violations without weakening the configured limits.
```

## Quick Start

Scaffold a single-app repository (`src/` and `spec/` at the root):

```sh
agent-guard init
```

Scaffold multiple sub-applications:

```sh
agent-guard init --apps backend,web,admin
```

Existing files are skipped and logged as `skipped (exists)`. Pass `--force` to overwrite scaffold files, then refresh the baseline:

```sh
agent-guard init --apps backend,web,admin --force
agent-guard baseline
```

Running `agent-guard` without a subcommand is the same as `agent-guard check`.

## What `check` Enforces

| Check | Default | Measurement |
| --- | --- | --- |
| Size ratchet | Yes | 600 lines per source file, 80 per function, 250 per Markdown file |
| `CLAUDE.md` pointer | Yes | Must trim to exactly one required line |
| Pure source directories | Yes | No `.md` files inside `src_dir` |
| Spec 1:1 mirrors | Off (opt-in) | Every primary source file has a mirrored `<spec_dir>/<path>.md` |
| Handoff log | Off (opt-in) | Requires `.agents/handoff.md` when `enforce_handoff = true` |
| Managed presets | `--sync` or auto | Pulls newer GitHub preset Markdown files before checks |

By default, `check` scans only git-changed and untracked files (falling back to a full scan outside Git); pass `--all` to scan the entire repository, or `--base <ref>` (for example `--base origin/main`) to inspect files changed since that ref and compare `.file-sizes.json` against it. In CI, run `agent-guard check --all`. The checker honors `.gitignore`, skips common vendored directories, treats a missing `.file-sizes.json` as empty legacy caps, and exits with code `1` when any error remains.

### Diagnostic Contract

Text output uses one terse line per finding:

```text
<LEVEL> <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>
```

- `FAIL` lines fail the check (`1`); `WARN` lines are non-blocking and still exit `0`.
- Rule IDs include `file_lines`, `fn_lines`, `md_lines`, `md_in_src`, `spec_mirror`, `ratchet`, `ratchet_raise`, `parse_error`, `claude_pointer`, `handoff`, and `preset`.
- A clean pass with zero `[ASSUMPTION]` markers prints `OK` to stdout with empty stderr; an incremental pass that selected zero files prints `OK (0 files checked; use --all in CI)` instead. Findings print to stderr.
- Only supported source files are scanned; `spec/`, `docs/`, `tests/`, Markdown, `.agents/`, `.agents.exm/`, `agent-guard.toml`, and `.file-sizes.json` are ignored.
- Incremental scans count added diff lines plus untracked source files; `--all` scans repository-wide source files.
- When observations are positive, one trailing stderr line is appended without changing the exit code:
  `INFO assumptions <N> → list and confirm each [ASSUMPTION] in your final report`.
- `--json` keeps `{ "passed", "errors", "warnings", "messages" }` unchanged for machine consumers.

## Scaffolded Layout

```text
.
├── README.md
├── AGENTS.md
├── CLAUDE.md
├── agent-guard.toml
├── .agents/
│   ├── rules.md
│   ├── handoff.md
│   ├── skills/
│   │   ├── .gitkeep
│   │   └── agent-guard/SKILL.md
│   └── archive/.gitkeep
├── .githooks/pre-commit
├── .file-sizes.json
├── src/                  # single-app mode
├── spec/
└── <app>/                # multi-app mode
    ├── README.md
    ├── src/
    └── spec/
```

`init` also runs `git config core.hooksPath .githooks` when `.git` exists. The pre-commit hook runs `agent-guard check` and refuses to commit when the binary is missing from `PATH`.

## CLI Reference

### `agent-guard init [--apps name1,name2] [--force] [--run]`

Writes governance files, hooks, app directories, a skill, and the initial baseline. `--apps` enables multi-app mode; `--force` overwrites existing scaffold files. `init` caches the latest `agents-exm.zip` GitHub release asset under `~/.agent-guard/cache/`, refreshes it only when the cache is missing or its release tag differs, and unpacks it into `.agents/` (mapping `agent-guard.toml.exm` to `./agent-guard.toml` and skipping existing files unless `--force` is set). It then prints a copy-paste prompt for `.agents/init.md`, or with `--run` launches the first available `opencode`, `claude`, or `codex` CLI with the prompt.

### `agent-guard check [--all] [--base <ref>] [--sync] [--json]`

Runs the size ratchet and every architecture policy check. By default it scans only git-changed and untracked files; `--all` scans the whole repository and `--base <ref>` inspects files changed since that ref. `check` compares `.file-sizes.json` against `HEAD` (or `--base <ref>`) and fails with `ratchet_raise` when any existing cap increased. Passing text output is `OK` with zero assumptions (or `OK (0 files checked; use --all in CI)` when an incremental scan selected zero files); findings print `FAIL`/`WARN` lines matching `<LEVEL> <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>`, and assumptions append one `INFO assumptions <N> → ...` line. `--sync` pulls newer presets first; explicit sync failures fail the check, while automatic sync failures warn and continue offline. `--json` emits unchanged `passed`, `errors`, `warnings`, and `messages`.

### `agent-guard count <paths> [--json]` / `countline`

Measures Markdown, source, and other text files against effective limits and ratchet caps. `countline` is an alias. It exits `0` when every target is readable, even when a budget is `OVER`.

### `agent-guard baseline [--allow-raise]`

Snapshots current over-limit entries as shrink-only caps. Existing `generated` entries are preserved. It refuses to raise any existing cap unless `--allow-raise` is explicitly passed. Use it only for intentional legacy debt; new code must stay within the default limits.

### `agent-guard update [--dry-run]`

Pulls newer managed preset Markdown files from GitHub. `--dry-run` reports pending changes without writing.

## Configuration

### `agent-guard.toml`

```toml
max_file_lines = 600
max_function_lines = 80
max_markdown_lines = 250
enforce_claude_pointer = true
forbid_md_in_src = true
spec_mirror_mode = "off"
enforce_handoff = false

[presets]
repo = "Low-Zi-Hong/agent-guard"
branch = "main"
auto_update_on_check = false

[[presets.files]]
local = ".agents/rules.md"
remote = ".agents.exm/rules.md"

[[apps]]
name = "agent-guard"
root = "."
src_dir = "src"
spec_dir = "spec"
```

- `spec_mirror_mode`: `"off"` (default), `"warn"`, or `"error"`.
- `enforce_handoff`: `false` by default; set `true` to require `.agents/handoff.md`.
- Managed preset Markdown starts with `<!-- agent-guard-preset: <name>@<x.y.z> -->` on line 1.
- An empty `[[apps]]` list means a single app rooted at `.` with `src/` and `spec/`.
- When `agent-guard.toml` is absent, `.file-sizes.json` limits apply; when present, its thresholds override them.

### `.file-sizes.json`

```json
{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": {}, "functions": {}, "markdown": {} },
  "generated": {}
}
```

- `caps.files`: relative paths allowed to exceed the file limit.
- `caps.functions`: `relative/path.rs::name@line` entries allowed to exceed the function limit.
- `caps.markdown`: Markdown paths allowed to exceed the doc limit.
- `generated`: paths excluded from scanning entirely.

All caps are shrink-only. `check` fails when any existing cap is raised relative to `HEAD` or `--base <ref>`, and `baseline` refuses raises unless `--allow-raise` is passed. A cap that is no longer necessary must be removed.

## Agent Skill

`init` writes `.agents/skills/agent-guard/SKILL.md` when missing. The skill documents `count <paths> --json`, `check --json`, `baseline`, and `update` so agents can discover the workflow without extra code. The same template is kept in `.agents.exm/skills/agent-guard/SKILL.md`.

## Development

```sh
cargo check --all-targets
cargo test
cargo build --release
cargo run -- check --all
```

CI runs the test suite and `agent-guard check --all` (see `.github/workflows/ci.yml`).

Keep source files under 600 lines, functions under 80 lines, and Markdown files at most 250 lines. Every primary source file needs a matching `spec/` mirror. Update the mirror when behavior changes.

## Proven Impact (A/B Benchmark)

In controlled A/B evaluations across both brownfield and greenfield projects, `agent-guard` consistently enforced **modular file architecture, 1:1 `spec/` documentation, and transparent session handoffs**—while reducing cumulative input tokens by **~8.7%** on existing codebases and cutting greenfield wall-clock time by **46%**.

- **Summary & Trace Analysis**: [BENCHMARK.md](BENCHMARK.md)
- **Full Raw Repos & Session Transcripts**: [LoZHong/agent-guard-b](https://github.com/LoZHong/agent-guard-b)
