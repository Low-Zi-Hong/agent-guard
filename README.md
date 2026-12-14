# agent-guard

`agent-guard` is a standalone, cross-platform Rust CLI that keeps repository size budgets from regressing. It enforces three ratchets:

| Scope | Default limit | Measurement |
| --- | --- | --- |
| Source files | 600 lines | Non-blank lines in `.rs`, `.php`, `.ts`, `.tsx`, `.js`, `.jsx`, `.astro`, and `.py` |
| Functions / methods | 80 lines | Brace tracking for C-like/Rust/PHP/JS/TS/Astro, indentation for Python |
| Markdown | 150 lines | Total lines in every `.md` file |

The checker walks the repository with `.gitignore` support, ignores common vendored directories, and compares current sizes with a committed `.file-sizes.json` baseline.

## Installation

Build from source:

```sh
cargo build --release
```

Install the binary on your `PATH`:

```sh
cargo install --path .
```

Prebuilt release artifacts are published for `v*` tags:

- `agent-guard-windows-x86_64.exe`
- `agent-guard-linux-x86_64` (static `x86_64-unknown-linux-musl` build)

## Commands

Running `agent-guard` without a subcommand is the same as `agent-guard check`.

### `agent-guard init`

Set up the repository:

- Creates `.githooks/pre-commit`, which runs `agent-guard check`.
- Runs `git config core.hooksPath .githooks` when inside a Git repository.
- Creates `.agents/rules.md` when it does not exist.
- Creates `.file-sizes.json` when it does not exist.

Existing files are left unchanged.

### `agent-guard check`

Scan the workspace and compare it with `.file-sizes.json`. The command fails with exit code `1` when it finds:

- A new or unlisted source file above 600 non-blank lines.
- A new or unlisted function or method above 80 lines.
- A new or unlisted markdown file above 150 lines.
- A grandfathered cap whose current size exceeds the recorded cap.
- A stale cap whose file/function was removed or is now within the default limit.

Successful checks print `agent-guard check passed.` and exit `0`.

### `agent-guard baseline`

Snapshot current over-limit entries as shrink-only caps. Existing `generated` entries are preserved. After fixing code, rerun the command to prune resolved caps.

Use the baseline only for intentional legacy debt. New code must stay within the default limits.

## Configuration

`agent-guard` reads `.file-sizes.json`:

```json
{
  "limits": {
    "maxFileLines": 600,
    "maxFunctionLines": 80,
    "maxMarkdownLines": 150
  },
  "caps": {
    "files": {},
    "functions": {},
    "markdown": {}
  },
  "generated": {}
}
```

- `caps.files`: relative paths allowed to exceed `maxFileLines`.
- `caps.functions`: `relative/path.rs::name@line` entries allowed to exceed `maxFunctionLines`.
- `caps.markdown`: markdown paths allowed to exceed `maxMarkdownLines`.
- `generated`: paths excluded from scanning entirely.

All caps are shrink-only. A cap that is no longer necessary must be removed.

## Development

```sh
cargo check
cargo test
cargo run -- baseline
cargo run -- check
```

Keep source files under 600 lines, functions under 80 lines, and markdown files under 150 lines. Update the matching spec in `docs/specs/` when behavior changes.
