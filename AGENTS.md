# AGENTS.md — `lsm-storage-engine`

## Resume Protocol
When opening this repository in a new session:
1. Read `STATE.md` and `PLAN.md` immediately to resume from the exact checkpoint.
2. Check `git status` and `git branch -a`.

## Rules
- **Disk-Backed Durability**: Never fake persistence in memory. WAL, SSTables, and Manifest must live on disk with explicit checksums and `fsync` boundaries.
- **Branching**: Never commit directly to `main`. Implement phases on a feature branch, verify crash tests, then merge into `main`.
- **Self-Contained Isolation**: Keep everything strictly inside this directory; zero shared files with sibling folders.
- **Size Cap**: Keep total directory size strictly under **1 GB** (`du -sh .`).

## Installed Local Skills (`.agents/skills/`)
- `rust-best-practices`
- `write-amplification`
- `clocks-and-time`
- `isolation-anomalies`
- `e2e-testing-patterns`
- `technical-writing`
