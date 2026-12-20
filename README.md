# agent-guard

`agent-guard` is a standalone, cross-platform CLI that keeps repository architecture and size budgets enforceable. It scaffolds governance files, records shrink-only size ratchets, checks spec mirrors, blocks tracked tool-specific clutter, and syncs versioned Markdown presets. It ships as a single binary with no runtime dependencies.

## What It Does

- **Size ratchets** — 600-line source files, 80-line functions, 250-line Markdown documents, and 200-character source lines. Existing debt can be grandfathered, but caps, `max_*` thresholds, and policy modes are tamper-protected: `check` fails on cap raises, new-file caps, threshold increases, or loosened policy configuration.
- **Architecture scaffolding** — `agent-guard init` writes `AGENTS.md`, `CLAUDE.md`, repository rules, a pre-commit hook, a CI workflow, app directories, and an initial baseline.
- **Forbidden paths** — Git-tracked tool-specific files (`.claude/`, `.cursor/`, `AGENT.md`, `.aider*`, and similar) are flagged in `warn` mode by default and fail in `error` mode unless allow-listed.
- **Pointer files** — configurable pointer files (default `CLAUDE.md`) must contain the exact one-line pointer.
- **Spec mirror checks** — optional: every primary source file can require a matching document under `spec/`, with orphan and stub detection.
- **Versioned preset sync** — managed Markdown presets carry a version header and can be pulled from GitHub; canonical rules/init templates are embedded and report drift when local copies are behind.
- **AI skill discovery** — `init` writes `.agents/skills/agent-guard/SKILL.md`, which Claude Code, Cursor, and OpenCode can discover automatically.

Works on Windows, macOS, and Linux.

## Quick Install

### Windows (PowerShell)

```powershell
irm https://raw.githubusercontent.com/Low-Zi-Hong/agent-guard/main/install.ps1 | iex
```

### macOS and Linux

```sh
curl -fsSL https://raw.githubusercontent.com/Low-Zi-Hong/agent-guard/main/install.sh | sh
```

### Rust Users

```sh
cargo install --git https://github.com/Low-Zi-Hong/agent-guard
```

Every tagged release publishes these assets:

| Platform | Release asset |
| --- | --- |
| Windows x86_64 | `agent-guard-windows-x86_64.exe` |
| Linux x86_64 (static musl) | `agent-guard-linux-x86_64` |
| macOS Apple Silicon | `agent-guard-macos-aarch64` |
| macOS Intel | `agent-guard-macos-x86_64` |

## Quick Start

```sh
agent-guard init                          # single-app layout (src/, spec/)
agent-guard init --apps backend,web,admin # multi-app layout
agent-guard check                         # changed/untracked files
agent-guard check --all                   # full repository scan
agent-guard check --json                  # structured findings
```

Existing files are skipped and logged as `skipped (exists)`. Pass `--force` to overwrite scaffold files, then refresh the baseline:

```sh
agent-guard init --force
agent-guard baseline
```

Running `agent-guard` without a subcommand is the same as `agent-guard check`.

## What `check` Enforces

| Check | Default | Measurement |
| --- | --- | --- |
| Size ratchet | Yes | 600 lines per source file, 80 per function, 250 per Markdown file |
| Code line length | Yes | 200 characters on supported source files; `line_length_mode` is `"error"` (default), `"warn"`, or `"off"`; `0` disables; comments, `class=`, `className=`, `class:list`, `cva(`, `cn(`, `clsx(`, `twMerge(`, `http://`, `https://`, `data:`, `base64,`, `d="`, lockfiles, minified assets, and `line_length_ignore` prefixes/globs are exempt |
| Pointer files | Yes | Every listed file (default `CLAUDE.md`) trims to exactly the required line |
| Pure source directories | Yes | No `.md` files inside `src_dir` |
| Forbidden paths | `warn` in code; `init` writes `error` | Git-tracked tool files and directories are rejected or warned |
| Spec 1:1 mirrors | Off (opt-in) | Every primary source file has a mirrored `<spec_dir>/<path>.md` |
| Spec cleanliness | Off (opt-in) | Orphan specs warn/fail by mode; specs under 5 non-blank lines always warn |
| Handoff log | Off (opt-in) | Requires `.agents/handoff.md` when `enforce_handoff = true` |
| Cap/limit tamper | Yes | Caps and `max_*` thresholds are compared against `HEAD` |
| Managed presets | `--sync` or auto | Pulls newer GitHub preset Markdown files before checks |

By default, `check` scans only git-changed and untracked files (falling back to a full scan outside Git); pass `--all` to scan the entire repository, or `--base <ref>` to inspect changes since a ref. In CI, run `agent-guard check --all`. The checker honors `.gitignore`, skips common vendored directories, treats a missing `.file-sizes.json` as empty legacy caps, and exits with code `1` when any error remains.

