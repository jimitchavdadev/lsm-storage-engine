use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub fn sync_dir(dir: &Path) -> Result<(), String> {
    let d = File::open(dir).map_err(|e| format!("open dir {}: {}", dir.display(), e))?;
    d.sync_all().map_err(|e| format!("sync dir {}: {}", dir.display(), e))
}

pub fn write_atomic(dir: &Path, final_name: &str, bytes: &[u8]) -> Result<(), String> {
    let tmp_path = dir.join(format!("{}.tmp", final_name));
    let final_path = dir.join(final_name);
    {
        let mut f = File::create(&tmp_path).map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    fs::rename(&tmp_path, &final_path).map_err(|e| e.to_string())?;
    sync_dir(dir)
}
