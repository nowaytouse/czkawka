use std::collections::HashMap;
use std::path::PathBuf;
use rayon::prelude::*;
use walkdir::WalkDir;

pub struct DuplicateFile {
    pub size: u64,
    pub paths: Vec<PathBuf>,
}

pub fn find_duplicates(dirs: &[PathBuf]) -> Vec<DuplicateFile> {
    let mut size_map: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    
    for dir in dirs {
        for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                if let Ok(metadata) = entry.metadata() {
                    size_map.entry(metadata.len()).or_default().push(entry.path().to_path_buf());
                }
            }
        }
    }
    
    size_map.into_par_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(size, paths)| DuplicateFile { size, paths })
        .collect()
}
