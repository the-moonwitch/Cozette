use std::{fs, path::Path};

/// Saves a file and says so.
pub fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    println!("{} ({} KB)", path.display(), bytes.len().div_ceil(1024));
    Ok(())
}
