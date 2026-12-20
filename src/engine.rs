use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::compaction::compact_l0_to_l1;
use crate::fs_sync::sync_dir;
use crate::manifest::Manifest;
use crate::memtable::MemTable;
use crate::sstable::reader::SstReader;
use crate::sstable::writer::write_sstable;
use crate::types::{DbConfig, DbStats, ValueEntry};
use crate::wal::{recover_wal, WalWriter};

pub struct LsmDb {
    dir: PathBuf,
    cfg: DbConfig,
    manifest: Manifest,
    memtable: MemTable,
    wal: WalWriter,
    pub stats: DbStats,
}

impl LsmDb {
    pub fn open(dir: &Path, cfg: DbConfig) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut manifest = Manifest::load_or_init(dir)?;
        let wal_path = dir.join(format!("wal-{:06}.log", manifest.active_wal_id));
        let (entries, _truncated) = recover_wal(&wal_path)?;

        let mut memtable = MemTable::default();
        let mut max_seq = manifest.next_seq.saturating_sub(1);
        for item in entries {
            if item.entry.seq > max_seq {
                max_seq = item.entry.seq;
            }
            match item.entry.value {
                Some(v) => memtable.put(item.key, item.entry.seq, v),
                None => memtable.delete(item.key, item.entry.seq),
            }
        }
        manifest.next_seq = max_seq + 1;
        let wal = WalWriter::open(wal_path, cfg.sync_writes)?;
        Ok(Self { dir: dir.to_path_buf(), cfg, manifest, memtable, wal, stats: DbStats::default() })
    }

    pub fn put(&mut self, key: &[u8], value: &[u8]) -> Result<u64, String> {
        let seq = self.manifest.next_seq;
        self.manifest.next_seq += 1;
        let wal_bytes = self.wal.append(seq, key, Some(value))?;
        self.stats.wal_bytes_written += wal_bytes;
        self.stats.logical_bytes_written += (key.len() + value.len()) as u64;
        self.memtable.put(key.to_vec(), seq, value.to_vec());

        if self.memtable.approx_bytes() >= self.cfg.memtable_max_bytes {
            self.flush()?;
        }
        Ok(seq)
    }

    pub fn delete(&mut self, key: &[u8]) -> Result<u64, String> {
        let seq = self.manifest.next_seq;
        self.manifest.next_seq += 1;
        let wal_bytes = self.wal.append(seq, key, None)?;
        self.stats.wal_bytes_written += wal_bytes;
        self.stats.logical_bytes_written += key.len() as u64;
        self.memtable.delete(key.to_vec(), seq);

        if self.memtable.approx_bytes() >= self.cfg.memtable_max_bytes {
            self.flush()?;
        }
        Ok(seq)
    }

    pub fn flush(&mut self) -> Result<(), String> {
        if self.memtable.is_empty() {
            return Ok(());
        }
        self.wal.sync()?;
        let sorted = self.memtable.take_sorted();
        let sst_id = self.manifest.next_sst_id;
        self.manifest.next_sst_id += 1;
        let old_wal_id = self.manifest.active_wal_id;
        self.manifest.active_wal_id += 1;

        let meta = write_sstable(&self.dir, sst_id, 0, &sorted, self.cfg.bloom_bits_per_key)?;
        self.stats.sst_bytes_written += meta.size_bytes;
        self.stats.flushes += 1;
        self.manifest.levels[0].push(meta);
        self.manifest.save(&self.dir)?;

        let new_wal = self.dir.join(format!("wal-{:06}.log", self.manifest.active_wal_id));
        self.wal = WalWriter::open(new_wal, self.cfg.sync_writes)?;
        let _ = fs::remove_file(self.dir.join(format!("wal-{:06}.log", old_wal_id)));
        let _ = sync_dir(&self.dir);

        compact_l0_to_l1(&self.dir, &mut self.manifest, &self.cfg, &mut self.stats)?;
        Ok(())
    }

    pub fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, String> {
        if let Some(entry) = self.memtable.get(key) {
            return Ok(entry.value.clone());
        }
        for meta in self.manifest.levels[0].iter().rev() {
            if key >= meta.min_key.as_slice() && key <= meta.max_key.as_slice() {
                let reader = SstReader::open(&self.dir.join(&meta.file_name))?;
                if let Some(entry) = reader.get(key) {
                    return Ok(entry.value);
                }
            }
        }
        for lvl in &self.manifest.levels[1..] {
            for meta in lvl {
                if key >= meta.min_key.as_slice() && key <= meta.max_key.as_slice() {
                    let reader = SstReader::open(&self.dir.join(&meta.file_name))?;
                    if let Some(entry) = reader.get(key) {
                        return Ok(entry.value);
                    }
                }
            }
        }
        Ok(None)
    }

    pub fn scan(&self, start: &[u8], end_exclusive: &[u8]) -> Result<Vec<(Vec<u8>, Vec<u8>)>, String> {
        let mut best: BTreeMap<Vec<u8>, ValueEntry> = BTreeMap::new();
        let mut consider = |k: Vec<u8>, v: ValueEntry| {
            if k.as_slice() >= start && k.as_slice() < end_exclusive {
                match best.get(&k) {
                    Some(cur) if cur.seq >= v.seq => {}
                    _ => {
                        best.insert(k, v);
                    }
                }
            }
        };

        for lvl in &self.manifest.levels {
            for meta in lvl {
                if meta.max_key.as_slice() < start || meta.min_key.as_slice() >= end_exclusive {
                    continue;
                }
                for (k, v) in SstReader::open(&self.dir.join(&meta.file_name))?.iter_all() {
                    consider(k, v);
                }
            }
        }
        for (k, v) in self.memtable.iter() {
            consider(k.clone(), v.clone());
        }
        Ok(best.into_iter().filter_map(|(k, v)| v.value.map(|val| (k, val))).collect())
    }

    pub fn level_counts(&self) -> Vec<usize> {
        self.manifest.levels.iter().map(|l| l.len()).collect()
    }
}
