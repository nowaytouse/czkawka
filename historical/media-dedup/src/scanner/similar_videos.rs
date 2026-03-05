use std::path::PathBuf;
use walkdir::WalkDir;

pub struct SimilarVideo {
    pub path: PathBuf,
    pub size: u64,
}

pub fn find_similar_videos(dirs: &[PathBuf]) -> Vec<Vec<SimilarVideo>> {
    let mut videos = Vec::new();
    
    for dir in dirs {
        for entry in WalkDir::new(dir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() && is_video(entry.path()) {
                if let Ok(metadata) = entry.metadata() {
                    videos.push(SimilarVideo {
                        path: entry.path().to_path_buf(),
                        size: metadata.len(),
                    });
                }
            }
        }
    }
    
    group_by_size(videos)
}

fn is_video(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|s| matches!(s.to_lowercase().as_str(), "mp4" | "mkv" | "avi" | "mov"))
        .unwrap_or(false)
}

fn group_by_size(videos: Vec<SimilarVideo>) -> Vec<Vec<SimilarVideo>> {
    let mut groups: std::collections::HashMap<u64, Vec<SimilarVideo>> = std::collections::HashMap::new();
    
    for video in videos {
        groups.entry(video.size).or_default().push(video);
    }
    
    groups.into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(_, v)| v)
        .collect()
}
