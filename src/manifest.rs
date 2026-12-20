use std::fs;
use std::path::Path;

use crate::crc32::crc32;
use crate::fs_sync::write_atomic;
use crate::sstable::writer::SstMeta;

const MANIFEST_MAGIC: &[u8; 4] = b"MNF1";

#[derive(Debug, Clone)]
pub struct Manifest {
    pub next_seq: u64,
    pub next_sst_id: u64,
    pub active_wal_id: u64,
    pub levels: Vec<Vec<SstMeta>>,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            next_seq: 1,
            next_sst_id: 1,
            active_wal_id: 1,
            levels: vec![Vec::new(), Vec::new(), Vec::new()],
        }
    }
}

impl Manifest {
    pub fn load_or_init(dir: &Path) -> Result<Self, String> {
        let p = dir.join("MANIFEST");
        if !p.exists() {
            let m = Self::default();
            m.save(dir)?;
            return Ok(m);
        }
        let raw = fs::read(&p).map_err(|e| e.to_string())?;
        if raw.len() < 32 || &raw[0..4] != MANIFEST_MAGIC {
            return Err("corrupted MANIFEST header".to_string());
        }
        let stored_crc = u32::from_le_bytes(raw[raw.len() - 4..].try_into().unwrap());
        if crc32(&raw[..raw.len() - 4]) != stored_crc {
            return Err("MANIFEST checksum mismatch".to_string());
        }
        let mut off = 4usize;
        let next_seq = read_u64(&raw, &mut off);
        let next_sst_id = read_u64(&raw, &mut off);
        let active_wal_id = read_u64(&raw, &mut off);
        let n_levels = read_u32(&raw, &mut off) as usize;
        let mut levels = Vec::with_capacity(n_levels.max(3));
        for _ in 0..n_levels {
            let cnt = read_u32(&raw, &mut off) as usize;
            let mut lvl = Vec::with_capacity(cnt);
            for _ in 0..cnt {
                let id = read_u64(&raw, &mut off);
                let level = read_u32(&raw, &mut off) as usize;
                let file_name = String::from_utf8_lossy(&read_bytes(&raw, &mut off)).into_owned();
                let min_key = read_bytes(&raw, &mut off);
                let max_key = read_bytes(&raw, &mut off);
                let size_bytes = read_u64(&raw, &mut off);
                let entry_count = read_u64(&raw, &mut off);
                lvl.push(SstMeta { id, level, file_name, min_key, max_key, size_bytes, entry_count });
            }
            levels.push(lvl);
        }
        while levels.len() < 3 {
            levels.push(Vec::new());
        }
        Ok(Self { next_seq, next_sst_id, active_wal_id, levels })
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let mut buf = Vec::new();
        buf.extend_from_slice(MANIFEST_MAGIC);
        buf.extend_from_slice(&self.next_seq.to_le_bytes());
        buf.extend_from_slice(&self.next_sst_id.to_le_bytes());
        buf.extend_from_slice(&self.active_wal_id.to_le_bytes());
        buf.extend_from_slice(&(self.levels.len() as u32).to_le_bytes());
        for lvl in &self.levels {
            buf.extend_from_slice(&(lvl.len() as u32).to_le_bytes());
            for s in lvl {
                buf.extend_from_slice(&s.id.to_le_bytes());
                buf.extend_from_slice(&(s.level as u32).to_le_bytes());
                write_bytes(&mut buf, s.file_name.as_bytes());
                write_bytes(&mut buf, &s.min_key);
                write_bytes(&mut buf, &s.max_key);
                buf.extend_from_slice(&s.size_bytes.to_le_bytes());
                buf.extend_from_slice(&s.entry_count.to_le_bytes());
            }
        }
        let sum = crc32(&buf);
        buf.extend_from_slice(&sum.to_le_bytes());
        write_atomic(dir, "MANIFEST", &buf)
    }
}

fn read_u32(r: &[u8], off: &mut usize) -> u32 {
    let v = u32::from_le_bytes(r[*off..*off + 4].try_into().unwrap());
    *off += 4;
    v
}

fn read_u64(r: &[u8], off: &mut usize) -> u64 {
    let v = u64::from_le_bytes(r[*off..*off + 8].try_into().unwrap());
    *off += 8;
    v
}

fn read_bytes(r: &[u8], off: &mut usize) -> Vec<u8> {
    let len = read_u32(r, off) as usize;
    let out = r[*off..*off + len].to_vec();
    *off += len;
    out
}

fn write_bytes(buf: &mut Vec<u8>, b: &[u8]) {
    buf.extend_from_slice(&(b.len() as u32).to_le_bytes());
    buf.extend_from_slice(b);
}
