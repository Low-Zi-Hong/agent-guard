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

### Validate architecture guards

```sh
agent-guard check --json
```

- `check` is the default command.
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

1. Run `agent-guard count <paths> --json` after editing files.
2. Fix every `OVER` entry or record intentional debt with `agent-guard baseline`.
3. Run `agent-guard check --json` before finishing.
4. Parse `errors` and `warnings` directly; do not scrape terminal text.
