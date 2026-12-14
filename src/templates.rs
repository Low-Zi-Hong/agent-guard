/// Pre-commit hook installed by `agent-guard init`.
pub const PRE_COMMIT_HOOK: &str = r#"#!/bin/sh
set -eu

if ! command -v agent-guard >/dev/null 2>&1; then
    echo "agent-guard is not installed; install it before committing." >&2
    exit 1
fi

agent-guard check
"#;

/// Starter rules file installed by `agent-guard init` when missing.
pub const RULES_TEMPLATE: &str = r#"# Repository Size Rules

This repository enforces size budgets with `agent-guard`.

## Commands

- `agent-guard check` validates the working tree against `.file-sizes.json`.
- `agent-guard baseline` records current over-limit files as shrink-only caps.
- `agent-guard init` installs the pre-commit hook and starter configuration.

## Budgets

- Source files: at most 600 non-blank lines.
- Functions and methods: at most 80 lines.
- Markdown files: at most 150 lines.

## Working Agreement

1. Keep new files, functions, and documents within the budgets.
2. Never raise a cap; reduce the code until the cap is no longer needed.
3. Run `agent-guard check` before opening a pull request.
4. Keep comments, documentation, and commit messages in English.
"#;
