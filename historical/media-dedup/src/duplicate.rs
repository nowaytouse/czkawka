use std::path::PathBuf;
use std::collections::HashMap;
use crate::types::{ScanResult, FileInfo};

pub fn scan_duplicates(paths: Vec<PathBuf>) -> ScanResult {
    let mut hash_map: HashMap<String, Vec<FileInfo>> = HashMap::new();

    for base_path in paths {
        if let Ok(entries) = std::fs::read_dir(&base_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(data) = std::fs::read(&path) {
                        if let Ok(metadata) = std::fs::metadata(&path) {
                            let hash = blake3::hash(&data);
                            let hash_str = hash.to_hex().to_string();

                            hash_map.entry(hash_str).or_insert_with(Vec::new).push(FileInfo {
                                path,
                                size: metadata.len(),
                            });
                        }
                    }
                }
            }
        }
    }

    let groups: Vec<Vec<FileInfo>> = hash_map
        .into_values()
        .filter(|group| group.len() > 1)
        .collect();

    ScanResult { groups }
}
