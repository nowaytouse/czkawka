use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use log::warn;

use crate::{flc, helpers::ffprobe::Stream, tools::video_optimizer::VideoCroppingMechanism};

#[derive(PartialEq)]
pub(super) struct OriginalFile {
    size: u64,
    modified: SystemTime,
    #[cfg(unix)]
    id: (u64, u64),
    #[cfg(windows)]
    id: file_id::FileId,
}

impl OriginalFile {
    pub(super) fn read(path: &Path) -> Result<Self, String> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        let reason = |e| format!("Cannot identify original video {}: {e}", path.display());
        let metadata = fs::symlink_metadata(path).map_err(reason)?;
        if !metadata.is_file() {
            return Err(format!("Cannot replace a non-regular video file: {}", path.display()));
        }
        #[cfg(not(any(unix, windows)))]
        return Err("Cannot verify original file identity on this platform".into());
        #[cfg(any(unix, windows))]
        Ok(Self {
            size: metadata.len(),
            modified: metadata.modified().map_err(reason)?,
            #[cfg(unix)]
            id: (metadata.dev(), metadata.ino()),
            #[cfg(windows)]
            id: file_id::get_file_id(path).map_err(reason)?,
        })
    }

    pub(super) fn ensure_unchanged(&self, path: &Path) -> Result<(), String> {
        if *self != Self::read(path)? {
            return Err(format!("Original video changed during processing: {}", path.display()));
        }
        Ok(())
    }
}

pub(super) struct TemporaryDirectory(pub(super) PathBuf);

impl TemporaryDirectory {
    pub(super) fn create(parent: &Path) -> Result<Self, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..1000 {
            let path = parent.join(format!(
                ".czkawka-video-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            #[cfg(unix)]
            let created = {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&path)
            };
            #[cfg(not(unix))]
            let created = fs::create_dir(&path);
            match created {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(format!("Cannot create temporary directory {}: {e}", path.display())),
            }
        }
        Err("Cannot allocate a temporary video directory".to_string())
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            warn!("Cannot remove temporary video directory {}: {e}", self.0.display());
        }
    }
}

#[cfg(unix)]
pub(super) fn copy_permissions(source: &Path, temp_output: &Path) -> Result<(), String> {
    let permissions = fs::metadata(source)
        .map_err(|e| format!("Cannot read input permissions {}: {e}", source.display()))?
        .permissions();
    fs::set_permissions(temp_output, permissions)
        .map_err(|e| format!("Cannot preserve permissions on {}: {e}", temp_output.display()))
}

#[derive(Clone, Copy)]
pub(super) enum Sidecar {
    Optimized,
    Cropped(VideoCroppingMechanism),
}

impl Sidecar {
    pub(super) fn path(self, source: &Path, index: usize) -> Result<PathBuf, String> {
        use std::hash::{DefaultHasher, Hash, Hasher};

        const MAX_COMPONENT_BYTES: usize = 255;
        let suffix = if index == 0 { String::new() } else { format!("_{index}") };
        let (original, ending) = match self {
            Self::Optimized => (source.file_name(), format!(".czkawka_optimized{suffix}.mp4")),
            Self::Cropped(mechanism) => {
                let label = match mechanism {
                    VideoCroppingMechanism::BlackBars => "blackbars",
                    VideoCroppingMechanism::StaticContent => "staticcontent",
                };
                let extension = source
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .ok_or_else(|| format!("Invalid video extension: {}", source.display()))?;
                (
                    source.file_stem(),
                    format!(".czkawka_cropped_{label}{suffix}.{extension}"),
                )
            }
        };
        let original = original.ok_or_else(|| "Input has no filename".to_string())?;
        let name = original.to_string_lossy();
        if name.len() + ending.len() <= MAX_COMPONENT_BYTES {
            return Ok(source.with_file_name(format!("{name}{ending}")));
        }
        // The tag distinguishes shared prefixes. Only hard_link decides whether a name is free.
        let mut hasher = DefaultHasher::new();
        original.hash(&mut hasher);
        let tag = format!("_{:016x}", hasher.finish());
        let space = MAX_COMPONENT_BYTES
            .checked_sub(ending.len() + tag.len())
            .ok_or_else(|| format!("Video extension too long: {}", source.display()))?;
        let (prefix, _) = name.split_at(name.floor_char_boundary(space));
        Ok(source.with_file_name(format!("{prefix}{tag}{ending}")))
    }

    pub(super) fn deliver(self, source: &Path, temp: &Path, stop_flag: &AtomicBool) -> Result<PathBuf, String> {
        for index in 0..10000 {
            if stop_flag.load(Ordering::Relaxed) {
                return Err(flc!("core_video_processing_stopped_by_user"));
            }
            let target = self.path(source, index)?;
            match fs::hard_link(temp, &target) {
                Ok(()) => return Ok(target),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(format!("Cannot save output {}: {e}", target.display())),
            }
        }
        Err("Cannot find an unused output filename".to_string())
    }
}

pub(super) fn matches_stream(stream: &Stream, candidate: &Stream) -> bool {
    stream.codec_type == candidate.codec_type
        && (stream.codec_type.as_deref() == Some("video") || stream.codec_name == candidate.codec_name)
        && stream.tags.as_ref().and_then(|t| t.language.as_ref())
            == candidate.tags.as_ref().and_then(|t| t.language.as_ref())
        && stream.disposition == candidate.disposition
}
