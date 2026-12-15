# src/ratchet.rs

## Purpose

Compares scanner measurements with configured limits and shrink-only caps, and builds baselines for `agent-guard baseline`.

## Functions

### `evaluate(config, scan) -> Vec<Violation>`

- **Input Format**: Loaded `Config` and current `ScanResult`.
- **Output Format**: Ordered list of violations; empty when the ratchet passes.
- **Brief Process**:
  - Compare files, functions, and markdown maps separately.
  - Use each limit from `config.limits`.
  - Collect all violations instead of stopping at the first.
- **Helper Functions**: `compare`.

### `compare(violations, scope, current, caps, limit)`

- **Input Format**: Output list, metric scope, current map, cap map, and hard limit.
- **Output Format**: Appends `NEW`, `GREW`, and `STALE` violations.
- **Brief Process**:
  - Report `GREW` when a capped entry exceeds its recorded cap.
  - Report `STALE` when a capped entry is now within the hard limit.
  - Report `NEW` when an uncapped entry exceeds the hard limit.
  - Report `STALE` when a cap has no matching current entry.
- **Helper Functions**: None.

### `baseline_from_scan(scan, generated, limits) -> Config`

- **Input Format**: Current measurements, preserved `generated` entries, and the effective limits.
- **Output Format**: `Config` containing the supplied limits and only over-limit caps.
- **Brief Process**:
  - Keep file entries above `limits.max_file_lines`.
  - Keep function entries above `limits.max_function_lines`.
  - Keep markdown entries above `limits.max_markdown_lines`.
  - Preserve the supplied generated map and limits.
- **Helper Functions**: `over_limit`.

### `over_limit(entries, limit) -> BTreeMap<String, usize>`

- **Input Format**: Measured entries and a hard limit.
- **Output Format**: Entries whose count exceeds the limit.
- **Brief Process**:
  - Filter by `count > limit`.
  - Clone keys and copy counts into a new map.
- **Helper Functions**: None.
