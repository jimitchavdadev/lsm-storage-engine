# lsm-storage-engine

A **crash-safe, disk-backed LSM-tree storage engine** built from scratch in **Rust** (inspired by RocksDB / LevelDB).

## Why Rust?
- Explicit binary serialization, little-endian framing, CRC32 checksums, and `File::sync_all()` / directory `fsync` durability guarantees with zero GC pauses.
- Clean ownership of immutable SSTable readers, MemTable snapshots, and atomic Manifest updates.

## Architecture
- **Write-Ahead Log (WAL)**:
  - Framed binary records: `[crc32: u32][seq: u64][op: u8][klen: u32][vlen: u32][key][val]`
  - Optional `sync_on_write` (`fsync`) mode for strict crash durability + torn-tail truncation/recovery on reopen.
- **MemTable & Immutable MemTable**:
  - Ordered in-memory `BTreeMap<Vec<u8>, Entry>` tracking `seq`, `Put`/`Delete` tombstones, and approximate byte size.
- **SSTables on Disk**:
  - Sorted key-value data blocks + sparse index block + **Bloom filter** (bitset with double-hashing `k` probes) + CRC-protected footer with magic number.
  - Written via temp file -> `sync_all()` -> atomic `rename()` -> directory `sync_all()`.
- **Manifest & Leveled Compaction**:
  - Append-only/atomic Manifest tracking active SSTables per level (`L0` overlapping, `L1+` sorted non-overlapping).
  - Multi-way merge compaction resolving overwrites by highest `seq` and garbage-collecting tombstones at the bottommost level.
- **Crash-Safety Verification**:
  - Multi-process `SIGKILL` (`kill -9`) chaos test harness: spawns a real child process writing & compacting batches with `fsync`, sends `SIGKILL` mid-flight repeatedly, reopens the DB, and proves every acknowledged write survives with zero corruption.

## Quickstart
```bash
cargo test
cargo run --release -- demo --dir /tmp/lsm-demo
```

## Git Workflow
- Never commit directly to `main`.
- Implement phases on a feature branch, verify crash-safety `SIGKILL` tests, then merge into `main`.
