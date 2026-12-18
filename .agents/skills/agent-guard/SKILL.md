---
name: agent-guard
description: Inspect file and function size budgets, validate repository architecture guards, and synchronize managed preset Markdown files with agent-guard.
---

# agent-guard

Use this skill when you need to measure repository size budgets or validate architecture guards before finishing a task.

## Commands

### Count lines and functions

```sh
agent-guard count <paths> --json
agent-guard countline <paths> --json
```

- `count` and `countline` are aliases.
- Accepts one or more files or directories.
- Markdown reports total lines against `max_markdown_lines` or its ratchet cap.
- Source files report non-blank lines against `max_file_lines` or their ratchet cap, plus every detected function against `max_function_lines` or its ratchet cap.
- Other text files report total and non-blank lines.
- `--json` prints one structured object with `limits`, `files`, and `errors`.
- Exit code `0` means every target was readable, even when a budget is `OVER`.
- Use `count` only for targeted inspection; `check` is the completion gate.

### Validate architecture guards

```sh
agent-guard check
agent-guard check --all
agent-guard check --json
```

- `check` is the default command; it scans git-changed and untracked files, falling back to a full scan outside Git.
- `--all` scans the entire repository.
- Passing text output is exactly `OK`; failures print one line per issue with a fix hint.
- `--json` prints `{ "passed": bool, "errors": [...], "warnings": [...], "messages": [...] }`.
- Exit code `1` when `errors` is non-empty, `0` otherwise.
- `--sync` pulls newer managed presets before checking.

### Refresh the ratchet baseline

```sh
agent-guard baseline
```

- Snapshots current over-limit entries as shrink-only caps in `.file-sizes.json`.
- Use only for intentional legacy debt; never raise an existing cap.

### Pull managed presets

```sh
agent-guard update
agent-guard update --dry-run
```

- Replaces missing, invalid, or older local preset Markdown files from GitHub.
- `--dry-run` reports pending changes without writing.
- Presets are configured under `[presets]` in `agent-guard.toml`.

## Workflow

1. Run `agent-guard check` once before finishing (do not run `count` after every edit); use `--all` for a full scan.
2. Fix every reported issue; never minify or collapse lines (including CSS/HTML) to satisfy limits. CSS, HTML, and static assets are excluded from line caps.
3. Use `agent-guard baseline` only for intentional legacy debt; never raise caps.
4. If terminal execution is disabled, report that checks were not run; never claim they passed.
5. Parse `--json` output directly when machine-readable findings are needed.
