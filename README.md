# agent-guard

`agent-guard` is a standalone, cross-platform CLI that keeps repository architecture and size budgets enforceable. It scaffolds governance files, records shrink-only size ratchets, checks spec mirrors, and syncs versioned Markdown presets. It ships as a single binary with no runtime dependencies.

## What It Does

- **Size ratchets** — 600-line source files, 80-line functions, and 250-line Markdown documents. Existing debt can be grandfathered, but every cap may only shrink.
- **Architecture scaffolding** — `agent-guard init` writes `AGENTS.md`, `CLAUDE.md`, repository rules, a pre-commit hook, app directories, and an initial baseline.
- **Spec mirror checks** — every primary source file can require a matching document under `spec/`, so behavior and documentation stay aligned.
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
| Spec 1:1 mirrors | Warn only | Every primary source file has a mirrored `<spec_dir>/<path>.md` |
| Managed presets | `--sync` or auto | Pulls newer GitHub preset Markdown files before checks |

The checker walks the repository with `.gitignore` support, skips common vendored directories, and compares current sizes with a committed `.file-sizes.json` baseline. All findings are reported before exiting with code `1`.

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

### `agent-guard init [--apps name1,name2] [--force]`

Writes governance files, hooks, app directories, a skill, and the initial baseline. `--apps` enables multi-app mode; `--force` overwrites existing scaffold files.

### `agent-guard check [--sync] [--json]`

Runs the size ratchet and every architecture policy check, reports all findings, and exits `1` when any error remains. Spec-mirror warnings do not fail the run. `--sync` pulls newer presets first; explicit sync failures fail the check, while automatic sync failures warn and continue offline. `--json` emits `passed`, `errors`, `warnings`, and `messages`.

### `agent-guard count <paths> [--json]` / `countline`

Measures Markdown, source, and other text files against effective limits and ratchet caps. `countline` is an alias. It exits `0` when every target is readable, even when a budget is `OVER`.

### `agent-guard baseline`

Snapshots current over-limit entries as shrink-only caps. Existing `generated` entries are preserved. Use it only for intentional legacy debt; new code must stay within the default limits.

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
spec_mirror_mode = "warn"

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

- `spec_mirror_mode`: `"off"`, `"warn"` (default), or `"error"`.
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

All caps are shrink-only. A cap that is no longer necessary must be removed.

## Agent Skill

`init` writes `.agents/skills/agent-guard/SKILL.md` when missing. The skill documents `count <paths> --json`, `check --json`, `baseline`, and `update` so agents can discover the workflow without extra code. The same template is kept in `.agents.exm/skills/agent-guard/SKILL.md`.

## Development

```sh
cargo check
cargo test
cargo build --release
cargo run -- check
```

Keep source files under 600 lines, functions under 80 lines, and Markdown files at most 250 lines. Every primary source file needs a matching `spec/` mirror. Update the mirror when behavior changes.

## Proven Impact (A/B Benchmark)

In controlled A/B evaluations across both brownfield and greenfield projects, `agent-guard` consistently enforced **modular file architecture, 1:1 `spec/` documentation, and transparent session handoffs**—while reducing cumulative input tokens by **~8.7%** on existing codebases and cutting greenfield wall-clock time by **46%**.

- **Summary & Trace Analysis**: [BENCHMARK.md](BENCHMARK.md)
- **Full Raw Repos & Session Transcripts**: [LoZHong/agent-guard-b](https://github.com/LoZHong/agent-guard-b)
