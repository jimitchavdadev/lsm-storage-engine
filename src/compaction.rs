use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::manifest::Manifest;
use crate::sstable::reader::SstReader;
use crate::sstable::writer::{write_sstable, SstMeta};
use crate::types::{DbConfig, DbStats, ValueEntry};

pub fn compact_l0_to_l1(
    dir: &Path,
    manifest: &mut Manifest,
    cfg: &DbConfig,
    stats: &mut DbStats,
) -> Result<bool, String> {
    if manifest.levels[0].len() < cfg.l0_compaction_trigger {
        return Ok(false);
    }

    let l0_tables = manifest.levels[0].clone();
    let mut min_k = l0_tables[0].min_key.clone();
    let mut max_k = l0_tables[0].max_key.clone();
    for t in &l0_tables[1..] {
        if t.min_key < min_k {
            min_k = t.min_key.clone();
        }
        if t.max_key > max_k {
            max_k = t.max_key.clone();
        }
    }

    let mut overlapping_l1 = Vec::new();
    let mut kept_l1 = Vec::new();
    for t in &manifest.levels[1] {
        if t.max_key >= min_k && t.min_key <= max_k {
            overlapping_l1.push(t.clone());
        } else {
            kept_l1.push(t.clone());
        }
    }

    let mut merged: BTreeMap<Vec<u8>, ValueEntry> = BTreeMap::new();
    let mut inputs: Vec<SstMeta> = Vec::with_capacity(l0_tables.len() + overlapping_l1.len());
    inputs.extend(l0_tables);
    inputs.extend(overlapping_l1);

    for meta in &inputs {
        let reader = SstReader::open(&dir.join(&meta.file_name))?;
        for (k, v) in reader.iter_all() {
            match merged.get(&k) {
                Some(existing) if existing.seq >= v.seq => {}
                _ => {
                    merged.insert(k, v);
                }
            }
        }
    }

    let bottommost = manifest.levels.get(2).map_or(true, |l2| l2.is_empty());
    let final_entries: Vec<(Vec<u8>, ValueEntry)> = merged
        .into_iter()
        .filter(|(_, v)| !(bottommost && v.value.is_none()))
        .collect();

    if !final_entries.is_empty() {
        // Chunk compacted L1 output into ~64KB SSTables so L1 remains range-partitioned
        let mut idx = 0usize;
        let mut chunk_bytes = 0usize;
        let mut chunk_start = 0usize;
        while idx < final_entries.len() {
            chunk_bytes += final_entries[idx].0.len()
                + final_entries[idx].1.value.as_ref().map_or(0, |v| v.len())
                + 17;
            idx += 1;
            if chunk_bytes >= 64 * 1024 || idx == final_entries.len() {
                let sst_id = manifest.next_sst_id;
                manifest.next_sst_id += 1;
                let meta = write_sstable(
                    dir,
                    sst_id,
                    1,
                    &final_entries[chunk_start..idx],
                    cfg.bloom_bits_per_key,
                )?;
                stats.sst_bytes_written += meta.size_bytes;
                kept_l1.push(meta);
                chunk_bytes = 0;
                chunk_start = idx;
            }
        }
    }

    kept_l1.sort_by(|a, b| a.min_key.cmp(&b.min_key));
    manifest.levels[0].clear();
    manifest.levels[1] = kept_l1;
    manifest.save(dir)?;
    stats.compactions += 1;

    for old in inputs {
        let _ = fs::remove_file(dir.join(&old.file_name));
    }
    Ok(true)
}
