# Project State — `lsm-storage-engine`

- **Status**: Phases 1–4 Complete, `SIGKILL` crash-verified, and merged to `main`
- **Active Branch**: `main` (merged from `feat/implementation-phases`)
- **Last Verified Commands**:
  - `cargo test`: 3/3 passed (`test_wal_torn_tail_recovery`, `test_flush_compaction_tombstones_and_scan`, `test_sigkill_mid_write_and_compaction_survivability` across 3 real `SIGKILL` crash cycles)
  - `cargo run --release -- demo --dir /tmp/lsm-demo-run --keys 2000`: `140691 ops/s | levels=[2, 6, 0] | WA=3.60x`
- **Folder Size Cap**: < 1 GB (currently `28M` including `target/`)

## Where We Left Off
Crash-safe disk-backed LSM-tree storage engine (WAL with CRC32 + torn-tail truncation, MemTable, SSTables with sparse index + Bloom filter, atomic Manifest, L0->L1 compaction, range scan, and `SIGKILL` chaos tests) is complete and verified.

## Resume Checklist & Next Ideas
1. Run `cargo test` to run WAL recovery, compaction, and multi-cycle `SIGKILL` crash tests.
2. Next ideas: L1->L2 multi-level compaction, block compression (LZ4/Snappy from scratch), and concurrent readers via `Arc` superversion snapshots.
