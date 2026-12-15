# Benchmark: With vs. Without `agent-guard`

Controlled A/B evaluations comparing an AI coding agent with and without `agent-guard` across two real-world workflows:
1. **Brownfield Extension**: Adding analytics charts, budget alerts, and CSV import/export to an existing codebase.
2. **Greenfield Build**: Scaffolding and implementing a full-stack application from scratch.

> *Note: Token figures are estimated from raw session transcripts (~3.7 chars/token) across single runs per scenario and reflect relative trends rather than exact billing.*

---

## 1. Brownfield Extension (Modifying an Existing Repo)

| Metric | Without `agent-guard` | With `agent-guard` | Delta |
| :--- | :---: | :---: | :---: |
| **Wall-Clock Time** | 9m 40s | 9m 13s | **-4.7%** |
| **Agent Steps** | 43 | 45 | +4.7% |
| **Final Context Window** | ~313k tokens | ~288k tokens | **-8.0%** |
| **Cumulative Input Re-reads** | ~9.20M tokens | ~8.40M tokens | **-8.7%** |
| **Generated Output** | ~170k tokens | ~162k tokens | **-4.7%** |
| **Reads / Writes / Edits** | 42r / 4w / 40e | 87r / 27w / 39e | Modular split |

**Why `agent-guard` saved tokens here:**
- **Eliminated Monolith Re-reads**: The unconstrained agent piled 17 edits into a single 36k-char `app.js` (re-read 8 times) and a 48k-char `styles.css` (re-read 4 times). File-size limits forced clean splits (`analytics.js`, `csv.js`, `budget-dialog.js`, `features.css`), making each read small and targeted.
- **Noise Isolation**: Directory rules prevented ingesting a 54k-char unrelated session transcript that polluted all 40+ subsequent steps in the control run.
- **Zero Net Doc Overhead**: Maintaining **15 mirrored specs (`spec/*.md`)** and `.agents/handoff.md` cost ~5–8% of tokens, fully offset by savings from smaller file reads.

---

## 2. Greenfield Build (Scaffolding From Scratch)

| Metric | Without `agent-guard` | With `agent-guard` | Delta |
| :--- | :---: | :---: | :---: |
| **Wall-Clock Time** | 20m 27s | 11m 02s | **-46.1%** |
| **Agent Steps** | 45 | 79 | +75.6% |
| **Final Context Window** | ~197k tokens | ~229k tokens | +16.2% |
| **Cumulative Input Re-reads** | ~5.50M tokens | ~10.60M tokens | **+92.7% (~1.9x)** |
| **Generated Output** | ~164k tokens | ~176k tokens | +7.3% |
| **Reads / Writes / Edits** | 7r / 18w / 11e | 41r / 47w / 16e | 47 vs. 18 files |

**Why cumulative input was higher in greenfield builds:**
- **47 Files vs. 18 Files**: The governed agent generated 17 mirrored `spec/*.md` contracts, 5 test suites, split CSS modules, `.env.example`, and `.agents/handoff.md`. Writing and verifying each file incrementally multiplied step count (79 vs. 45), increasing cumulative context re-reads.
- **Faster Wall-Clock Execution**: Despite more steps, clean module boundaries avoided dead-end debugging loops, finishing **46% faster** overall.

---

## 3. Governance & Verification Behavior

| Dimension | Without `agent-guard` | With `agent-guard` |
| :--- | :--- | :--- |
| **Code Modularity** | Concentrated in large files | Strict module separation (`< 600` lines/file) |
| **Spec & Handoff Traceability** | None | 1:1 `spec/` contracts + structured `handoff.md` |
| **Shell Restriction Handling** | Bypassed denial via subagent to run tests | Respected security boundary; logged unverified checks transparently |

---

## 4. Optimizations Fed Back Into `rules.md`

Based on trace analysis from both scenarios, five refinements were added to `.agents.exm/rules.md`:
1. **Single-Read Startup**: Read `AGENTS.md`, `rules.md`, and `handoff.md` once at session start; never re-read mid-task.
2. **On-Demand Spec Index**: Use `<app>/spec/index.md` (one-line module summaries) so agents only read specs for files they modify.
3. **Phased Greenfield Execution**: Build core code structure first, then batch-generate `spec/*.md` and `handoff.md` at the end instead of per-file read/write loops.
4. **Explicit Shell & Subagent Policy**: Stop immediately on shell permission denial—never spawn subagents to bypass restrictions; record exact verification commands in `handoff.md`.
5. **Ignore Session Transcripts**: Exclude exported session logs (`*session*`, `*without-guard*`) from workspace reads.
