use std::path::PathBuf;
use rayon::prelude::*;
use walkdir::WalkDir;
use super::image_hash::{HashType, compute_hash, hamming_distance};

pub struct ImageResult {
    pub path: PathBuf,
    pub hash: Vec<u8>,
}

#[derive(Debug)]
pub struct ScanConfig {
    pub hash_type: HashType,
    pub hash_size: u32,
    pub max_distance: u32,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            hash_type: HashType::Mean,
            hash_size: 8,
            max_distance: 5,
        }
    }
}

pub fn find_similar_images(dirs: &[PathBuf], config: &ScanConfig) -> Vec<Vec<ImageResult>> {
    let images: Vec<_> = dirs.par_iter()
        .flat_map(|dir| scan_directory(dir, config))
        .collect();
    
    group_similar(images, config.max_distance)
}

fn scan_directory(dir: &PathBuf, config: &ScanConfig) -> Vec<ImageResult> {
    WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_image(e.path()))
        .filter_map(|e| compute_image_hash(e.path().to_path_buf(), config))
        .collect()
}

fn is_image(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|s| matches!(s.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp"))
        .unwrap_or(false)
}

fn compute_image_hash(path: PathBuf, config: &ScanConfig) -> Option<ImageResult> {
    let img = image::open(&path).ok()?;
    let hash = compute_hash(&img, config.hash_type, config.hash_size);
    Some(ImageResult { path, hash })
}

fn group_similar(images: Vec<ImageResult>, max_distance: u32) -> Vec<Vec<ImageResult>> {
    let mut groups = Vec::new();
    let mut used = vec![false; images.len()];
    
    for i in 0..images.len() {
        if used[i] { continue; }
        let mut group = vec![i];
        used[i] = true;
        
        for j in (i + 1)..images.len() {
            if !used[j] && hamming_distance(&images[i].hash, &images[j].hash) <= max_distance {
                group.push(j);
                used[j] = true;
            }
        }
        
        if group.len() > 1 {
            groups.push(group.into_iter().map(|idx| ImageResult {
                path: images[idx].path.clone(),
                hash: images[idx].hash.clone(),
            }).collect());
        }
    }
    groups
}
