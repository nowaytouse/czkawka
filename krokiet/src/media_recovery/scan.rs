use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

use rayon::prelude::*;

use super::{
    jpeg,
    probe::{self, Feature},
    storage::{Operation, Root, Stamp},
};
use crate::flk;

#[derive(Debug)]
pub(super) enum Kind {
    Media(Vec<Feature>),
    Reversible(blake3::Hash),
    Sidecar,
    PixelOnly,
    Error(String),
}

#[derive(Debug)]
pub(super) struct Item {
    pub path: PathBuf,
    pub kind: Kind,
    pub selected: bool,
    pub finished: Option<io::Result<()>>,
    stamp: Option<Stamp>,
}

impl Item {
    fn new(path: PathBuf, kind: Kind, stamp: Option<Stamp>) -> Self {
        Self {
            path,
            kind,
            stamp,
            selected: false,
            finished: None,
        }
    }

    fn error(path: &Path, reason: String) -> Self {
        Self::new(path.to_owned(), Kind::Error(reason), None)
    }

    pub fn selectable(&self) -> bool {
        self.stamp.is_some() && self.finished.is_none()
    }

    pub fn needs_review(&self) -> bool {
        self.stamp.is_none() || matches!(self.finished, Some(Err(_)))
    }

    pub fn visible(&self, category: i32) -> bool {
        if category == 0 {
            return true;
        }
        if category == 1 {
            return self.needs_review();
        }
        if category == 2 {
            return matches!(self.kind, Kind::Sidecar);
        }
        let Kind::Media(features) = &self.kind else {
            return false;
        };
        features.iter().any(|feature| match category {
            3 => matches!(
                feature,
                Feature::Hdr | Feature::DolbyVision | Feature::UltraHdr | Feature::GainMap
            ),
            4 => matches!(feature, Feature::Animation | Feature::AnimatedAlpha),
            5 => matches!(
                feature,
                Feature::AnimatedAlpha | Feature::StaticAlpha | Feature::VideoAlpha
            ),
            6 => *feature == Feature::HighBitDepth,
            7 => matches!(
                feature,
                Feature::AuxiliaryImage
                    | Feature::Depth
                    | Feature::Spatial
                    | Feature::MultiImage
                    | Feature::MotionPhoto
                    | Feature::Credentials
            ),
            8 => matches!(
                feature,
                Feature::SpecialVideo | Feature::MultiVideo | Feature::SpecialAudio | Feature::Attachments
            ),
            9 => *feature == Feature::SpecialColor,
            _ => false,
        })
    }
}

#[derive(Debug)]
pub(super) struct Preview {
    pub root: Root,
    pub items: Vec<Item>,
    pub checked: usize,
}

impl Preview {
    pub fn apply(
        &mut self,
        output: &Root,
        moving: bool,
        references: &[PathBuf],
        stop: &AtomicBool,
        progress: impl Fn(usize),
    ) {
        let mut processed = 0;
        for item in &mut self.items {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            if !item.selected || !item.selectable() {
                continue;
            }
            let Some(stamp) = &item.stamp else { continue };
            let action = match item.kind {
                Kind::Reversible(hash) => Operation::Jpeg(hash),
                _ if moving => Operation::Move,
                _ => Operation::Copy,
            };
            item.finished = Some(self.root.apply(&item.path, stamp, output, action, references));
            item.selected = false;
            processed += 1;
            progress(processed);
        }
    }
}

fn inspect(
    root: &Root,
    relative: &Path,
    jpeg_mode: bool,
    stop: &AtomicBool,
    records: &[serde_json::Value],
    initial: io::Result<crate::folder_mirror::plan::EntryStamp>,
) -> Result<Option<Item>, String> {
    let snapshot = || root.snapshot(relative).map_err(|e| e.to_string());
    let before = initial.map_err(|e| e.to_string())?;
    let path = root.path().join(relative);
    let kind = if jpeg_mode {
        Some(
            jpeg::check(&path)
                .map_err(|e| e.to_string())?
                .map_or(Kind::PixelOnly, Kind::Reversible),
        )
    } else {
        let record = records
            .iter()
            .find(|record| record["SourceFile"].as_str() == path.to_str());
        let features = match record {
            Some(record) => probe::classify(&path, record, stop)?,
            None => probe::probe(&path, stop)?,
        };
        (!features.is_empty()).then_some(Kind::Media(features))
    };
    if before != snapshot()? {
        return Err(flk!("recovery_changed"));
    }
    let Some(kind) = kind else { return Ok(None) };
    let stamp = if matches!(kind, Kind::PixelOnly) {
        None
    } else {
        let stamp = root.stamp(relative).map_err(|e| e.to_string())?;
        if before != snapshot()? {
            return Err(flk!("recovery_changed"));
        }
        Some(stamp)
    };
    Ok(Some(Item::new(relative.to_owned(), kind, stamp)))
}

fn extension(path: &Path, name: &str) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(name))
}

