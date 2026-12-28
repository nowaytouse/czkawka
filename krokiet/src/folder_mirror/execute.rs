use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

use serde::Serialize;

use super::{
    Report,
    plan::{EntryKind, EntryStamp, MirrorMode, Plan, build_plan_in_mode, hash},
};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) fn check_volume(plan: &Plan) -> io::Result<()> {
    let same_volume = plan.a_root.device == plan.c_root.device
        && plan.a_entries.values().all(|entry| entry.device == plan.a_root.device);
    #[cfg(windows)]
    let same_volume = same_volume && plan.a.components().next() == plan.c.components().next();
    if !same_volume {
        return Err(io::Error::new(
            io::ErrorKind::CrossesDevices,
            "A and the archive must use the same filesystem; mounted volumes inside A are unsupported",
        ));
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(super) fn check_volume(_plan: &Plan) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Folder Mirror requires a platform with non-overwriting rename support",
    ))
}

pub(super) fn apply(plan: &Plan, reference_dirs: &[PathBuf], protected: &HashSet<PathBuf>) -> io::Result<Report> {
    apply_with_trash(plan, reference_dirs, protected, |path| {
        czkawka_core::common::fs_ops::trash_recovery_batch(path).map_err(io::Error::other)
    })
}

fn apply_with_trash(
    plan: &Plan,
    reference_dirs: &[PathBuf],
    protected: &HashSet<PathBuf>,
    trash_batch: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<Report> {
    let mut fresh = build_plan_in_mode(
        &plan.a,
        &plan.b,
        (!plan.grouped_trash).then_some(plan.c.as_path()),
        plan.mode,
    )?;
    // Sibling activity beside A does not affect a new, exclusively created Trash batch.
    if plan.grouped_trash && fresh.c_root.same_identity(&plan.c_root) {
        fresh.c_root = plan.c_root.clone();
    }
    if &fresh != plan {
        return Err(io::Error::other(
            "The folders changed after preview. Preview the new plan before applying it.",
        ));
    }
    if !plan.has_changes() {
        return Err(io::Error::other("The preview contains no operations to apply"));
    }
    check_safety(plan, reference_dirs, protected)?;

    let archive = create_archive(
        &plan.c,
        if plan.grouped_trash {
            ".krokiet-recovery-"
        } else {
            "krokiet-mirror-"
        },
    )?;
    let (files, batch_name) = if plan.grouped_trash && (!plan.archive_files.is_empty() || !plan.archive_dirs.is_empty())
    {
        let batch = create_archive(&archive, "C-Krokiet-")?;
        let name = batch
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| io::Error::other("Missing recovery batch name"))?
            .to_owned();
        (batch, Some(name))
    } else {
        let files = archive.join("files");
        make_directory(&files)?;
        (files, None)
    };
    let operations = operations(plan, &files);
    let mut completed = 0;
    let result = (|| -> io::Result<()> {
        let receipt = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(archive.join("plan.json"))?;
        serde_json::to_writer_pretty(
            &receipt,
            &serde_json::json!({
                "version": 2,
                "mode": plan.mode,
                "source": plan.a,
                "template": plan.b,
                "archive": archive,
                "trash_batch": batch_name,
                "operations": operations,
                "missing": plan.missing,
                "ambiguous": plan.ambiguous,
                "blocked": plan.blocked,
                "source_blake3": plan.source_hashes,
                "template_blake3": plan.template_hashes,
            }),
        )?;
        receipt.sync_all()?;
        let mut journal = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(archive.join("completed.jsonl"))?;
        let archive_stamp = EntryStamp::read(&archive)?;
        let files_stamp = EntryStamp::read(&files)?;
        for operation in &operations {
            ensure_root(&plan.a, &plan.a_root)?;
            ensure_root(&plan.c, &plan.c_root)?;
            ensure_root(&archive, &archive_stamp)?;
            ensure_root(&files, &files_stamp)?;
            perform_operation(operation, plan, &files)?;
            completed += 1;
            serde_json::to_writer(&mut journal, operation)?;
            journal.write_all(b"\n")?;
            journal.sync_data()?;
        }
        if batch_name.is_some() {
            ensure_root(&archive, &archive_stamp)?;
            ensure_root(&files, &files_stamp)?;
            trash_batch(&files).map_err(|error| {
                io::Error::other(format!(
                    "Could not send the batch to Trash: {error}. Recover it at {}",
                    recovery_path(&files)
                ))
            })?;
        }
        if plan.mode == MirrorMode::Replica {
            plan.verify_replica().map_err(|error| match &batch_name {
                Some(name) => io::Error::new(
                    error.kind(),
                    format!("{error}. Replaced and extra items were sent to Trash in {name}"),
                ),
                None => error,
            })?;
        }
        Ok(())
    })();
    result.map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Stopped after {completed} operations: {error}. Check {} for the plan and completed operations before retrying.",
                recovery_path(&archive)
            ),
        )
    })?;
    Ok(Report {
        replica_verified: plan.mode == MirrorMode::Replica,
        archive,
        trash_batch: batch_name,
        completed,
        missing: plan.missing.len(),
        unresolved: plan.blocked.len(),
    })
}

