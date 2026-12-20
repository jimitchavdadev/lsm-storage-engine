use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use lsm_storage_engine::engine::LsmDb;
use lsm_storage_engine::types::DbConfig;

fn temp_dir(name: &str) -> PathBuf {
    let p = PathBuf::from(format!("/tmp/lsm-test-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn test_wal_torn_tail_recovery() {
    let dir = temp_dir("wal-torn");
    let cfg = DbConfig { memtable_max_bytes: 64 * 1024, l0_compaction_trigger: 4, bloom_bits_per_key: 10, sync_writes: true };
    {
        let mut db = LsmDb::open(&dir, cfg.clone()).unwrap();
        for i in 0..20 {
            db.put(format!("k{}", i).as_bytes(), format!("v{}", i).as_bytes()).unwrap();
        }
    }
    // Append partial/corrupted bytes simulating power loss mid-write
    let wal_path = dir.join("wal-000001.log");
    let orig_len = fs::metadata(&wal_path).unwrap().len();
    let mut f = OpenOptions::new().append(true).open(&wal_path).unwrap();
    f.write_all(&[0xDE, 0xAD, 0xBE, 0xEF, 0x01, 0x02, 0x03]).unwrap();
    f.sync_all().unwrap();

    let db2 = LsmDb::open(&dir, cfg).unwrap();
    assert_eq!(fs::metadata(&wal_path).unwrap().len(), orig_len);
    for i in 0..20 {
        assert_eq!(db2.get(format!("k{}", i).as_bytes()).unwrap(), Some(format!("v{}", i).into_bytes()));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_flush_compaction_tombstones_and_scan() {
    let dir = temp_dir("compact");
    let cfg = DbConfig { memtable_max_bytes: 512, l0_compaction_trigger: 3, bloom_bits_per_key: 10, sync_writes: false };
    {
        let mut db = LsmDb::open(&dir, cfg.clone()).unwrap();
        for i in 0..120 {
            db.put(format!("key:{:04}", i).as_bytes(), format!("v1:{:04}", i).as_bytes()).unwrap();
        }
        // Overwrite and delete across SSTable levels
        db.put(b"key:0010", b"v2:0010").unwrap();
        db.delete(b"key:0020").unwrap();
        db.flush().unwrap();
        assert!(db.stats.compactions >= 1);
    }

    let db = LsmDb::open(&dir, cfg).unwrap();
    assert_eq!(db.get(b"key:0010").unwrap(), Some(b"v2:0010".to_vec()));
    assert_eq!(db.get(b"key:0020").unwrap(), None);
    assert_eq!(db.get(b"key:9999").unwrap(), None);

    let scanned = db.scan(b"key:0009", b"key:0013").unwrap();
    let keys: Vec<String> = scanned.iter().map(|(k, _)| String::from_utf8_lossy(k).into_owned()).collect();
    assert_eq!(keys, vec!["key:0009", "key:0010", "key:0011", "key:0012"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_sigkill_mid_write_and_compaction_survivability() {
    let dir = temp_dir("sigkill");
    let bin = env!("CARGO_BIN_EXE_lsm-storage-engine");
    let mut acked: Vec<usize> = Vec::new();

    // Perform 3 real SIGKILL crash-and-recover cycles mid-write/mid-flush/mid-compaction
    for cycle in 0..3 {
        let start_idx = acked.last().map_or(0, |&x| x + 1);
        let mut child = Command::new(bin)
            .args(["crash-worker", "--dir", dir.to_str().unwrap(), "--count", "200", "--start-idx"])
            .arg(start_idx.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn crash-worker");

        let stdout = child.stdout.take().unwrap();
        let reader = BufReader::new(stdout);
        let kill_after = 35 + cycle * 15;
        let mut cycle_acks = 0usize;

        for line in reader.lines() {
            let line = line.unwrap();
            if let Some(num_str) = line.strip_prefix("ACK ") {
                let idx: usize = num_str.trim().parse().unwrap();
                acked.push(idx);
                cycle_acks += 1;
                if cycle_acks >= kill_after {
                    let _ = child.kill(); // sends SIGKILL!
                    break;
                }
            }
        }
        let _ = child.wait();

        // Reopen DB immediately after SIGKILL and verify EVERY acknowledged write survived
        let cfg = DbConfig { memtable_max_bytes: 1024, l0_compaction_trigger: 3, bloom_bits_per_key: 10, sync_writes: true };
        let db = LsmDb::open(&dir, cfg).unwrap();
        for &idx in &acked {
            let k = format!("k:{:06}", idx);
            let expected = format!("val:{:06}:{}", idx, "d".repeat(48));
            assert_eq!(
                db.get(k.as_bytes()).unwrap(),
                Some(expected.into_bytes()),
                "acknowledged key {} lost after SIGKILL cycle {}",
                k,
                cycle
            );
        }
    }
    assert!(acked.len() >= 100);
    let _ = fs::remove_dir_all(&dir);
}
