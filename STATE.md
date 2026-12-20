# Project State — `lsm-storage-engine`

- **Status**: Phase 1 Complete (Scaffold, docs, skills on `main`; ready to branch for Phase 2–4)
- **Active Branch**: `main`
- **Last Verified Command**: `npx skills add` audit checks passed
- **Folder Size Cap**: < 1 GB (currently < 1 MB)

## Where We Left Off
Project scaffold, documentation, and local skills (`rust-best-practices`, `write-amplification`, `clocks-and-time`, `isolation-anomalies`) are ready. Next step is branching from `main` to implement the WAL, MemTable, SSTables + Bloom filters, atomic Manifest + compaction, and `SIGKILL` crash-safety verification.

## Resume Checklist
1. Read `PLAN.md` and check current git branch (`git status && git branch -a`).
2. Run `cargo test` (includes subprocess `SIGKILL` crash tests).
3. Inspect `.agents/skills/` for write-amplification and durability guidelines.
