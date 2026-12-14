# src/templates.rs

## Purpose

Stores English templates written by `agent-guard init`.

## Constants

### `PRE_COMMIT_HOOK`

- **Input Format**: Compile-time string constant.
- **Output Format**: POSIX shell hook content.
- **Brief Process**:
  - Use `set -eu` for fail-fast behavior.
  - Verify `agent-guard` is available on `PATH`.
  - Run `agent-guard check` before every commit.
- **Helper Functions**: None.

### `RULES_TEMPLATE`

- **Input Format**: Compile-time string constant.
- **Output Format**: Starter `.agents/rules.md` content.
- **Brief Process**:
  - Summarize the three size budgets.
  - Document the three CLI commands.
  - State that caps are shrink-only and English is required.
- **Helper Functions**: None.
