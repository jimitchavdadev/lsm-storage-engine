use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process;
use std::time::Instant;

use lsm_storage_engine::engine::LsmDb;
use lsm_storage_engine::types::DbConfig;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h") {
        println!(
            "Usage:\n  lsm-storage-engine demo --dir <path> [--keys 2000]\n  \
             lsm-storage-engine crash-worker --dir <path> --count <n> --start-idx <idx>"
        );
        return;
    }

    match args[0].as_str() {
        "demo" => {
            let mut dir = PathBuf::from("/tmp/lsm-demo");
            let mut keys = 2000usize;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--dir" => { i += 1; dir = PathBuf::from(&args[i]); }
                    "--keys" => { i += 1; keys = args[i].parse().expect("bad --keys"); }
                    other => { eprintln!("unknown arg: {}", other); process::exit(2); }
                }
                i += 1;
            }
            let cfg = DbConfig { memtable_max_bytes: 8 * 1024, l0_compaction_trigger: 4, bloom_bits_per_key: 10, sync_writes: false };
            let t0 = Instant::now();
            let mut db = LsmDb::open(&dir, cfg).unwrap();
            for k in 0..keys {
                let key = format!("user:{:06}", k);
                let val = format!("payload-{:06}-{}", k, "x".repeat(64));
                db.put(key.as_bytes(), val.as_bytes()).unwrap();
            }
            db.flush().unwrap();
            let elapsed = t0.elapsed().as_secs_f64();
            println!(
                "Wrote {} keys in {:.2} ms ({:.0} ops/s) | levels={:?} | WA={:.2}x",
                keys, elapsed * 1000.0, keys as f64 / elapsed.max(1e-9), db.level_counts(), db.stats.write_amplification()
            );
        }
        "crash-worker" => {
            let mut dir = PathBuf::from("/tmp/lsm-crash");
            let mut count = 500usize;
            let mut start_idx = 0usize;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--dir" => { i += 1; dir = PathBuf::from(&args[i]); }
                    "--count" => { i += 1; count = args[i].parse().expect("bad --count"); }
                    "--start-idx" => { i += 1; start_idx = args[i].parse().expect("bad --start-idx"); }
                    other => { eprintln!("unknown arg: {}", other); process::exit(2); }
                }
                i += 1;
            }
            let cfg = DbConfig { memtable_max_bytes: 1024, l0_compaction_trigger: 3, bloom_bits_per_key: 10, sync_writes: true };
            let mut db = LsmDb::open(&dir, cfg).unwrap();
            let mut out = io::stdout().lock();
            for offset in 0..count {
                let idx = start_idx + offset;
                let k = format!("k:{:06}", idx);
                let v = format!("val:{:06}:{}", idx, "d".repeat(48));
                db.put(k.as_bytes(), v.as_bytes()).unwrap();
                writeln!(out, "ACK {}", idx).unwrap();
                out.flush().unwrap();
            }
        }
        other => {
            eprintln!("unknown subcommand: {}", other);
            process::exit(2);
        }
    }
}
