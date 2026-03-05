use std::path::PathBuf;
use image::GenericImageView;
use rayon::prelude::*;
use walkdir::WalkDir;

pub struct SimilarImage {
    pub path: PathBuf,
    pub hash: u64,
}

pub fn find_similar_images(dirs: &[PathBuf]) -> Vec<Vec<SimilarImage>> {
    let images: Vec<_> = dirs.par_iter()
        .flat_map(|dir| {
            WalkDir::new(dir).into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .filter(|e| is_image(e.path()))
                .filter_map(|e| compute_hash(e.path().to_path_buf()))
                .collect::<Vec<_>>()
        })
        .collect();
    
    group_similar(images)
}

fn is_image(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|s| matches!(s.to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "webp"))
        .unwrap_or(false)
}

fn compute_hash(path: PathBuf) -> Option<SimilarImage> {
    let img = image::open(&path).ok()?;
    let hash = simple_hash(&img);
    Some(SimilarImage { path, hash })
}

fn simple_hash(img: &image::DynamicImage) -> u64 {
    let img = img.resize(8, 8, image::imageops::FilterType::Nearest).to_luma8();
    let avg = img.pixels().map(|p| p[0] as u64).sum::<u64>() / 64;
    img.pixels().enumerate().fold(0u64, |hash, (i, p)| {
        hash | (if p[0] as u64 > avg { 1 } else { 0 }) << i
    })
}

fn group_similar(images: Vec<SimilarImage>) -> Vec<Vec<SimilarImage>> {
    let mut groups = Vec::new();
    let mut used = vec![false; images.len()];
    
    for i in 0..images.len() {
        if used[i] { continue; }
        let mut group = vec![images[i].path.clone()];
        used[i] = true;
        
        for j in (i + 1)..images.len() {
            if !used[j] && hamming_distance(images[i].hash, images[j].hash) < 5 {
                group.push(images[j].path.clone());
                used[j] = true;
            }
        }
        
        if group.len() > 1 {
            groups.push(group.into_iter().map(|path| SimilarImage { path, hash: images[i].hash }).collect());
        }
    }
    groups
}

fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}
