# Benchmark: With vs. Without `agent-guard`

Controlled A/B evaluation comparing an AI coding agent building the exact same feature set (analytics dashboard with charts, budget alerts, and CSV import/export) in two identical repositories—one unconstrained, and one governed by `agent-guard`.

## Summary Metrics

| Metric | Without `agent-guard` | With `agent-guard` | Delta |
| :--- | :---: | :---: | :---: |
| **Wall-Clock Time** | 9m 40s | 9m 13s | **-4.7%** |
| **Agent Steps** | 43 | 45 | +4.7% |
| **Total Conversation Size** | 1.16M chars | 1.07M chars | **-7.8%** |
| **Final Context Window** | ~313k tokens | ~288k tokens | **-8.0%** |
| **Cumulative Input Re-reads** | ~9.20M tokens | ~8.40M tokens | **-8.7%** |
| **Generated Output** | ~170k tokens | ~162k tokens | **-4.7%** |
| **File Reads** | 42 | 87 | Focused small reads |
| **File Edits / New Files** | 40 edits / 4 writes | 39 edits / 27 writes | Modular file layout |

> *Note: Token counts are estimated at ~3.7 characters per token from raw session transcripts (single run; +/- 5–9% variance is within normal model range).*

## Key Findings

### 1. Zero Overhead Despite Full Documentation & Handoffs
Even though the governed run maintained **15 mirrored module specs (`spec/*.md`)** and wrote a structured **session handoff log (`.agents/handoff.md`)**, total token usage and completion time were still **5–9% lower** than the unconstrained run.

### 2. Modular Files Eliminate Expensive Monolith Re-Reads
- **Without `agent-guard`**: The agent piled changes into a single 36,000-character `app.js` (edited 17 times, re-read in full 8 times) and a 48,000-character `styles.css` (re-read 4 times).
- **With `agent-guard`**: File-size limits forced clean separation into focused modules (`analytics.js`, `csv.js`, `budget-dialog.js`, `analytics-view.js`, `features.css`). Read calls increased, but each read pulled a small file rather than an entire monolith.

### 3. Stronger Engineering Hygiene & Traceability
- **Architecture & Spec Sync**: Every new source file shipped with a 1:1 mirrored contract under `spec/`.
- **Session Continuity**: Unverified checks (when shell execution was disabled) were explicitly recorded in `.agents/handoff.md` instead of silently skipped.
- **Noise Isolation**: Strict directory rules prevented the agent from ingesting unrelated session transcripts (`54k` chars wasted in the control run).

## Optimization Takeaways Applied to `rules.md`
From analyzing the trace logs, four refinements were fed back into `.agents.exm/rules.md`:
1. **Single-Read Startup**: Read `AGENTS.md`, `rules.md`, and `handoff.md` once at session start; never re-read them mid-task.
2. **On-Demand Spec Index**: Introduce `<app>/spec/index.md` (one-line summary per module) so agents only open specs for files they actively modify.
3. **Immediate Shell Circuit Breaker**: Stop retrying shell commands on the first permission denial and log pending verification in `handoff.md`.
4. **Ignore Session Dumps**: Exclude exported transcripts and log files from workspace reads.
