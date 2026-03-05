use std::path::PathBuf;

pub struct ScanResult {
    pub groups: Vec<Vec<FileInfo>>,
}

pub struct FileInfo {
    pub path: PathBuf,
    pub size: u64,
}
