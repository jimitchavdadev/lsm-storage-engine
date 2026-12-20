#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueEntry {
    pub seq: u64,
    pub value: Option<Vec<u8>>, // None = Tombstone
}

#[derive(Debug, Clone)]
pub struct DbConfig {
    pub memtable_max_bytes: usize,
    pub l0_compaction_trigger: usize,
    pub bloom_bits_per_key: usize,
    pub sync_writes: bool,
}

impl Default for DbConfig {
    fn default() -> Self {
        Self {
            memtable_max_bytes: 16 * 1024,
            l0_compaction_trigger: 4,
            bloom_bits_per_key: 10,
            sync_writes: true,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DbStats {
    pub logical_bytes_written: u64,
    pub wal_bytes_written: u64,
    pub sst_bytes_written: u64,
    pub flushes: u64,
    pub compactions: u64,
}

impl DbStats {
    pub fn write_amplification(&self) -> f64 {
        if self.logical_bytes_written == 0 {
            return 0.0;
        }
        (self.wal_bytes_written + self.sst_bytes_written) as f64 / self.logical_bytes_written as f64
    }
}
