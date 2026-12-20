use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::crc32::crc32;
use crate::types::ValueEntry;

#[derive(Debug)]
pub struct WalEntry {
    pub key: Vec<u8>,
    pub entry: ValueEntry,
}

pub struct WalWriter {
    pub path: PathBuf,
    file: File,
    sync_on_write: bool,
}

impl WalWriter {
    pub fn open(path: PathBuf, sync_on_write: bool) -> Result<Self, String> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| format!("open WAL {}: {}", path.display(), e))?;
        Ok(Self { path, file, sync_on_write })
    }

    pub fn append(&mut self, seq: u64, key: &[u8], value: Option<&[u8]>) -> Result<u64, String> {
        let op: u8 = if value.is_some() { 1 } else { 2 };
        let val_bytes = value.unwrap_or(&[]);
        let mut payload = Vec::with_capacity(17 + key.len() + val_bytes.len());
        payload.extend_from_slice(&seq.to_le_bytes());
        payload.push(op);
        payload.extend_from_slice(&(key.len() as u32).to_le_bytes());
        payload.extend_from_slice(&(val_bytes.len() as u32).to_le_bytes());
        payload.extend_from_slice(key);
        payload.extend_from_slice(val_bytes);

        let checksum = crc32(&payload);
        let mut frame = Vec::with_capacity(4 + payload.len());
        frame.extend_from_slice(&checksum.to_le_bytes());
        frame.extend_from_slice(&payload);

        self.file.write_all(&frame).map_err(|e| e.to_string())?;
        if self.sync_on_write {
            self.file.sync_all().map_err(|e| e.to_string())?;
        }
        Ok(frame.len() as u64)
    }

    pub fn sync(&self) -> Result<(), String> {
        self.file.sync_all().map_err(|e| e.to_string())
    }
}

pub fn recover_wal(path: &Path) -> Result<(Vec<WalEntry>, usize), String> {
    if !path.exists() {
        return Ok((Vec::new(), 0));
    }
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    file.read_to_end(&mut raw).map_err(|e| e.to_string())?;

    let mut offset = 0usize;
    let mut recovered = Vec::new();

    while offset + 21 <= raw.len() {
        let stored_crc = u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
        let seq = u64::from_le_bytes(raw[offset + 4..offset + 12].try_into().unwrap());
        let op = raw[offset + 12];
        let klen = u32::from_le_bytes(raw[offset + 13..offset + 17].try_into().unwrap()) as usize;
        let vlen = u32::from_le_bytes(raw[offset + 17..offset + 21].try_into().unwrap()) as usize;

        let Some(record_end) = offset.checked_add(21).and_then(|x| x.checked_add(klen)).and_then(|x| x.checked_add(vlen)) else {
            break;
        };
        if record_end > raw.len() {
            break; // torn write tail
        }
        let actual_crc = crc32(&raw[offset + 4..record_end]);
        if actual_crc != stored_crc {
            break; // corrupted tail
        }

        let key = raw[offset + 21..offset + 21 + klen].to_vec();
        let value = match op {
            1 => Some(raw[offset + 21 + klen..record_end].to_vec()),
            2 => None,
            _ => break,
        };
        recovered.push(WalEntry { key, entry: ValueEntry { seq, value } });
        offset = record_end;
    }

    let truncated_bytes = raw.len().saturating_sub(offset);
    if truncated_bytes > 0 {
        let f = OpenOptions::new().write(true).open(path).map_err(|e| e.to_string())?;
        f.set_len(offset as u64).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    let _ = fs::metadata(path);
    Ok((recovered, truncated_bytes))
}
