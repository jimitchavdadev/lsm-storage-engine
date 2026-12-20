# lsm-storage-engine

`lsm-storage-engine` is a disk-backed, crash-safe Log-Structured Merge-tree (LSM-tree) key-value store written in Rust using only the standard library. It implements a CRC32-framed Write-Ahead Log (WAL), an ordered MemTable with tombstone deletes, atomic SSTable flushes with sparse key indexes and Bloom filters, an atomic `MANIFEST`, L0-to-L1 compaction, range scans, and a multi-process `SIGKILL` crash test harness.

Read [ARCHITECTURE.md](ARCHITECTURE.md) for the exact WAL, SSTable, and `MANIFEST` binary layouts, crash-recovery ordering, and write-amplification trade-offs.

## Purpose and scope

In-memory key-value stores skip the hardest part of storage engine engineering: keeping acknowledged writes intact across sudden `SIGKILL` or power loss while reclaiming space from overwrites and tombstones. This project puts every byte on disk with explicit checksums, atomic `temp -> fsync -> rename -> dir fsync` barriers, and torn-tail truncation recovery.

It targets single-process embedded key-value workloads with `Put`, `Delete`, `Get`, and half-open `[start, end)` range `Scan` operations. It does not implement multi-reader MVCC snapshots, background compaction threads, or block compression.

## Build and quickstart

Requirements: Rust toolchain (`cargo`, edition 2021).

```bash
cargo test
cargo run --release -- demo --dir /tmp/lsm-demo --keys 2000
```

## CLI reference

| Subcommand | Flags | Description |
|---|---|---|
| `demo` | `--dir <path>`, `--keys <n>` (`2000`) | Writes `n` keys across multiple flushes and compactions and prints throughput, level counts, and write amplification |
| `crash-worker` | `--dir <path>`, `--count <n>`, `--start-idx <idx>` | Writes keys with `sync_writes = true` and flushes `ACK <idx>` lines to stdout (driven by the `SIGKILL` test harness) |

## Verification

Run the durability, compaction, and `SIGKILL` test suite:

```bash
cargo test
```

All 3 integration tests pass in `0.07 s`:

- `test_wal_torn_tail_recovery`: writes 20 keys with `sync_writes = true`, appends 7 corrupt bytes to `wal-000001.log` to simulate a torn write, reopens `LsmDb`, and confirms the WAL truncates back to its exact valid byte length while all 20 keys remain readable.
- `test_flush_compaction_tombstones_and_scan`: writes 120 keys across multiple L0 flushes and L0-to-L1 compactions, overwrites `key:0010`, deletes `key:0020`, reopens from disk, and verifies point lookups and `[key:0009, key:0013)` range scans.
- `test_sigkill_mid_write_and_compaction_survivability`: spawns `crash-worker` with `memtable_max_bytes = 1024` and `l0_compaction_trigger = 3`, sends `SIGKILL` (`Child::kill()`) mid-stream across 3 separate crash cycles (`>100` acknowledged writes spanning multiple flushes and compactions), reopens `LsmDb` after every kill, and verifies 100% survival of every acknowledged key-value pair.

Release `demo` (`2000` keys, `sync_writes = false`, `memtable_max_bytes = 8192`) measured `140,691 ops/s` (`14.22 ms`), ending at `levels = [2, 6, 0]` with `3.60x` write amplification.