### Diagnostic Contract

Text output uses one terse line per finding:

```text
<LEVEL> <path>:<line> <rule_id> <actual>/<limit>[ (+<more> more)] → <fix_hint>
```

- `FAIL` lines fail the check (`1`); `WARN` lines are non-blocking and still exit `0`.
- Rule IDs include `file_lines`, `fn_lines`, `md_lines`, `line_length`, `md_in_src`, `spec_mirror`, `spec_orphan`, `spec_stub`, `forbidden_path`, `pointer_file`, `claude_pointer`, `ratchet`, `cap_raised`, `cap_added`, `limit_raised`, `config_loosened`, `parse_error`, `handoff`, and `preset`.
- Forbidden paths render `FAIL <path>:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore` (`WARN` in warn mode). Outside Git the check is skipped with `INFO forbidden_paths skipped (not a git repository)`.
- Line length emits at most one line per file: `FAIL <path>:<line> line_length <len>/<limit>[ (+<more> more)] → split the line; do not minify` (omit the suffix when only one line is over; `warn` mode uses `WARN` and exits `0`; `off` disables). Ignore entries match directory prefixes with or without a trailing `/` and `*`/`**` globs; unmatched patterns emit `INFO line_length_ignore pattern '<p>' matched no files` only under `--all`.
- A clean pass prints `OK` to stdout; an incremental pass selecting zero files still prints strictly `OK` to stdout and `INFO 0 files checked; use --all in CI` to stderr. Findings print to stderr. In CI (`CI=true` or `GITHUB_ACTIONS=true`), `AGENT_GUARD_ALLOW_RAISE=1` is ignored and emits `INFO ALLOW_RAISE ignored in CI`. Local `.agents/rules.md` or `.agents/init.md` headers behind embedded versions emit `INFO preset <name>@<old> is behind <new>; run agent-guard update`.
- Unsupported code files are measured for size limits without function parsing and summarized as `INFO skipped <N> unsupported files (.go ×<count>, ...)` only when `--all` or `--verbose` is passed; non-code extensions such as `.example`, `.rules`, `.webmanifest`, `.sh`, `.ps1`, `.yml`, `.yaml`, `.json`, `.toml`, `.md`, `.txt`, `.lock`, and `.code-workspace` are excluded from this summary.
- Positive observations append `INFO assumptions <N> → list and confirm each [ASSUMPTION] in your final report`.
- `--json` keeps `{ "passed", "errors", "warnings", "messages" }` unchanged for machine consumers.

## Scaffolded Layout

```text
.
├── README.md
├── AGENTS.md
├── CLAUDE.md
├── agent-guard.toml
├── .gitignore
├── .github/workflows/agent-guard.yml
├── .agents/
│   ├── rules.md
│   ├── handoff.md         # only when enforce_handoff = true
│   ├── skills/.gitkeep + agent-guard/SKILL.md (terse)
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

`init` also appends the default forbidden paths to `.gitignore` without duplicating existing lines and runs `git config core.hooksPath .githooks` when `.git` exists. The generated workflow checks out with `fetch-depth: 0`, downloads the release binary pinned to this version, runs `agent-guard check --all --base origin/${{ github.base_ref }}` on pull requests, and runs `agent-guard check --all` on push.

## CLI Reference

### `agent-guard init [--apps name1,name2] [--force] [--run]`

Writes governance files, hooks, the pinned CI workflow, app directories, a terse skill, `.gitignore` entries, and the initial baseline. `--apps` enables multi-app mode; `--force` overwrites existing scaffold files. `init` embeds canonical rules and `init.md`, caches the latest `agents-exm.zip` release asset under `~/.agent-guard/cache/`, unpacks available templates into `.agents/`, falls back to the embedded `init.md` when offline, and prints a prompt for `.agents/init.md` (or with `--run` launches `opencode`, `claude`, or `codex`). Generated `AGENTS.md` omits spec loading unless `spec_mirror_mode != "off"` and omits handoff content unless `enforce_handoff = true`.

### `agent-guard check [--all] [--base <ref>] [--sync] [--json] [--verbose]`

Runs the size ratchet, line-length policy, tamper protection, and every architecture policy check. Passing text output is `OK`; findings print `FAIL`/`WARN` lines, and assumptions or INFO lines append to stderr. `--verbose` shows the unsupported-file skip summary during incremental runs (also shown with `--all`). `--sync` pulls newer presets first; explicit sync failures fail the check, while automatic sync failures warn and continue offline. `--json` emits unchanged `passed`, `errors`, `warnings`, and `messages`.

### `agent-guard count <paths> [--json]` / `countline`

Measures Markdown, source, and other text files against effective limits and ratchet caps. `countline` is an alias. It exits `0` when every target is readable, even when a budget is `OVER`.

### `agent-guard baseline [--allow-raise]`

Snapshots current over-limit entries as shrink-only caps. Existing `generated` entries are preserved. Lowering caps and adding entries for files already in `HEAD` within their `HEAD` line count are allowed; raising caps, capping files absent from `HEAD`, or adding caps above the `HEAD` line count requires `--allow-raise`.

### `agent-guard update [--dry-run]`

Pulls newer managed preset Markdown files from GitHub. `--dry-run` reports pending changes without writing.

## Configuration

### `agent-guard.toml`

```toml
max_file_lines = 600
max_function_lines = 80
max_markdown_lines = 250
max_line_length = 200
line_length_mode = "error"
forbidden_paths_mode = "error"
enforce_claude_pointer = true
pointer_files = ["CLAUDE.md"]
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