// Debug formatting doubles Windows separators, so a copied recovery path no longer opens.
// Keep escaping for ambiguous or non-Unicode names.
fn recovery_path(path: &Path) -> String {
    match path.to_str() {
        Some(text) if !text.chars().any(|c| c.is_control() || c == '"') => format!(r#""{text}""#),
        _ => format!("{path:?}"),
    }
}

fn create_archive(parent: &Path, prefix: &str) -> io::Result<PathBuf> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    Ok(builder.tempdir_in(parent)?.keep())
}

pub(super) fn check_safety(plan: &Plan, reference_dirs: &[PathBuf], protected: &HashSet<PathBuf>) -> io::Result<()> {
    check_volume(plan)?;
    check_references(plan, reference_dirs)?;
    check_protected(plan, protected)
}

fn check_references(plan: &Plan, reference_dirs: &[PathBuf]) -> io::Result<()> {
    for reference in reference_dirs {
        let reference = resolve_protection_path(reference)?;
        if overlaps(&plan.a, &reference) || (!plan.grouped_trash && overlaps(&plan.c, &reference)) {
            return Err(io::Error::other(format!(
                "A and the archive must be outside configured reference folders: {reference:?}"
            )));
        }
    }
    Ok(())
}

fn check_protected(plan: &Plan, protected: &HashSet<PathBuf>) -> io::Result<()> {
    for saved in protected {
        let canonical = resolve_protection_path(saved)?;
        let affected = plan
            .archive_files
            .iter()
            .chain(&plan.archive_dirs)
            .chain(&plan.create_dirs)
            .chain(&plan.copy_files)
            .chain(
                plan.move_files
                    .iter()
                    .flat_map(|item| [&item.source, &item.destination]),
            );
        if affected
            .into_iter()
            .any(|path| overlaps(&plan.a.join(path), &canonical))
            || (!plan.grouped_trash && overlaps(&plan.c, &canonical))
        {
            return Err(io::Error::other(format!(
                "The mirror plan would touch a protected path: {saved:?}"
            )));
        }
    }
    Ok(())
}

pub(crate) fn resolve_protection_path(path: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(path).map_err(|error| path_error(path, &error))?;
    for ancestor in absolute.ancestors() {
        match fs::canonicalize(ancestor) {
            Ok(canonical) => {
                let suffix = absolute.strip_prefix(ancestor).map_err(io::Error::other)?;
                if suffix.components().any(|part| !matches!(part, Component::Normal(_))) {
                    return Err(io::Error::other(format!("Cannot resolve protected path: {absolute:?}")));
                }
                return Ok(canonical.join(suffix));
            }
            Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {}
            Err(error) => return Err(path_error(path, &error)),
        }
    }
    Err(io::Error::other(format!("Cannot resolve protected path: {absolute:?}")))
}

pub(crate) fn overlaps(first: &Path, second: &Path) -> bool {
    if first.starts_with(second) || second.starts_with(first) {
        return true;
    }
    if cfg!(any(target_os = "macos", windows)) {
        let first = first.to_string_lossy().to_lowercase();
        let second = second.to_string_lossy().to_lowercase();
        return Path::new(&first).starts_with(&second) || Path::new(&second).starts_with(&first);
    }
    false
}

#[derive(Serialize)]
#[serde(tag = "operation", rename_all = "snake_case")]
enum Operation {
    ArchiveFile { source: PathBuf, destination: PathBuf },
    CreateFolder { destination: PathBuf },
    MoveFile { source: PathBuf, destination: PathBuf },
    ArchiveFolder { source: PathBuf, destination: PathBuf },
    CopyTemplate { source: PathBuf, destination: PathBuf },
}

fn operations(plan: &Plan, files: &Path) -> Vec<Operation> {
    let mut result = Vec::new();
    result.extend(plan.archive_files.iter().map(|path| Operation::ArchiveFile {
        source: plan.a.join(path),
        destination: files.join(path),
    }));
    let archive_dirs = plan.archive_dirs.iter().map(|path| Operation::ArchiveFolder {
        source: plan.a.join(path),
        destination: files.join(path),
    });
    if plan.mode == MirrorMode::Replica {
        result.extend(archive_dirs);
        result.extend(plan.create_dirs.iter().map(|path| Operation::CreateFolder {
            destination: plan.a.join(path),
        }));
        result.extend(plan.copy_files.iter().map(|path| Operation::CopyTemplate {
            source: plan.b.join(path),
            destination: plan.a.join(path),
        }));
        return result;
    }
    result.extend(plan.create_dirs.iter().map(|path| Operation::CreateFolder {
        destination: plan.a.join(path),
    }));
    result.extend(plan.move_files.iter().map(|item| Operation::MoveFile {
        source: plan.a.join(&item.source),
        destination: plan.a.join(&item.destination),
    }));
    result.extend(archive_dirs);
    result
}

