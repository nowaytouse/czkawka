use std::path::PathBuf;
use image_hasher::{HasherConfig, HashAlg};
use crate::types::{ScanResult, FileInfo};

pub fn scan_similar_images(paths: Vec<PathBuf>, hash_size: u32, max_distance: u32) -> ScanResult {
    let hasher = HasherConfig::new()
        .hash_size(hash_size, hash_size)
        .hash_alg(HashAlg::Mean)
        .to_hasher();

    let mut hashes: Vec<(PathBuf, u64, image_hasher::ImageHash)> = Vec::new();

    for base_path in paths {
        if let Ok(entries) = std::fs::read_dir(&base_path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(ext) = path.extension() {
                        let ext_str = ext.to_string_lossy().to_lowercase();
                        if matches!(ext_str.as_str(), "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp") {
                            if let Ok(img) = image::open(&path) {
                                if let Ok(metadata) = std::fs::metadata(&path) {
                                    let hash = hasher.hash_image(&img);
                                    hashes.push((path, metadata.len(), hash));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut groups: Vec<Vec<FileInfo>> = Vec::new();
    let mut used = vec![false; hashes.len()];

    for i in 0..hashes.len() {
        if used[i] {
            continue;
        }

        let mut group = vec![FileInfo {
            path: hashes[i].0.clone(),
            size: hashes[i].1,
        }];

        for j in (i + 1)..hashes.len() {
            if !used[j] {
                let distance = hashes[i].2.dist(&hashes[j].2);
                if distance <= max_distance {
                    group.push(FileInfo {
                        path: hashes[j].0.clone(),
                        size: hashes[j].1,
                    });
                    used[j] = true;
                }
            }
        }

        if group.len() > 1 {
            groups.push(group);
        }
        used[i] = true;
    }

    ScanResult { groups }
}
