# agent-guard

`agent-guard` is a standalone, cross-platform Rust CLI that scaffolds and enforces the standardized repository architecture. It combines shrink-only size ratchets, architecture policy checks, and versioned preset Markdown synchronization.

## Checks

| Check | Enforced by default | Measurement |
| --- | --- | --- |
| Size ratchet | Yes | 600 lines per source file, 80 per function, 250 per Markdown file |
| `CLAUDE.md` pointer | Yes | Must trim to exactly one required line |
| Pure source directories | Yes | No `.md` files inside `src_dir` |
| Spec 1:1 mirrors | Warn only | Every primary source file has a mirrored `<spec_dir>/<path>.md` |
| Managed presets | `--sync` or auto | Pulls newer GitHub preset Markdown files before checks |

The checker walks the repository with `.gitignore` support, ignores common vendored directories, and compares current sizes with a committed `.file-sizes.json` baseline. All findings are reported before exiting with code `1`.

## Installation

```sh
cargo build --release
cargo install --path .
```

Prebuilt artifacts are published for `v*` tags: `agent-guard-windows-x86_64.exe` and `agent-guard-linux-x86_64` (static musl build).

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
- `agent-guard update [--dry-run]` replaces missing, invalid, or older local presets.
- `check --sync` or `auto_update_on_check = true` pulls before checks; offline auto-sync warns and continues.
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

## Commands

### `agent-guard count <paths> [--json]`

Measures Markdown, source, and other text files against the effective TOML limits and ratchet caps. `countline` is an alias. Markdown reports total lines; source files report non-blank lines and every detected function; other text files report total and non-blank lines. `--json` emits structured output with `limits`, `files`, and `errors`. It exits `0` when every target is readable, even when a budget is `OVER`.

### `agent-guard check [--sync] [--json]`

Runs the size ratchet and every architecture policy check, reports all findings, and exits `1` when any error remains. Spec-mirror warnings do not fail the run. `--sync` pulls newer presets first; automatic sync failures are warnings, while explicit `--sync` failures fail the check. `--json` emits `passed`, `errors`, `warnings`, and `messages` for agents and scripts.

### `agent-guard update [--dry-run]`

Pulls newer managed preset Markdown files from GitHub. `--dry-run` reports pending changes without writing.

### `agent-guard baseline`

Snapshots current over-limit entries as shrink-only caps. Existing `generated` entries are preserved. Use it only for intentional legacy debt; new code must stay within the default limits.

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
