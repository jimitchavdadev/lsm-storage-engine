pub mod reader;
pub mod writer;

pub const SST_MAGIC: u64 = 0x4C53_4D53_5354_3031; // "LSMSST01"
pub const FOOTER_LEN: usize = 36; // index_off(8)+bloom_off(8)+bloom_len(8)+k(1)+crc(4)+magic(8)? -> 8+8+8+4+8 = 36, k stored in bloom section
