use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

use czkawka_core::{
    common::{
        consts::VIDEO_FILES_EXTENSIONS,
        image_extensions::{BROKEN_IMAGE_FILES_EXTENSIONS, IMAGE_EXTENSIONS, SIMILAR_IMAGES_EXTENSIONS},
    },
    tools::{similar_images, similar_videos},
};

use super::{
    EntryStamp, MediaKind, MediaSuggestion, Plan,
    hash::{handle_stamp, open_for_hash},
    invalid,
};

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| extensions.iter().any(|candidate| candidate.eq_ignore_ascii_case(ext)))
}

pub(super) fn is_image(path: &Path) -> bool {
    [IMAGE_EXTENSIONS, BROKEN_IMAGE_FILES_EXTENSIONS]
        .iter()
        .any(|extensions| has_extension(path, extensions))
}

fn inspect<T>(
    root: &Path,
    relative: &Path,
    expected: &EntryStamp,
    read: impl FnOnce(&Path, &std::fs::File) -> Option<T>,
) -> io::Result<Option<T>> {
    let path = root.join(relative);
    let Ok(file) = open_for_hash(&path) else {
        return Ok(None);
    };
    if &handle_stamp(&path, &file)? != expected {
        return Err(invalid(&path, "File changed before media inspection"));
    }
    let result = read(&path, &file);
    if &handle_stamp(&path, &file)? != expected || &EntryStamp::read(&path)? != expected {
        return Err(invalid(&path, "File changed during media inspection"));
    }
    Ok(result)
}

impl Plan {
    pub(super) fn find_media_suggestions(
        &mut self,
        held_sources: &[PathBuf],
        held_destinations: &[PathBuf],
    ) -> io::Result<()> {
        let mut release_sources = BTreeSet::new();
        let mut release_destinations = BTreeSet::new();
        let sources: Vec<_> = held_sources.iter().filter(|path| is_image(path)).collect();
        let destinations: Vec<_> = held_destinations.iter().filter(|path| is_image(path)).collect();
        if !sources.is_empty() && !destinations.is_empty() {
            let mut source_hashes = Vec::new();
            let mut destination_hashes = Vec::new();
            for (index, relative) in sources.iter().enumerate() {
                if !has_extension(relative, SIMILAR_IMAGES_EXTENSIONS) {
                    continue;
                }
                if let Some(hash) = inspect(&self.a, relative, &self.a_entries[*relative], |_, file| {
                    similar_images::perceptual_hash(file).ok()
                })? {
                    source_hashes.push((index, hash));
                }
            }
            for (index, relative) in destinations.iter().enumerate() {
                if !has_extension(relative, SIMILAR_IMAGES_EXTENSIONS) {
                    continue;
                }
                if let Some(hash) = inspect(&self.b, relative, &self.b_entries[*relative], |_, file| {
                    similar_images::perceptual_hash(file).ok()
                })? {
                    destination_hashes.push((index, hash));
                }
            }
            let (pairs, matched_destinations) =
                similar_images::perceptual_candidates(&source_hashes, &destination_hashes);
            if destination_hashes.len() == destinations.len() {
                release_sources.extend(
                    source_hashes
                        .iter()
                        .filter(|(index, _)| !pairs.contains_key(index))
                        .map(|(index, _)| sources[*index].clone()),
                );
            }
            if source_hashes.len() == sources.len() {
                release_destinations.extend(
                    destination_hashes
                        .iter()
                        .filter(|(index, _)| !matched_destinations.contains(index))
                        .map(|(index, _)| destinations[*index].clone()),
                );
            }
            self.suggestions
                .extend(pairs.into_iter().map(|(source, destination)| MediaSuggestion {
                    source: sources[source].clone(),
                    destination: destinations[destination].clone(),
                    kind: MediaKind::Image,
                }));
        }

        let sources: Vec<_> = held_sources
            .iter()
            .filter(|path| has_extension(path, VIDEO_FILES_EXTENSIONS))
            .collect();
        let destinations: Vec<_> = held_destinations
            .iter()
            .filter(|path| has_extension(path, VIDEO_FILES_EXTENSIONS))
            .collect();
        if !sources.is_empty() && !destinations.is_empty() {
            let mut signatures = Vec::new();
            let source_set: BTreeSet<&Path> = sources.iter().map(|path| path.as_path()).collect();
            let destination_set: BTreeSet<&Path> = destinations.iter().map(|path| path.as_path()).collect();
            let mut checked_sources = BTreeSet::new();
            let mut checked_destinations = BTreeSet::new();
            for (root, entries, candidates) in [
                (&self.a, &self.a_entries, &sources),
                (&self.b, &self.b_entries, &destinations),
            ] {
                for relative in candidates {
                    if let Some(signature) = inspect(root, relative, &entries[*relative], |path, _| {
                        similar_videos::visual_signature(path).ok()
                    })? {
                        if root == &self.a {
                            checked_sources.insert((*relative).clone());
                        } else {
                            checked_destinations.insert((*relative).clone());
                        }
                        signatures.push(signature);
                    }
                }
            }
            let mut matched_sources = BTreeSet::new();
            let mut matched_destinations = BTreeSet::new();
            for group in similar_videos::visual_similarity_groups(&signatures) {
                let source_paths: Vec<PathBuf> = group
                    .iter()
                    .filter_map(|path| path.strip_prefix(&self.a).ok())
                    .filter(|path| source_set.contains(path))
                    .map(Path::to_path_buf)
                    .collect();
                let destination_paths: Vec<PathBuf> = group
                    .iter()
                    .filter_map(|path| path.strip_prefix(&self.b).ok())
                    .filter(|path| destination_set.contains(path))
                    .map(Path::to_path_buf)
                    .collect();
                if let Some(destination) = destination_paths.iter().min().filter(|_| !source_paths.is_empty()) {
                    matched_sources.extend(source_paths.iter().cloned());
                    matched_destinations.extend(destination_paths.iter().cloned());
                    self.suggestions
                        .extend(source_paths.iter().map(|source| MediaSuggestion {
                            source: source.clone(),
                            destination: destination.clone(),
                            kind: MediaKind::Video,
                        }));
                }
            }
            if checked_destinations.len() == destinations.len() {
                release_sources.extend(checked_sources.difference(&matched_sources).cloned());
            }
            if checked_sources.len() == sources.len() {
                release_destinations.extend(checked_destinations.difference(&matched_destinations).cloned());
            }
        }
        self.ambiguous.retain(|path| !release_sources.contains(path));
        self.blocked.retain(|path| !release_destinations.contains(path));
        self.archive_files.extend(release_sources);
        self.missing.extend(release_destinations);
        self.suggestions.sort_unstable();
        self.suggestions.dedup();
        Ok(())
    }
}
