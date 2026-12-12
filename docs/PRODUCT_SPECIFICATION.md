# SSD Guardian — Product Specification

## Mission

Identify, monitor, and safely reduce unnecessary SSD write activity on Windows without compromising data integrity, system stability, or developer workflows.

## Core Principles

1. **Offline-first & private**: Zero cloud accounts, zero telemetry, all analytics stored locally in SQLite.
2. **Honest telemetry**: Never fabricate SMART health, host writes, or NAND writes. Clearly separate `DirectlyMeasured`, `Correlated`, `Estimated`, and `Unavailable`.
3. **Low overhead**: Bounded in-memory ring buffers, batched SQLite WAL writes, no continuous high-frequency polling.
4. **Reversible & safe optimization**: Dry-run mode by default, explicit preconditions, rollback records, and confirmation dialogs for risky actions. Never touch active caches, project files, or Windows system directories without explicit justification and authorization.

## Target User Questions (Overview)

1. **How is my SSD doing?** — Health percentage (when supported), temperature, host writes, and clear status badge.
2. **What is writing to it?** — Real-time/24h top write-generating applications with workload classification.
3. **What can SSD Guardian safely improve?** — Actionable, explainable, reversible optimizations with estimated write savings.

## Visual Design Language (Google Stitch)

- **Canvas**: `#0C0F14`
- **Elevated Surface**: `#151A22`, Secondary Surface: `#1B222C`, High Surface: `#232B38`
- **Borders**: `#262E3B` (1px hairline)
- **Primary Accent**: `#FFE547` (on-primary `#141200`)
- **Secondary Accent**: `#8A9A8F`
- **Semantic**: Success `#34A876`, Warning `#E5A93B`, Error `#D9635B`
- **Typography**: Inter / Segoe UI Variable for UI, JetBrains Mono / Cascadia Mono for telemetry & hex identifiers, `tabular-nums` for metrics.
- **Shell**: 240px left navigation sidebar + 60px top utility bar + fluid content area.
