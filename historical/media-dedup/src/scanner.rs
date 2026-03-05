use std::path::PathBuf;

pub struct ScanResult {
    pub groups: Vec<Vec<FileInfo>>,
}

pub struct FileInfo {
    pub path: PathBuf,
    pub size: u64,
}

pub fn scan_similar_images(
    _paths: Vec<PathBuf>,
    _hash_size: u32,
    _max_distance: u32,
) -> ScanResult {
    // TODO: Integrate czkawka_core scanning
    ScanResult { groups: Vec::new() }
}
