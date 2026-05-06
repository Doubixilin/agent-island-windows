use std::path::{Path, PathBuf};

pub fn backup_path_for(path: &Path, timestamp_ms: i64) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("settings.json");
    path.with_file_name(format!("{file_name}.agent-island.backup.{timestamp_ms}"))
}
