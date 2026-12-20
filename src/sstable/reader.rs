use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::bloom::BloomFilter;
use crate::crc32::crc32;
use crate::sstable::{FOOTER_LEN, SST_MAGIC};
use crate::types::ValueEntry;

pub struct SstReader {
    raw: Vec<u8>,
    index_offset: usize,
    sparse_index: Vec<(Vec<u8>, usize)>,
    bloom: BloomFilter,
}

impl SstReader {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut f = File::open(path).map_err(|e| format!("open {}: {}", path.display(), e))?;
        let len = f.metadata().map_err(|e| e.to_string())?.len() as usize;
        if len < FOOTER_LEN {
            return Err("SSTable shorter than footer".to_string());
        }
        let mut raw = Vec::with_capacity(len);
        f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        f.read_to_end(&mut raw).map_err(|e| e.to_string())?;

        let foot = &raw[len - FOOTER_LEN..];
        let index_offset = u64::from_le_bytes(foot[0..8].try_into().unwrap()) as usize;
        let bloom_offset = u64::from_le_bytes(foot[8..16].try_into().unwrap()) as usize;
        let bloom_len = u64::from_le_bytes(foot[16..24].try_into().unwrap()) as usize;
        let stored_crc = u32::from_le_bytes(foot[24..28].try_into().unwrap());
        let magic = u64::from_le_bytes(foot[28..36].try_into().unwrap());

        if magic != SST_MAGIC {
            return Err("SSTable magic mismatch".to_string());
        }
        if crc32(&raw[..len - FOOTER_LEN]) != stored_crc {
            return Err("SSTable CRC mismatch".to_string());
        }
        if index_offset > bloom_offset || bloom_offset + bloom_len > len - FOOTER_LEN {
            return Err("SSTable corrupted offsets".to_string());
        }

        let mut p = index_offset;
        let idx_count = u32::from_le_bytes(raw[p..p + 4].try_into().unwrap()) as usize;
        p += 4;
        let mut sparse_index = Vec::with_capacity(idx_count);
        for _ in 0..idx_count {
            let klen = u32::from_le_bytes(raw[p..p + 4].try_into().unwrap()) as usize;
            p += 4;
            let key = raw[p..p + klen].to_vec();
            p += klen;
            let off = u64::from_le_bytes(raw[p..p + 8].try_into().unwrap()) as usize;
            p += 8;
            sparse_index.push((key, off));
        }

        let k = raw[bloom_offset];
        let bits = raw[bloom_offset + 1..bloom_offset + bloom_len].to_vec();
        Ok(Self {
            raw,
            index_offset,
            sparse_index,
            bloom: BloomFilter { k, bits },
        })
    }

    pub fn get(&self, key: &[u8]) -> Option<ValueEntry> {
        if !self.bloom.may_contain(key) || self.sparse_index.is_empty() {
            return None;
        }
        let pos = match self.sparse_index.binary_search_by(|(k, _)| k.as_slice().cmp(key)) {
            Ok(i) => i,
            Err(0) => return None,
            Err(i) => i - 1,
        };
        let mut off = self.sparse_index[pos].1;
        while off < self.index_offset {
            let (entry_key, entry_val, next_off) = decode_entry(&self.raw, off);
            match entry_key.cmp(key) {
                std::cmp::Ordering::Equal => return Some(entry_val),
                std::cmp::Ordering::Greater => return None,
                std::cmp::Ordering::Less => off = next_off,
            }
        }
        None
    }

    pub fn iter_all(&self) -> Vec<(Vec<u8>, ValueEntry)> {
        let mut out = Vec::new();
        let mut off = 0usize;
        while off < self.index_offset {
            let (k, v, next_off) = decode_entry(&self.raw, off);
            out.push((k.to_vec(), v));
            off = next_off;
        }
        out
    }
}

fn decode_entry(raw: &[u8], off: usize) -> (&[u8], ValueEntry, usize) {
    let seq = u64::from_le_bytes(raw[off..off + 8].try_into().unwrap());
    let op = raw[off + 8];
    let klen = u32::from_le_bytes(raw[off + 9..off + 13].try_into().unwrap()) as usize;
    let vlen = u32::from_le_bytes(raw[off + 13..off + 17].try_into().unwrap()) as usize;
    let k_start = off + 17;
    let v_start = k_start + klen;
    let end = v_start + vlen;
    let key = &raw[k_start..v_start];
    let value = if op == 1 {
        Some(raw[v_start..end].to_vec())
    } else {
        None
    };
    (key, ValueEntry { seq, value }, end)
}
