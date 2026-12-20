# Implementation Plan — `lsm-storage-engine`

## Phase 1: Scaffold, Docs & Skills
- [x] Initialize standalone git repo and GitHub remote
- [x] Install project-local skills from `skills.sh` (including `e2e-testing-patterns`)
- [x] Write `README.md`, `PLAN.md`, `STATE.md`, `AGENTS.md`

## Phase 2: WAL, MemTable & Checksum Framing
- [x] IEEE CRC32 (`src/crc32.rs`) + framed binary WAL writer/reader (`src/wal.rs`)
- [x] Torn-write recovery truncating corrupted/partial tail frames on reopen
- [x] Ordered MemTable (`Put` / `Delete` tombstones, sequence numbers, byte budget, `src/memtable.rs`)

## Phase 3: SSTables, Bloom Filters, Manifest & Compaction
- [x] SSTable writer & reader (data blocks, sparse key index, double-hash Bloom filter, CRC footer, atomic `tmp -> fsync -> rename -> dir fsync`, `src/sstable/`)
- [x] Atomic Manifest (`src/manifest.rs`) + L0->L1 compaction with multi-version dedup & bottommost tombstone GC (`src/compaction.rs`)
- [x] Merged range scan across MemTable + L0 + L1+ (`src/engine.rs`)

## Phase 4: SIGKILL Crash-Safety Harness & Benchmarks
- [x] Real child-process `SIGKILL` (`kill -9`) mid-write & mid-compaction chaos tests (`tests/lsm_tests.rs`)
- [x] Throughput & write-amplification CLI benchmark (`src/main.rs`)
