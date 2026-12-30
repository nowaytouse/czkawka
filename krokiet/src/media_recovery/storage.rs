use std::{
    fs::{self, File},
    io::{self, Seek, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::folder_mirror::{
    execute::{overlaps, resolve_protection_path},
    plan::{EntryKind, EntryStamp, MirrorMode, hash},
};

#[derive(Clone, Debug)]
pub(super) struct Root {
    path: PathBuf,
    entry: EntryStamp,
    directory: Arc<File>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Stamp {
    entry: EntryStamp,
    digest: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Operation {
    Copy,
    Move,
    Jpeg(blake3::Hash),
}

impl Root {
    pub(super) fn new(path: &Path) -> io::Result<Self> {
        if !cfg!(any(target_os = "linux", target_os = "macos")) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Secure media recovery is unavailable on this platform",
            ));
        }
        if !fs::symlink_metadata(path)?.is_dir() {
            return Err(io::Error::other("The root must be a regular directory, not a link"));
        }
        let path = fs::canonicalize(path)?;
        let entry = EntryStamp::read(&path)?;
        if entry.kind != EntryKind::Directory {
            return Err(io::Error::other("The root is not a directory"));
        }
        let directory = File::open(&path)?;
        if !hash::handle_stamp(&path, &directory)?.same_identity(&entry)
            || !EntryStamp::read(&path)?.same_identity(&entry)
        {
            return Err(io::Error::other("The root changed while opening"));
        }
        Ok(Self {
            path,
            entry,
            directory: Arc::new(directory),
        })
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn snapshot(&self, relative: &Path) -> io::Result<EntryStamp> {
        let (parent, name) = self.parent(relative, false)?;
        let file = open_file(&parent, &name)?;
        self.checked_entry(relative, &file)
    }

    pub(super) fn stamp(&self, relative: &Path) -> io::Result<Stamp> {
        let (parent, name) = self.parent(relative, false)?;
        let mut file = open_file(&parent, &name)?;
        self.make_stamp(relative, &mut file)
    }

    pub(super) fn apply(
        &self,
        relative: &Path,
        expected: &Stamp,
        destination: &Self,
        operation: Operation,
        references: &[PathBuf],
    ) -> io::Result<()> {
        crate::folder_mirror::with_protection(|protected| {
            if overlaps(&self.path, &destination.path) {
                return Err(io::Error::other("Source and destination folders must be separate"));
            }
            for path in references {
                let path = resolve_protection_path(path)?;
                if overlaps(&self.path, &path) || overlaps(&destination.path, &path) {
                    return Err(io::Error::other(format!(
                        "Source or destination overlaps a reference path: {path:?}"
                    )));
                }
            }
            let mut target = relative.to_path_buf();
            if matches!(operation, Operation::Jpeg(_)) {
                target.set_extension("jpg");
            }
            for path in protected {
                let path = resolve_protection_path(path)?;
                if overlaps(&self.path.join(relative), &path) || overlaps(&destination.path.join(&target), &path) {
                    return Err(io::Error::other(format!(
                        "Recovery would touch a protected path: {path:?}"
                    )));
                }
            }
            self.apply_checked(relative, expected, destination, operation)
        })
    }

    fn make_stamp(&self, relative: &Path, file: &mut File) -> io::Result<Stamp> {
        let path = self.path.join(relative);
        let entry = self.checked_entry(relative, file)?;
        let digest = digest(file)?;
        if hash::content_stamp(&path, file, MirrorMode::Replica)? != entry {
            return Err(io::Error::other("Source changed while reading"));
        }
        Ok(Stamp { entry, digest })
    }

    fn checked_entry(&self, relative: &Path, file: &File) -> io::Result<EntryStamp> {
        let entry = hash::content_stamp(&self.path.join(relative), file, MirrorMode::Replica)?;
        if entry.kind != EntryKind::File {
            return Err(io::Error::other("Only regular files are supported"));
        }
        #[cfg(any(unix, windows))]
        if entry.links != 1 {
            return Err(io::Error::other("Files with multiple hard links are not supported"));
        }
        Ok(entry)
    }

    fn apply_checked(
        &self,
        relative: &Path,
        expected: &Stamp,
        destination: &Self,
        operation: Operation,
    ) -> io::Result<()> {
        let (source_parent, source_name) = self.parent(relative, false)?;
        let mut source = open_file(&source_parent, &source_name)?;
        if self.make_stamp(relative, &mut source)? != *expected {
            return Err(io::Error::other("Source changed since scan"));
        }
        if operation == Operation::Move {
            let (target_parent, target_name) = destination.parent(relative, true)?;
            self.check_root()?;
            destination.check_root()?;
            verify_name(&source_parent, &source_name, &source, &self.path.join(relative))?;
            match rename_exclusive(&source_parent, &source_name, &target_parent, &target_name) {
                Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {}
                other => return other,
            }
        }
        self.publish(relative, expected, destination, operation, &mut source)
    }

    fn publish(
        &self,
        relative: &Path,
        expected: &Stamp,
        destination: &Self,
        operation: Operation,
        source: &mut File,
    ) -> io::Result<()> {
        let (source_parent, source_name) = self.parent(relative, false)?;
        let mut target = relative.to_path_buf();
        if matches!(operation, Operation::Jpeg(_)) {
            target.set_extension("jpg");
        }
        let (target_parent, target_name) = destination.parent(&target, true)?;
        let mut staged = Stage::new(&target_parent)?;
        let result = (|| {
            source.rewind()?;
            if !matches!(operation, Operation::Jpeg(_)) {
                io::copy(&mut *source, &mut staged.file)?;
            } else {
                let input = source.try_clone()?;
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    super::jpeg::reconstruct(input, &mut staged.file)
                }))
                .map_err(|_| io::Error::other(crate::flk!("recovery_decoder_failed")))??;
            }
            staged.file.flush()?;
            staged.file.sync_all()?;
            if let Operation::Jpeg(jpeg_hash) = operation {
                verify_official_jpeg(source, jpeg_hash)?;
            }
            if self.make_stamp(relative, source)? != *expected {
                return Err(io::Error::other("Source changed during recovery"));
            }
            verify_name(&source_parent, &source_name, source, &self.path.join(relative))?;
            let published_hash = match operation {
                Operation::Jpeg(jpeg_hash) => jpeg_hash.to_hex().to_string(),
                _ => expected.digest.clone(),
            };
            if digest(&mut staged.file)? != published_hash {
                return Err(io::Error::other("Staged bytes do not match the scan"));
            }
            // New backups are private; do not inherit execution or special permission bits.
            if let Ok(modified) = source.metadata()?.modified() {
                staged.file.set_modified(modified)?;
            }
            self.check_root()?;
            destination.check_root()?;
            let (fresh_parent, _) = destination.parent(&target, false)?;
            if !hash::handle_stamp(&destination.path.join(&target), &fresh_parent)?
                .same_identity(&hash::handle_stamp(&destination.path.join(&target), &target_parent)?)
            {
                return Err(io::Error::other("Destination folder changed during recovery"));
            }
            verify_name(
                &target_parent,
                &staged.name,
                &staged.file,
                &destination.path.join(&target),
            )?;
            rename_exclusive(&target_parent, &staged.name, &target_parent, &target_name)?;
            staged.published = true;
            Ok(())
        })();
        if !staged.published
            && let Err(cleanup) = staged.cleanup()
        {
            return Err(io::Error::other(format!(
                "Recovery failed: {}; temporary file could not be removed: {cleanup}",
                result
                    .err()
                    .map_or_else(|| "unknown error".into(), |error| error.to_string())
            )));
        }
        result?;
        if operation == Operation::Move {
            self.retire_copy(relative, expected, destination, |file| {
                czkawka_core::common::fs_ops::trash_recovery_batch(file).map_err(io::Error::other)
            })
            .map_err(|e| io::Error::other(crate::flk!("recovery_copied_only", error = e.to_string())))?;
        }
        Ok(())
    }

    // The cross-volume path has already published a verified copy. Never unlink the source
    // or undo the good copy on an error. Re-open both names before handing off to Trash.
    fn retire_copy(
        &self,
        relative: &Path,
        expected: &Stamp,
        destination: &Self,
        trash: impl FnOnce(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        if destination.stamp(relative)?.digest != expected.digest || self.stamp(relative)? != *expected {
            return Err(io::Error::other("Source or destination changed before moving to Trash"));
        }
        trash(&self.path.join(relative))
    }

    fn check_root(&self) -> io::Result<()> {
        if !EntryStamp::read(&self.path)?.same_identity(&self.entry)
            || !hash::handle_stamp(&self.path, &self.directory)?.same_identity(&self.entry)
        {
            return Err(io::Error::other("Root folder changed since scan"));
        }
        Ok(())
    }

    fn parent(&self, relative: &Path, create: bool) -> io::Result<(File, std::ffi::OsString)> {
        self.check_root()?;
        if relative.as_os_str().is_empty() || relative.components().any(|part| !matches!(part, Component::Normal(_))) {
            return Err(io::Error::other("A relative path must not escape its root"));
        }
        let mut parts = relative.components().peekable();
        let mut directory = self.directory.try_clone()?;
        let mut name = None;
        while let Some(part) = parts.next() {
            let Component::Normal(part) = part else {
                return Err(io::Error::other("A relative path must not escape its root"));
            };
            if parts.peek().is_none() {
                name = Some(part.to_os_string());
                break;
            }
            directory = open_directory(&directory, part, create)?;
            #[cfg(any(unix, windows))]
            if hash::handle_stamp(&self.path, &directory)?.device != self.entry.device {
                return Err(io::Error::other("Nested mounted volumes are not supported"));
            }
        }
        Ok((directory, name.ok_or_else(|| io::Error::other("Missing filename"))?))
    }
}