fn perform_operation(operation: &Operation, plan: &Plan, archive: &Path) -> io::Result<()> {
    match operation {
        Operation::ArchiveFile { source, destination } | Operation::MoveFile { source, destination } => {
            let destination_root = if matches!(operation, Operation::ArchiveFile { .. }) {
                archive
            } else {
                &plan.a
            };
            ensure_parent(&plan.a, source, false)?;
            ensure_parent(destination_root, destination, destination_root == archive)?;
            check_source(plan, source, false)?;
            rename_exclusive(source, destination)
        }
        Operation::CopyTemplate { source, destination } => copy_template(plan, archive, source, destination),
        Operation::CreateFolder { destination } => {
            ensure_parent(&plan.a, destination, false)?;
            make_directory(destination).map_err(|error| path_error(destination, &error))
        }
        Operation::ArchiveFolder { source, destination } => {
            ensure_parent(&plan.a, source, false)?;
            ensure_parent(archive, destination, true)?;
            check_source(plan, source, true)?;
            // Never move a directory tree: a newly arrived file must stay where it is.
            ensure_directory(destination, true)?;
            remove_empty_directory(source).map_err(|error| path_error(source, &error))
        }
    }
}

fn copy_template(plan: &Plan, archive_files: &Path, source: &Path, destination: &Path) -> io::Result<()> {
    use std::io::{Read, Seek};

    ensure_root(&plan.b, &plan.b_root)?;
    ensure_parent(&plan.b, source, false)?;
    ensure_parent(&plan.a, destination, false)?;
    let relative = source.strip_prefix(&plan.b).map_err(io::Error::other)?;
    let stamp = &plan.b_entries[relative];
    let file = hash::open_for_hash(source).map_err(|error| path_error(source, &error))?;
    if hash::content_stamp(source, &file, plan.mode)? != *stamp {
        return Err(io::Error::other(format!(
            "Template file changed before copying: {source:?}"
        )));
    }
    let directory = archive_files
        .parent()
        .ok_or_else(|| io::Error::other("Missing recovery directory"))?;
    let recovery_stamp = EntryStamp::read(directory)?;
    let target_parent = destination
        .parent()
        .ok_or_else(|| path_error(destination, &io::Error::other("Missing target folder")))?;
    let target_stamp = EntryStamp::read(target_parent)?;
    let mut stage = tempfile::NamedTempFile::new_in(directory)?;
    let mut reader = (&file).take(stamp.len);
    io::copy(&mut reader, stage.as_file_mut()).map_err(|error| path_error(destination, &error))?;
    stage.as_file_mut().sync_all()?;
    stage.as_file_mut().rewind()?;
    if reader.limit() != 0
        || hash::content_stamp(source, &file, plan.mode)? != *stamp
        || EntryStamp::read(source)? != *stamp
        || czkawka_core::tools::duplicate::blake3_digest(stage.as_file_mut())? != plan.template_hashes[relative]
    {
        return Err(io::Error::other(format!(
            "Template copy differs from the preview: {source:?}"
        )));
    }
    publish_copy(plan, stage, destination, &target_stamp, &recovery_stamp)
}

fn publish_copy(
    plan: &Plan,
    stage: tempfile::NamedTempFile,
    destination: &Path,
    target_stamp: &EntryStamp,
    recovery_stamp: &EntryStamp,
) -> io::Result<()> {
    let (staged_file, mut temp_path) = stage.into_parts();
    // A swapped staging path belongs to someone else, including when cleanup would otherwise run.
    temp_path.disable_cleanup(true);
    let recovery = temp_path
        .parent()
        .ok_or_else(|| io::Error::other("Missing staging directory"))?;
    ensure_root(recovery, recovery_stamp)?;
    if hash::handle_stamp(&temp_path, &staged_file)? != EntryStamp::read(&temp_path)? {
        return Err(io::Error::other(format!(
            "Staging file changed before publication: {temp_path:?}"
        )));
    }
    temp_path.disable_cleanup(false);
    ensure_root(&plan.a, &plan.a_root)?;
    ensure_parent(&plan.a, destination, false)?;
    ensure_root(
        destination
            .parent()
            .ok_or_else(|| io::Error::other("Missing target directory"))?,
        target_stamp,
    )?;
    rename_exclusive(&temp_path, destination)?;
    temp_path.disable_cleanup(true);
    Ok(())
}

