# System architecture

`lsm-storage-engine` routes every mutation through an append-only WAL before updating the in-memory `MemTable`, and performs durable `fsync` + atomic rename sequences whenever state moves to immutable SSTables or `MANIFEST`.

## Storage and crash-recovery flow

```
put(k, v) / delete(k)
   |
   +--> WalWriter.append(seq, k, v_opt) [CRC32 framed, sync_all() when sync_writes=true]
   +--> MemTable.put / delete (BTreeMap<Vec<u8>, ValueEntry { seq, value }>)
   |
   +-- when approx_bytes >= memtable_max_bytes:
         1. wal.sync()
         2. write_sstable("sst-XXXXXX.sst" via .tmp -> sync_all -> rename -> dir sync)
         3. increment active_wal_id, save MANIFEST atomically (.tmp -> sync_all -> rename -> dir sync)
         4. open new wal-<new_id>.log, unlink old WAL, dir sync
         5. if L0 count >= l0_compaction_trigger: compact_l0_to_l1()

get(k) lookup order:
   MemTable ---> L0 SSTables (newest first) ---> L1+ SSTables (range check + BloomFilter + sparse index)
```

## Code architecture

| File | Responsibility | Key symbols |
|---|---|---|
| `src/crc32.rs` | IEEE 802.3 CRC32 checksum over WAL, SSTable, and `MANIFEST` payloads | `crc32` |
| `src/types.rs` | Sequence-tagged value entries, engine options, write-amplification stats | `ValueEntry`, `DbConfig`, `DbStats` |
| `src/fs_sync.rs` | Atomic `tmp -> sync_all -> rename -> sync_dir` durability primitive | `write_atomic`, `sync_dir` |
| `src/wal.rs` | Framed WAL append and CRC-checked recovery with torn-tail truncation | `WalWriter`, `recover_wal` |
| `src/memtable.rs` | Ordered `BTreeMap` buffer tracking byte budget and tombstones | `MemTable` |
| `src/bloom.rs` | Double-hashing (FNV-1a + DJB2) bitset Bloom filter | `BloomFilter` |
| `src/sstable/writer.rs` | Sorted SSTable writer emitting data block, 1/16 sparse index, Bloom filter, footer | `write_sstable`, `SstMeta` |
| `src/sstable/reader.rs` | Full-file CRC verifier, Bloom check, binary-search sparse index reader | `SstReader` |
| `src/manifest.rs` | `MNF1` binary metadata store tracking `next_seq`, `next_sst_id`, `active_wal_id`, levels | `Manifest` |
| `src/compaction.rs` | L0-to-L1 overlapping merge, highest-`seq` resolution, bottommost tombstone GC | `compact_l0_to_l1` |
| `src/engine.rs` | Recovery orchestration, `put`/`delete`/`get`/`scan`, flush triggers | `LsmDb` |
| `src/main.rs` | `demo` benchmark and `crash-worker` binary modes | `main` |

## Binary file layouts

- **WAL record**: `[crc32: u32][seq: u64][op: u8 (1=Put, 2=Delete)][klen: u32][vlen: u32][key][val]`. `crc32` covers everything after the checksum field. On reopen, `recover_wal` stops at the first truncated frame or checksum mismatch and truncates the file via `set_len` + `sync_all`.
- **SSTable (`sst-XXXXXX.sst`)**: sequential `[seq: u64][op: u8][klen: u32][vlen: u32][key][val]` entries sorted ascending by `key`, followed by sparse index entries every 16 keys (`[klen: u32][key][offset: u64]`), 1-byte `k` + Bloom bitset, and a 36-byte footer (`[index_offset: u64][bloom_offset: u64][bloom_len: u64][crc32: u32][magic: u64 = "LSMSST01"]`).
- **`MANIFEST`**: `MNF1` magic, `next_seq`, `next_sst_id`, `active_wal_id`, per-level `SstMeta` records, and a trailing `u32` CRC32.

## Crash-safety ordering invariants

During a flush, `write_sstable` commits the new SSTable file before `MANIFEST` is updated, and the old WAL is deleted only after `MANIFEST` is durably renamed and directory-synced. If `SIGKILL` lands before `MANIFEST` updates, reopening replays the intact old WAL into `MemTable` and ignores the unreferenced SSTable; if `SIGKILL` lands after `MANIFEST` updates, the new SSTable is registered and `active_wal_id` points to the fresh WAL, preventing duplicate replay or lost keys.

During `compact_l0_to_l1`, new L1 SSTables (~64 KB chunk target) and the updated `MANIFEST` are durably written before superseded L0/L1 files are unlinked. Tombstones are dropped only when L2 is empty (`bottommost == true`) so older deletions cannot resurrect shadowed values in deeper levels.

## Design choices and known limits

- **Full-file SSTable verification on open**: `SstReader::open` reads the SSTable into memory and checks the whole-file CRC32 before serving lookups. This guarantees corruption detection at the cost of extra read I/O on repeated cold `get` calls when SSTable readers are not cached across queries.
- **L0-to-L1 compaction scope**: `Manifest` initializes 3 level slots (`L0`, `L1`, `L2`), while automatic compaction currently compacts `L0` into `L1` once `L0.len() >= l0_compaction_trigger`.
- **Single-writer `&mut self` API**: `LsmDb` requires exclusive mutable access for writes and flushes, keeping concurrency assumptions explicit in Rust's type system.