- `max_line_length` (default `200`, `0` disables) applies only to supported source extensions, exempts lines containing `class=`, `className=`, `class:list`, `cva(`, `cn(`, `clsx(`, `twMerge(`, `http://`, `https://`, `data:`, `base64,`, or `d="`, and reports one finding per file with `(+N more)` only when `N > 0`. `line_length_mode` accepts `"error"` (default), `"warn"`, or `"off"`. `line_length_ignore` lists directory prefixes (trailing `/` optional) or `*`/`**` globs matched against paths, plus line substrings/globs.
- `forbidden_paths_mode`: `"warn"` (default), `"error"`, or `"off"`; `init` writes `"error"`. `forbidden_paths_extra` adds patterns and `forbidden_paths_allow` exempts paths. Default list: `.claude/`, `.cursor/`, `.gemini/`, `.junie/`, `.windsurf/`, `.roo/`, `.continue/`, `.agent/`, `.clinerules`, `.cursorrules`, `.windsurfrules`, `.github/copilot-instructions.md`, `AGENT.md`, `.aider*`, plus `GEMINI.md` unless listed in `pointer_files`. `.agent/` never matches `.agents/` or `.agents.exm/`.
- `pointer_files` defaults to `["CLAUDE.md"]`; `enforce_claude_pointer = false` remains a compatibility switch that disables pointer checks.
- `spec_mirror_mode`: `"off"` (default), `"warn"`, or `"error"`; when active, missing mirrors and orphan specs follow the mode, while stubs under 5 non-blank lines always warn.
- `enforce_handoff`: `false` by default; set `true` to require `.agents/handoff.md`.
- Managed preset Markdown starts with `<!-- agent-guard-preset: <name>@<x.y.z> -->` on line 1; local built-in copies behind embedded templates report an update INFO.
- An empty `[[apps]]` list means a single app rooted at `.` with `src/` and `spec/`.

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

All caps are shrink-only. `check` compares `.file-sizes.json` and `agent-guard.toml` against `HEAD` (or `--base <ref>`) and fails with `cap_raised` on raised caps, `cap_added` on caps for files absent from `HEAD`, `limit_raised` on higher `max_*` values (including `max_line_length > 0 → 0`), and `config_loosened` on loosened modes or lists. `AGENT_GUARD_ALLOW_RAISE=1` bypasses threshold raises locally but is ignored in CI; `baseline` refuses raises, absent-file caps, and caps above `HEAD` line counts unless `--allow-raise` is passed.

## Known Limitations

- Anonymous functions and closures (e.g., Laravel route closures) are not measured.
- Certain directories are hardcoded-skipped (`storage`, `bootstrap`, `dist`, `vendor`).
- JSON output rule names may differ from terse text-mode rule IDs.

## Development

```sh
cargo check --all-targets
cargo test
cargo build --release
cargo run -- check --all
```

CI runs the test suite and `agent-guard check --all` (see `.github/workflows/ci.yml`). Keep source files under 600 lines, functions under 80 lines, and Markdown files at most 250 lines. Every primary source file needs a matching `spec/` mirror. Update the mirror when behavior changes.

## Proven Impact (A/B Benchmark)

In controlled A/B evaluations across brownfield and greenfield projects, `agent-guard` consistently enforced **modular file architecture, 1:1 `spec/` documentation, and transparent session handoffs**—while reducing cumulative input tokens by **~8.7%** on existing codebases and cutting greenfield wall-clock time by **46%**.

- **Summary & Trace Analysis**: [BENCHMARK.md](BENCHMARK.md)
- **Full Raw Repos & Session Transcripts**: [LoZHong/agent-guard-b](https://github.com/LoZHong/agent-guard-b)