fn check_source(plan: &Plan, path: &Path, directory: bool) -> io::Result<()> {
    let relative = path.strip_prefix(&plan.a).map_err(io::Error::other)?;
    let expected = plan
        .a_entries
        .get(relative)
        .ok_or_else(|| io::Error::other("Source is absent from the preview"))?;
    let actual = EntryStamp::read(path).map_err(|error| path_error(path, &error))?;
    let unchanged = if directory {
        actual.kind == EntryKind::Directory && actual.same_identity(expected)
    } else {
        &actual == expected
    };
    if unchanged {
        if let Some(expected_hash) = plan.source_hashes.get(relative)
            && &hash::fingerprint(path, expected, plan.mode)? != expected_hash
        {
            return Err(io::Error::other(format!(
                "File contents changed after preview: {path:?}"
            )));
        }
        Ok(())
    } else {
        Err(io::Error::other(format!("Source changed after preview: {path:?}")))
    }
}

fn ensure_root(path: &Path, original: &EntryStamp) -> io::Result<()> {
    let actual = EntryStamp::read(path).map_err(|error| path_error(path, &error))?;
    if actual.kind == EntryKind::Directory && actual.same_identity(original) {
        Ok(())
    } else {
        Err(io::Error::other(format!("Root folder changed after preview: {path:?}")))
    }
}

fn ensure_parent(root: &Path, path: &Path, create: bool) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Destination has no parent folder"))?;
    let relative = parent.strip_prefix(root).map_err(io::Error::other)?;
    ensure_directory(root, false)?;
    let mut current = root.to_path_buf();
    for item in relative.components() {
        let Component::Normal(component) = item else {
            return Err(io::Error::other("Mirror paths must stay inside their designated roots"));
        };
        current.push(component);
        ensure_directory(&current, create)?;
    }
    Ok(())
}

fn ensure_directory(path: &Path, create: bool) -> io::Result<()> {
    match EntryStamp::read(path) {
        Ok(stamp) if stamp.kind == EntryKind::Directory => Ok(()),
        Ok(_) => Err(io::Error::other(format!("Expected a regular directory: {path:?}"))),
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
            make_directory(path).map_err(|error| path_error(path, &error))
        }
        Err(error) => Err(path_error(path, &error)),
    }
}

fn path_error(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{path:?}: {error}"))
}

fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    rename_no_replace(source, destination).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("Could not move {source:?} to {destination:?}: {error}"),
        )
    })
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename_no_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    let (source_dir, source_name) = open_parent(source)?;
    let (destination_dir, destination_name) = open_parent(destination)?;
    renameat_with(
        source_dir,
        source_name,
        destination_dir,
        destination_name,
        RenameFlags::NOREPLACE,
    )
    .map_err(io::Error::from)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn open_parent(path: &Path) -> io::Result<(rustix::fd::OwnedFd, &std::ffi::OsStr)> {
    use rustix::fs::{Mode, OFlags, open, openat};

    let parent = path.parent().ok_or_else(|| io::Error::other("Missing parent folder"))?;
    let name = path.file_name().ok_or_else(|| io::Error::other("Missing filename"))?;
    let mut components = parent.components();
    if components.next() != Some(Component::RootDir) {
        return Err(io::Error::other("Expected an absolute folder path"));
    }
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = open("/", flags, Mode::empty())?;
    for component in components {
        let Component::Normal(name) = component else {
            return Err(io::Error::other("Expected a normalized folder path"));
        };
        directory = openat(directory, name, flags, Mode::empty())?;
    }
    Ok((directory, name))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn make_directory(path: &Path) -> io::Result<()> {
    let (parent, name) = open_parent(path)?;
    rustix::fs::mkdirat(parent, name, rustix::fs::Mode::from_bits_truncate(0o777)).map_err(io::Error::from)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn remove_empty_directory(path: &Path) -> io::Result<()> {
    let (parent, name) = open_parent(path)?;
    rustix::fs::unlinkat(parent, name, rustix::fs::AtFlags::REMOVEDIR).map_err(io::Error::from)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn make_directory(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn remove_empty_directory(path: &Path) -> io::Result<()> {
    fs::remove_dir(path)
}

#[cfg(windows)]
fn rename_no_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    let wide = |path: &Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let source = wide(source);
    let destination = wide(destination);
    // SAFETY: Both buffers are valid NUL-terminated paths for the duration of the call.
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn rename_no_replace(_source: &Path, _destination: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Non-overwriting rename is unavailable",
    ))
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests;
