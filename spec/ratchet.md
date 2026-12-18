# src/ratchet.rs

## Purpose

Compares scanner measurements with configured limits and shrink-only caps, detects cap increases between baselines, and builds baselines for `agent-guard baseline`.

## Types

### `CapRaise`

- **Input Format**: A previous and current cap for one file, function, or Markdown key.
- **Output Format**: Serializable raise record plus a terse `ratchet_raise` finding.
- **Brief Process**:
  - Store the metric scope, cap key, previous cap, and current cap.
  - Render `FAIL .file-sizes.json:1 ratchet_raise <new>/<old> → cap raised for <key>; revert or obtain owner approval`.
  - Render a compact `<key> (<old> → <new>)` detail for baseline refusal errors.
- **Helper Functions**: `CapRaise::finding`, `CapRaise::detail`, `CapRaise::refusal_detail`, `scope_name`.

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

### `cap_raises(previous, current) -> Vec<CapRaise>`

- **Input Format**: Previous and current loaded `Config` baselines.
- **Output Format**: One `CapRaise` per existing key whose cap increased.
- **Brief Process**:
  - Compare file, function, and Markdown caps in that order.
  - For keys present in both baselines, report `current > previous`.
  - Ignore lowered, removed, and newly added caps.
- **Helper Functions**: `collect_raises`.

### `collect_raises(raises, scope, previous, current)`

- **Input Format**: Output vector, metric scope, and previous/current cap maps.
- **Output Format**: Appends raised entries for one metric scope.
- **Brief Process**:
  - Iterate the previous map in key order.
  - Skip keys missing from the current map.
  - Push a `CapRaise` when the current cap exceeds the previous cap.
- **Helper Functions**: None.

### `raise_refusal(previous, current) -> Option<String>`

- **Input Format**: Previous and candidate `Config` baselines.
- **Output Format**: `Some` refusal message when any cap would grow, otherwise `None`.
- **Brief Process**:
  - Compute `cap_raises` between the two baselines.
  - Return `None` when no cap increased.
  - Format `refusing to raise <N> cap(s): <key> (<old> → <new>); pass --allow-raise to override`.
- **Helper Functions**: `cap_raises`, `CapRaise::refusal_detail`.

### `scope_name(scope) -> &'static str`

- **Input Format**: Metric `Scope` variant.
- **Output Format**: `file`, `function`, or `markdown`.
- **Brief Process**:
  - Map each scope variant to its human-readable noun.
  - Used by `CapRaise::detail` for structured messages.
- **Helper Functions**: None.
