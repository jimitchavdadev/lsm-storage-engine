fn hash_pair(key: &[u8]) -> (u64, u64) {
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 5381;
    for &b in key {
        h1 ^= b as u64;
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 = h2.wrapping_mul(33).wrapping_add(b as u64);
    }
    (h1, h2 | 1)
}

#[derive(Debug, Clone)]
pub struct BloomFilter {
    pub k: u8,
    pub bits: Vec<u8>,
}

impl BloomFilter {
    pub fn build(keys: &[&[u8]], bits_per_key: usize) -> Self {
        let n = keys.len().max(1);
        let total_bits = (n * bits_per_key.max(4)).max(64);
        let byte_len = (total_bits + 7) / 8;
        let k = (((bits_per_key as f64) * 0.69).round() as u8).clamp(2, 16);
        let mut bits = vec![0u8; byte_len];
        let m = (byte_len * 8) as u64;

        for key in keys {
            let (h1, h2) = hash_pair(key);
            for i in 0..k as u64 {
                let bit_idx = (h1.wrapping_add(i.wrapping_mul(h2)) % m) as usize;
                bits[bit_idx / 8] |= 1 << (bit_idx % 8);
            }
        }
        Self { k, bits }
    }

    pub fn may_contain(&self, key: &[u8]) -> bool {
        if self.bits.is_empty() {
            return true;
        }
        let m = (self.bits.len() * 8) as u64;
        let (h1, h2) = hash_pair(key);
        for i in 0..self.k as u64 {
            let bit_idx = (h1.wrapping_add(i.wrapping_mul(h2)) % m) as usize;
            if (self.bits[bit_idx / 8] & (1 << (bit_idx % 8))) == 0 {
                return false;
            }
        }
        true
    }
}
