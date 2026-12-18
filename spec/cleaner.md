# src/cleaner.rs

## Purpose

Provides syntax-aware source line cleaning shared by the scanner. It removes comments and quoted content while preserving braces, keywords, indentation, and Python multiline docstring state so function detection stays accurate.

## Functions

### `clean_lines(lines, extension) -> Vec<String>`

- **Input Format**: Raw source lines and the lowercase source extension.
- **Output Format**: Cleaned lines with comments removed and quoted or regex content replaced while structural characters remain.
- **Brief Process**:
  - Enable JS-like regex literals for `js`, `jsx`, `mjs`, `cjs`, `ts`, `tsx`, `mts`, and `astro`; Rust lifetimes for `rs`; Python triple quotes for `py`.
  - Enable slash comments for every extension except Python so `//` remains floor division.
  - Create one stateful `Cleaner` reused across all lines.
  - Map every raw line through `Cleaner::clean_line` and return the collected lines.
- **Helper Functions**: `Cleaner::clean_line`.

### `Cleaner::clean_line(line) -> String`

- **Input Format**: One raw source line plus accumulated block-comment, quote, triple-quote, and regex state.
- **Output Format**: Cleaned line for brace, keyword, indentation, and line-span analysis.
- **Brief Process**:
  - Continue active block comments, Python triple-quoted strings, regular quotes, and regex literals before normal character scanning.
  - Strip Python `"""` and `'''` multiline string content while preserving whitespace so docstrings neither hide functions nor break indentation checks.
  - Remove `//` and `/*` comments when slash comments are enabled, remove `#` comments outside Rust attributes, and keep `#![`/`#[` markers.
  - Replace closed strings and regex literals with `""`, handling escapes, JS regex character classes, and Rust char-literal versus lifetime detection.
  - Reset an unterminated JS regex at end of line while retaining multi-line comment and quote state.
- **Helper Functions**: `normal_step`, `starts_triple_quote`, `single_quote_step`, `block_comment_step`, `quote_step`, `triple_step`, `regex_step`, `finish_word`, `is_regex_operator`, `is_char_literal`.

## Behavior Notes

- Triple-quote state tracks the opening quote character independently, so mixed double and single quotes inside `"""` or `'''` blocks are ignored as content.
- Lines inside a triple-quoted docstring emit only whitespace characters; the scanner treats those lines as blank when computing Python body indentation.
- Mixed comments (`#`, `//`) inside triple-quoted content are stripped as string content rather than starting comments.
