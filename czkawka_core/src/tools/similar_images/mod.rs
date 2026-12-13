pub mod core;
mod exact_pixels;
pub mod traits;

pub use core::return_similarity_from_similarity_preset;

/// Compute the same 8x8 perceptual hash used by Similar Images from an open file.
pub fn perceptual_hash(reader: impl std::io::Read + std::io::Seek) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader
        .take(500 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    crate::common::image::check_image_file_size(bytes.len() as u64)?;
    let image = imagia::Decode::new(&bytes)
        .orient(true)
        .threads(1)
        .run()
        .map_err(|e| e.to_string())?;
    let hasher = image_hasher::HasherConfig::new().hash_size(8, 8).to_hasher();
    let hash = hasher.hash_image(&image).as_bytes().to_vec();
    if hash.is_empty() || hash.iter().all(|byte| *byte == 0) || hash.iter().all(|byte| *byte == 255) {
        return Err("Image hash does not contain enough detail".to_string());
    }
    Ok(hash)
}

/// Return cross-set image hash candidates at the Similar Images high threshold.
pub fn perceptual_candidates(
    sources: &[(usize, Vec<u8>)],
    destinations: &[(usize, Vec<u8>)],
) -> (BTreeMap<usize, usize>, BTreeSet<usize>) {
    let mut tree = BKTree::new(Hamming);
    for (_, hash) in sources.iter().filter(|(_, hash)| hash.len() == 8) {
        tree.add(hash.clone());
    }
    let mut nearest: BTreeMap<&[u8], (u32, usize)> = BTreeMap::new();
    let mut matched_destinations = BTreeSet::new();
    let tolerance = return_similarity_from_similarity_preset(SimilarityPreset::High, 8u16);
    for (destination, hash) in destinations.iter().filter(|(_, hash)| hash.len() == 8) {
        for (distance, found) in tree.find(hash, tolerance) {
            matched_destinations.insert(*destination);
            let candidate = (distance, *destination);
            let entry = nearest.entry(found).or_insert(candidate);
            *entry = (*entry).min(candidate);
        }
    }
    let pairs = sources
        .iter()
        .filter_map(|(source, hash)| {
            nearest
                .get(hash.as_slice())
                .map(|(_, destination)| (*source, *destination))
        })
        .collect();
    (pairs, matched_destinations)
}

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};

use hamming_bitwise_fast::hamming_bitwise_fast;
use image_hasher::{FilterType, HashAlg};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::common::{bk_tree::BKTree, model::FileEntry, tool_data::CommonToolData, traits::ResultEntry};

type ImHash = Vec<u8>;

/// Existing indices are stable for consumers that index `SIMILAR_VALUES`.
pub const HASH_SIZES: [u16; 11] = [8, 16, 32, 64, 256, 512, 1024, 2048, 4096, 8192, 128];

