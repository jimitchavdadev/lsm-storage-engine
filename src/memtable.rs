use std::collections::BTreeMap;

use crate::types::ValueEntry;

#[derive(Debug, Default)]
pub struct MemTable {
    entries: BTreeMap<Vec<u8>, ValueEntry>,
    approx_bytes: usize,
}

impl MemTable {
    pub fn put(&mut self, key: Vec<u8>, seq: u64, value: Vec<u8>) {
        self.approx_bytes += key.len() + value.len() + 16;
        self.entries.insert(key, ValueEntry { seq, value: Some(value) });
    }

    pub fn delete(&mut self, key: Vec<u8>, seq: u64) {
        self.approx_bytes += key.len() + 16;
        self.entries.insert(key, ValueEntry { seq, value: None });
    }

    pub fn get(&self, key: &[u8]) -> Option<&ValueEntry> {
        self.entries.get(key)
    }

    pub fn approx_bytes(&self) -> usize {
        self.approx_bytes
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Vec<u8>, &ValueEntry)> {
        self.entries.iter()
    }

    pub fn take_sorted(&mut self) -> Vec<(Vec<u8>, ValueEntry)> {
        self.approx_bytes = 0;
        std::mem::take(&mut self.entries).into_iter().collect()
    }
}
