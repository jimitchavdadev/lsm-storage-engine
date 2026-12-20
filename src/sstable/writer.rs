use std::path::Path;

use crate::bloom::BloomFilter;
use crate::crc32::crc32;
use crate::fs_sync::write_atomic;
use crate::sstable::SST_MAGIC;
use crate::types::ValueEntry;

#[derive(Debug, Clone)]
pub struct SstMeta {
    pub id: u64,
    pub level: usize,
    pub file_name: String,
    pub min_key: Vec<u8>,
    pub max_key: Vec<u8>,
    pub size_bytes: u64,
    pub entry_count: u64,
}

pub fn write_sstable(
    dir: &Path,
    id: u64,
    level: usize,
    entries: &[(Vec<u8>, ValueEntry)],
    bloom_bits_per_key: usize,
) -> Result<SstMeta, String> {
    if entries.is_empty() {
        return Err("cannot write empty SSTable".to_string());
    }

    let mut buf = Vec::new();
    let mut sparse_index: Vec<(Vec<u8>, u64)> = Vec::new();
    let mut key_refs: Vec<&[u8]> = Vec::with_capacity(entries.len());

    for (idx, (key, val)) in entries.iter().enumerate() {
        if idx % 16 == 0 {
            sparse_index.push((key.clone(), buf.len() as u64));
        }
        key_refs.push(key.as_slice());

        buf.extend_from_slice(&val.seq.to_le_bytes());
        match &val.value {
            Some(v) => {
                buf.push(1);
                buf.extend_from_slice(&(key.len() as u32).to_le_bytes());
                buf.extend_from_slice(&(v.len() as u32).to_le_bytes());
                buf.extend_from_slice(key);
                buf.extend_from_slice(v);
            }
            None => {
                buf.push(2);
                buf.extend_from_slice(&(key.len() as u32).to_le_bytes());
                buf.extend_from_slice(&0u32.to_le_bytes());
                buf.extend_from_slice(key);
            }
        }
    }

    let index_offset = buf.len() as u64;
    buf.extend_from_slice(&(sparse_index.len() as u32).to_le_bytes());
    for (k, off) in &sparse_index {
        buf.extend_from_slice(&(k.len() as u32).to_le_bytes());
        buf.extend_from_slice(k);
        buf.extend_from_slice(&off.to_le_bytes());
    }

    let bloom = BloomFilter::build(&key_refs, bloom_bits_per_key);
    let bloom_offset = buf.len() as u64;
    buf.push(bloom.k);
    buf.extend_from_slice(&bloom.bits);
    let bloom_len = (1 + bloom.bits.len()) as u64;

    let payload_crc = crc32(&buf);
    buf.extend_from_slice(&index_offset.to_le_bytes());
    buf.extend_from_slice(&bloom_offset.to_le_bytes());
    buf.extend_from_slice(&bloom_len.to_le_bytes());
    buf.extend_from_slice(&payload_crc.to_le_bytes());
    buf.extend_from_slice(&SST_MAGIC.to_le_bytes());

    let file_name = format!("sst-{:06}.sst", id);
    write_atomic(dir, &file_name, &buf)?;

    Ok(SstMeta {
        id,
        level,
        file_name,
        min_key: entries.first().unwrap().0.clone(),
        max_key: entries.last().unwrap().0.clone(),
        size_bytes: buf.len() as u64,
        entry_count: entries.len() as u64,
    })
}