fn add_companions(root: &Root, items: &mut Vec<Item>, sidecars: Vec<PathBuf>, stop: &AtomicBool) {
    let mut stems = HashSet::new();
    for item in items.iter().filter(|entry| entry.selectable()) {
        stems.insert(item.path.clone());
        stems.insert(item.path.with_extension(""));
    }
    for relative in sidecars {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if stems.contains(&relative.with_extension("")) {
            items.push(match root.stamp(&relative) {
                Ok(stamp) => Item::new(relative, Kind::Sidecar, Some(stamp)),
                Err(error) => Item::error(&relative, error.to_string()),
            });
        }
    }
}

// Only retain matches and diagnostics. Avoid collecting a complete backup in memory.
pub(super) fn run(
    source: &Path,
    jpeg_mode: bool,
    stop: &AtomicBool,
    progress: impl Fn(usize) + Sync,
) -> io::Result<Preview> {
    let metadata = fs::symlink_metadata(source)?;
    if source.to_str().is_none() || (!metadata.is_file() && !metadata.is_dir()) {
        return Err(io::Error::other(flk!("recovery_path_error")));
    }
    let single = metadata.is_file();
    let root = if single {
        Root::new(
            source
                .parent()
                .ok_or_else(|| io::Error::other(flk!("recovery_path_error")))?,
        )?
    } else {
        Root::new(source)?
    };
    let mut todo = vec![PathBuf::new()];
    let mut items = Vec::new();
    let count = AtomicUsize::new(0);
    // Bound decoder memory and the number of helper processes regardless of the global Rayon pool.
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(if jpeg_mode { 1 } else { 4 })
        .build()
        .map_err(io::Error::other)?;
    while let Some(dir) = todo.pop() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let path = root.path().join(&dir);
        let entries = match fs::symlink_metadata(&path).and_then(|m| {
            if !m.is_dir() {
                return Err(io::Error::other(flk!("recovery_path_error")));
            }
            fs::read_dir(&path)
        }) {
            Ok(entries) => entries,
            Err(e) => {
                items.push(Item::error(&path, e.to_string()));
                continue;
            }
        };
        let mut candidates = Vec::new();
        let mut sidecars = Vec::new();
        for entry in entries {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => {
                    items.push(Item::error(&path, e.to_string()));
                    continue;
                }
            };
            let relative = dir.join(entry.file_name());
            let sidecar = extension(&relative, "xmp") || (!jpeg_mode && extension(&relative, "aae"));
            if single && !sidecar && relative.file_name() != source.file_name() {
                continue;
            }
            let file_type = match entry.file_type() {
                Ok(t) => t,
                Err(e) => {
                    items.push(Item::error(&relative, e.to_string()));
                    continue;
                }
            };
            if relative.to_str().is_none() || !(file_type.is_dir() || file_type.is_file()) {
                items.push(Item::error(&relative, flk!("recovery_path_error")));
            } else if file_type.is_dir() {
                if !single {
                    todo.push(relative);
                }
            } else if sidecar {
                sidecars.push(relative);
            } else if (jpeg_mode && extension(&relative, "jxl")) || (!jpeg_mode && probe::supported(&relative)) {
                candidates.push(relative);
            } else if single {
                items.push(Item::error(&relative, flk!("recovery_unsupported")));
            }
        }
        let mut hits: Vec<Item> = pool.install(|| {
            candidates
                .par_chunks(if jpeg_mode { 1 } else { 16 })
                .flat_map_iter(|chunk| {
                    if stop.load(Ordering::Relaxed) {
                        return Vec::new();
                    }
                    let before: Vec<_> = chunk.iter().map(|rel| root.snapshot(rel)).collect();
                    let batch = if !jpeg_mode && chunk.len() > 1 {
                        let paths: Vec<_> = chunk
                            .iter()
                            .zip(&before)
                            .filter(|(_, s)| s.is_ok())
                            .map(|(rel, _)| root.path().join(rel))
                            .collect();
                        let paths: Vec<_> = paths.iter().map(PathBuf::as_path).collect();
                        if paths.is_empty() {
                            Vec::new()
                        } else {
                            // A helper error here is retried individually and reported on the affected rows.
                            probe::metadata(&paths, stop).unwrap_or_default()
                        }
                    } else {
                        Vec::new()
                    };
                    chunk
                        .iter()
                        .zip(before)
                        .filter_map(|(rel, stamp)| {
                            if stop.load(Ordering::Relaxed) {
                                return None;
                            }
                            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                inspect(&root, rel, jpeg_mode, stop, &batch, stamp)
                            }))
                            .unwrap_or_else(|_| Err(flk!("recovery_decoder_failed")));
                            if stop.load(Ordering::Relaxed) {
                                return None;
                            }
                            let n = count.fetch_add(1, Ordering::Relaxed) + 1;
                            progress(n);
                            result.unwrap_or_else(|e| Some(Item::error(rel, e)))
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        add_companions(&root, &mut hits, sidecars, stop);
        items.extend(hits);
    }
    items.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Preview {
        root,
        items,
        checked: count.into_inner(),
    })
}
#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[path = "scan_tests.rs"]
mod tests;