pub(super) fn verify_official_jpeg(source: &mut File, expected: blake3::Hash) -> io::Result<()> {
    source.rewind()?;
    let mut child = std::process::Command::new("djxl")
        .args(["-", "-", "--output_format=jpg", "--reconstruct_jpeg"])
        .stdin(std::process::Stdio::from(source.try_clone()?))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("Cannot run djxl for independent JPEG verification: {error}"),
            )
        })?;
    let mut output = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("Cannot read djxl output"))?;
    let mut hash = blake3::Hasher::new();
    let copied = io::copy(&mut output, &mut hash);
    drop(output);
    let status = child.wait()?;
    copied?;
    if !status.success() {
        return Err(io::Error::other(
            "Independent djxl JPEG verification failed; no output was published",
        ));
    }
    verify_decoder_digest(hash.finalize(), expected)
}

fn verify_decoder_digest(actual: blake3::Hash, expected: blake3::Hash) -> io::Result<()> {
    if actual != expected {
        return Err(io::Error::other(
            "JPEG decoder byte mismatch. Check djxl compatibility before retrying. No output was published.",
        ));
    }
    Ok(())
}

fn digest(file: &mut File) -> io::Result<String> {
    file.rewind()?;
    let result = czkawka_core::tools::duplicate::blake3_digest(&mut *file)?;
    file.rewind()?;
    Ok(result)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn open_directory(parent: &File, name: &std::ffi::OsStr, create: bool) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, mkdirat, openat};
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    match openat(parent, name, flags, Mode::empty()) {
        Ok(fd) => Ok(fd.into()),
        Err(rustix::io::Errno::NOENT) if create => {
            match mkdirat(parent, name, Mode::from_bits_truncate(0o755)) {
                Ok(()) | Err(rustix::io::Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
            Ok(openat(parent, name, flags, Mode::empty())?.into())
        }
        Err(error) => Err(error.into()),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn open_file(parent: &File, name: &std::ffi::OsStr) -> io::Result<File> {
    use rustix::fs::{Mode, OFlags, openat};
    Ok(openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?
    .into())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename_exclusive(
    source: &File,
    source_name: &std::ffi::OsStr,
    destination: &File,
    destination_name: &std::ffi::OsStr,
) -> io::Result<()> {
    rustix::fs::renameat_with(
        source,
        source_name,
        destination,
        destination_name,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .map_err(io::Error::from)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
struct Stage {
    parent: File,
    file: File,
    name: std::ffi::OsString,
    published: bool,
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl Stage {
    fn new(parent: &File) -> io::Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};

        use rustix::fs::{Mode, OFlags, openat};
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let saved_parent = parent.try_clone()?;
        for _ in 0..100 {
            let name = std::ffi::OsString::from(format!(
                ".krokiet-recovery-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            match openat(
                parent,
                &name,
                OFlags::CREATE | OFlags::EXCL | OFlags::RDWR | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::from_bits_truncate(0o600),
            ) {
                Ok(file) => {
                    return Ok(Self {
                        parent: saved_parent,
                        file: file.into(),
                        name,
                        published: false,
                    });
                }
                Err(rustix::io::Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Could not reserve a temporary recovery file",
        ))
    }
    fn cleanup(&self) -> io::Result<()> {
        verify_name(
            &self.parent,
            &self.name,
            &self.file,
            Path::new("temporary recovery file"),
        )?;
        rustix::fs::unlinkat(&self.parent, &self.name, rustix::fs::AtFlags::empty()).map_err(io::Error::from)
    }
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
#[path = "storage/tests.rs"]
mod tests;

fn verify_name(parent: &File, name: &std::ffi::OsStr, file: &File, path: &Path) -> io::Result<()> {
    let current = open_file(parent, name)?;
    if !hash::handle_stamp(path, &current)?.same_identity(&hash::handle_stamp(path, file)?) {
        return Err(io::Error::other("File was replaced during recovery"));
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn unsupported<T>() -> io::Result<T> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Secure media recovery is unavailable on this platform",
    ))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn open_directory(_: &File, _: &std::ffi::OsStr, _: bool) -> io::Result<File> {
    unsupported()
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn open_file(_: &File, _: &std::ffi::OsStr) -> io::Result<File> {
    unsupported()
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn rename_exclusive(_: &File, _: &std::ffi::OsStr, _: &File, _: &std::ffi::OsStr) -> io::Result<()> {
    unsupported()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
struct Stage {
    file: File,
    name: std::ffi::OsString,
    published: bool,
}
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
impl Stage {
    fn new(_: &File) -> io::Result<Self> {
        unsupported()
    }
    // The unsupported stub must keep the instance method used by the shared recovery path.
    #[expect(clippy::unused_self)]
    fn cleanup(&self) -> io::Result<()> {
        unsupported()
    }
}