/// Suggested bit distances for each hash size, from most to least strict.
pub const SIMILAR_VALUES: [[u32; 6]; HASH_SIZES.len()] = [
    [1, 2, 5, 7, 14, 40],                // 8
    [2, 5, 15, 30, 40, 40],              // 16
    [4, 10, 20, 40, 40, 40],             // 32
    [6, 20, 40, 40, 40, 40],             // 64
    [10, 40, 80, 120, 160, 200],         // 256
    [20, 80, 160, 240, 320, 400],        // 512
    [40, 160, 320, 480, 640, 800],       // 1024
    [80, 320, 640, 960, 1280, 1600],     // 2048
    [160, 640, 1280, 1920, 2560, 3200],  // 4096
    [320, 1280, 2560, 3840, 5120, 6400], // 8192
    [8, 30, 60, 80, 100, 120],           // 128
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImagesEntry {
    pub path: PathBuf,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub modified_date: u64,
    pub hashes: Vec<ImHash>,
    pub difference: u32,
}

impl ResultEntry for ImagesEntry {
    fn get_path(&self) -> &Path {
        &self.path
    }
    fn get_modified_date(&self) -> u64 {
        self.modified_date
    }
    fn get_size(&self) -> u64 {
        self.size
    }
}
impl FileEntry {
    fn into_images_entry(self) -> ImagesEntry {
        ImagesEntry {
            size: self.size,
            path: self.path,
            modified_date: self.modified_date,

            width: 0,
            height: 0,
            hashes: Vec::new(),
            difference: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GeometricInvariance {
    Off,
    MirrorFlip,
    MirrorFlipRotate90,
}

impl GeometricInvariance {
    pub const fn as_cache_tag(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::MirrorFlip => "mirror_flip",
            Self::MirrorFlipRotate90 => "mirror_flip_rotate90",
        }
    }
}

#[derive(Clone, Debug, Copy)]
pub enum SimilarityPreset {
    Original,
    VeryHigh,
    High,
    Medium,
    Small,
    VerySmall,
    Minimal,
    None,
}

struct Hamming;

impl crate::common::bk_tree::Metric<ImHash> for Hamming {
    fn distance(&self, a: &ImHash, b: &ImHash) -> u32 {
        hamming_bitwise_fast(a, b)
    }

    // Returning None when distance exceeds the threshold lets BKTree::find skip
    // the entire subtree under this node (see bk_tree::Find::next). The
    // distance itself is still computed in full because hamming_bitwise_fast is
    // already very fast - a chunked early-exit was measurably slower.
    fn threshold_distance(&self, a: &ImHash, b: &ImHash, threshold: u32) -> Option<u32> {
        let d = hamming_bitwise_fast(a, b);
        if d > threshold { None } else { Some(d) }
    }
}

#[derive(Clone)]
pub struct SimilarImagesParameters {
    /// Group files by a full-resolution still-image fingerprint. Off by default.
    pub exact_pixels: bool,
    pub max_difference: u32,
    pub hash_size: u16,
    pub hash_alg: HashAlg,
    pub image_filter: FilterType,
    pub exclude_images_with_same_size: bool,
    pub only_images_with_same_size: bool,
    pub size_ratio_enabled: bool,
    pub size_ratio: f64,
    pub exclude_images_with_same_resolution: bool,
    pub geometric_invariance: GeometricInvariance,
}

impl SimilarImagesParameters {
    pub fn new<HashSize: TryInto<u16>>(
        max_difference: u32,
        hash_size: HashSize,
        hash_alg: HashAlg,
        image_filter: FilterType,
        exclude_images_with_same_size: bool,
        exclude_images_with_same_resolution: bool,
        geometric_invariance: GeometricInvariance,
    ) -> Self {
        let hash_size = hash_size
            .try_into()
            .unwrap_or_else(|_| panic!("Hash size must fit in u16"));
        assert!(HASH_SIZES.contains(&hash_size));
        Self {
            exact_pixels: false,
            max_difference,
            hash_size,
            hash_alg,
            image_filter,
            exclude_images_with_same_size,
            only_images_with_same_size: false,
            size_ratio_enabled: false,
            size_ratio: 1.0,
            exclude_images_with_same_resolution,
            geometric_invariance,
        }
    }

    /// Enables the optional file-size filters used by Krokiet.
    pub fn with_size_filters(mut self, only_images_with_same_size: bool, maximum_size_ratio: Option<f64>) -> Self {
        assert!(!only_images_with_same_size || !self.exclude_images_with_same_size);
        assert!(!only_images_with_same_size || maximum_size_ratio.is_none());
        if let Some(maximum_size_ratio) = maximum_size_ratio {
            assert!(maximum_size_ratio.is_finite() && maximum_size_ratio >= 1.0);
            self.size_ratio = maximum_size_ratio;
            self.size_ratio_enabled = true;
        }
        self.only_images_with_same_size = only_images_with_same_size;
        self
    }
}

pub struct SimilarImages {
    common_data: CommonToolData,
    information: Info,
    bktree: BKTree<ImHash, Hamming>,
    similar_vectors: Vec<Vec<ImagesEntry>>,
    similar_referenced_vectors: Vec<(ImagesEntry, Vec<ImagesEntry>)>,
    // Hashmap with image hashes and Vector with names of files
    image_hashes: IndexMap<ImHash, Vec<ImagesEntry>>,
    images_to_check: BTreeMap<String, ImagesEntry>,
    params: SimilarImagesParameters,
}

#[derive(Default, Clone, Copy)]
pub struct Info {
    pub initial_found_files: usize,
    pub number_of_duplicates: usize,
    pub number_of_groups: usize,
    pub scanning_time: Duration,
}

impl SimilarImages {
    pub fn get_params(&self) -> &SimilarImagesParameters {
        &self.params
    }

    pub const fn get_similar_images(&self) -> &Vec<Vec<ImagesEntry>> {
        &self.similar_vectors
    }

    pub fn get_similar_images_referenced(&self) -> &Vec<(ImagesEntry, Vec<ImagesEntry>)> {
        &self.similar_referenced_vectors
    }

    pub fn get_use_reference(&self) -> bool {
        self.common_data.use_reference_folders
    }

    pub const fn get_information(&self) -> Info {
        self.information
    }
}
