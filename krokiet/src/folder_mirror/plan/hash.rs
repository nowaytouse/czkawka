use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use czkawka_core::tools::duplicate::blake3_digest;

use super::{EntryStamp, MirrorMode, Plan, PlannedMove, at, invalid};

impl Plan {
    pub(super) fn match_renamed_files(&mut self) -> io::Result<()> {
        let mut sources_by_size: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
        let mut destinations_by_size: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
        for path in std::mem::take(&mut self.archive_files) {
            sources_by_size.entry(self.a_entries[&path].len).or_default().push(path);
        }
        for path in std::mem::take(&mut self.missing) {
            destinations_by_size
                .entry(self.b_entries[&path].len)
                .or_default()
                .push(path);
        }
        for (size, sources) in sources_by_size {
            let Some(destinations) = destinations_by_size.remove(&size) else {
                self.archive_files.extend(sources);
                continue;
            };
            let source_groups = fingerprint_group(&self.a, sources, &self.a_entries, &mut self.source_hashes)?;
            let mut destination_groups =
                fingerprint_group(&self.b, destinations, &self.b_entries, &mut self.template_hashes)?;
            for (hash, mut sources) in source_groups {
                let Some(mut destinations) = destination_groups.remove(&hash) else {
                    self.archive_files.extend(sources);
                    continue;
                };
                if sources.len() == 1 && destinations.len() == 1 {
                    self.move_files.push(PlannedMove {
                        source: sources.remove(0),
                        destination: destinations.remove(0),
                    });
                } else {
                    self.ambiguous.extend(sources);
                    self.blocked.extend(destinations);
                }
            }
            self.missing.extend(destination_groups.into_values().flatten());
        }
        self.missing.extend(destinations_by_size.into_values().flatten());
        let (held_sources, held_destinations) = self.hold_unmatched_media();
        self.find_media_suggestions(&held_sources, &held_destinations)?;
        Ok(())
    }

    fn hold_unmatched_media(&mut self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let mut held_sources = Vec::new();
        let mut held_destinations = Vec::new();
        for images in [true, false] {
            let is_media = |path: &PathBuf| {
                if images {
                    return super::similarity::is_image(path);
                }
                path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| {
                    czkawka_core::common::consts::VIDEO_FILES_EXTENSIONS
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(ext))
                })
            };
            if self.archive_files.iter().any(is_media) && self.missing.iter().any(is_media) {
                let (held, rest): (Vec<_>, Vec<_>) =
                    std::mem::take(&mut self.archive_files).into_iter().partition(is_media);
                held_sources.extend(held.iter().cloned());
                self.ambiguous.extend(held);
                self.archive_files = rest;
                let (held, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.missing).into_iter().partition(is_media);
                held_destinations.extend(held.iter().cloned());
                self.blocked.extend(held);
                self.missing = rest;
            }
        }
        (held_sources, held_destinations)
    }

    pub(super) fn match_hash_group(&mut self, sources: Vec<PathBuf>, destinations: Vec<PathBuf>) -> io::Result<()> {
        let source_groups = fingerprint_group(&self.a, sources, &self.a_entries, &mut self.source_hashes)?;
        let mut destination_groups =
            fingerprint_group(&self.b, destinations, &self.b_entries, &mut self.template_hashes)?;

        for (hash, mut sources) in source_groups {
            let mut destinations = destination_groups.remove(&hash).unwrap_or_default();
            if sources.len() == 1 && destinations.len() == 1 {
                self.move_files.push(PlannedMove {
                    source: sources.remove(0),
                    destination: destinations.remove(0),
                });
            } else {
                self.ambiguous.extend(sources);
                self.blocked.extend(destinations);
            }
        }
        self.blocked.extend(destination_groups.into_values().flatten());
        Ok(())
    }
}

fn fingerprint_group(
    root: &Path,
    candidates: Vec<PathBuf>,
    stamps: &BTreeMap<PathBuf, EntryStamp>,
    hashes: &mut BTreeMap<PathBuf, String>,
) -> io::Result<BTreeMap<String, Vec<PathBuf>>> {
    let mut groups: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for relative in candidates {
        let path = root.join(&relative);
        let stamp = stamps
            .get(&relative)
            .ok_or_else(|| invalid(&path, "Hash candidate is absent from the scan"))?;
        let digest = fingerprint(&path, stamp, MirrorMode::Content)?;
        hashes.insert(relative.clone(), digest.clone());
        groups.entry(digest).or_default().push(relative);
    }
    Ok(groups)
}

pub(crate) fn fingerprint(path: &Path, expected: &EntryStamp, mode: MirrorMode) -> io::Result<String> {
    let file = at(path, open_for_hash(path))?;
    if &content_stamp(path, &file, mode)? != expected {
        return Err(invalid(path, "File changed before hashing"));
    }

    let mut reader = (&file).take(expected.len);
    let digest = at(path, blake3_digest(&mut reader))?;
    if reader.limit() != 0 || &content_stamp(path, &file, mode)? != expected || &EntryStamp::read(path)? != expected {
        return Err(invalid(path, "File changed while hashing"));
    }
    Ok(digest)
}

pub(crate) fn content_stamp(path: &Path, file: &File, mode: MirrorMode) -> io::Result<EntryStamp> {
    #[cfg(target_os = "macos")]
    if mode == MirrorMode::Replica {
        use rustix::io::Errno;
        match rustix::fs::fgetxattr(file, "com.apple.ResourceFork", &mut [0_u8; 1]) {
            Ok(0) | Err(Errno::NOATTR) => {}
            Ok(_) | Err(Errno::RANGE) => {
                return Err(invalid(
                    path,
                    "Nonempty macOS resource forks are unsupported in replica mode",
                ));
            }
            Err(error) => return at(path, Err(io::Error::from(error))),
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = mode;
    handle_stamp(path, file)
}

pub(crate) fn handle_stamp(path: &Path, file: &File) -> io::Result<EntryStamp> {
    #[cfg(windows)]
    let (metadata, device, inode, links) = super::windows_handle_metadata(path, file)?;
    #[cfg(not(windows))]
    let metadata = at(path, file.metadata())?;
    EntryStamp::from_metadata(
        path,
        &metadata,
        #[cfg(windows)]
        (device, inode, links),
    )
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(in crate::folder_mirror) fn open_for_hash(path: &Path) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, openat};

    let (parent, name) = super::super::execute::open_parent(path)?;
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    Ok(File::from(openat(parent, name, flags, Mode::empty())?))
}

#[cfg(windows)]
pub(in crate::folder_mirror) fn open_for_hash(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

    File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(in crate::folder_mirror) fn open_for_hash(_path: &Path) -> io::Result<File> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Secure mirror hashing is unavailable",
    ))
}
