# src/ratchet.rs

## Purpose

Compares scanner measurements with configured limits and shrink-only caps, builds baselines, and formats failure reports.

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

### `baseline_from_scan(scan, generated) -> Config`

- **Input Format**: Current measurements and preserved generated map.
- **Output Format**: `Config` containing default limits and only over-limit caps.
- **Brief Process**:
  - Use `Limits::default`.
  - Keep file entries above `maxFileLines`.
  - Keep function entries above `maxFunctionLines`.
  - Keep markdown entries above `maxMarkdownLines`.
  - Preserve the supplied generated map.
- **Helper Functions**: `over_limit`.

### `over_limit(entries, limit) -> BTreeMap<String, usize>`

- **Input Format**: Metric map and hard limit.
- **Output Format**: New map containing only entries strictly above the limit.
- **Brief Process**:
  - Iterate the map.
  - Filter counts greater than the limit.
  - Clone keys and counts into a new map.
- **Helper Functions**: None.

### `format_violations(violations) -> String`

- **Input Format**: Slice of violations.
- **Output Format**: Multi-line report for stderr.
- **Brief Process**:
  - Print the violation count.
  - Render each violation through `Violation::message`.
  - Append guidance about fixing code versus recording legacy debt.
- **Helper Functions**: `Violation::message`.
