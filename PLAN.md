# Implementation Plan — `lsm-storage-engine`

## Phase 1: Scaffold, Docs & Skills
- [x] Initialize standalone git repo and GitHub remote
- [x] Install project-local skills from `skills.sh`
- [x] Write `README.md`, `PLAN.md`, `STATE.md`, `AGENTS.md`

## Phase 2: WAL, MemTable & Checksum Framing
- [ ] CRC32 implementation (IEEE polynomial) + framed binary WAL writer/reader
- [ ] Torn-write recovery (stop cleanly at corrupted/partial tail record on reopen)
- [ ] Ordered MemTable (`Put` / `Delete` tombstones, sequence numbers, byte budget)

## Phase 3: SSTables, Bloom Filters, Manifest & Compaction
- [ ] SSTable writer & reader (data blocks, sparse key index, Bloom filter, footer CRC & magic)
- [ ] Atomic Manifest (`temp -> fsync -> rename -> dir fsync`) + L0/L1+ leveled compaction with k-way merge iterator & tombstone GC
- [ ] Range scan iterator across MemTable + L0 + L1+

## Phase 4: SIGKILL Crash-Safety Harness & Benchmarks
- [ ] Real child-process `SIGKILL` mid-write & mid-compaction chaos tests verifying 100% survival of acknowledged writes
- [ ] Write/read/compaction throughput & write-amplification benchmark
