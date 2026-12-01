use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use super::Report;
use super::plan::{EntryKind, EntryStamp, Plan, build_plan_for};

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) fn check_volume(plan: &Plan) -> io::Result<()> {
    let same_volume = plan.a_root.device == plan.c_root.device && plan.a_entries.values().all(|entry| entry.device == plan.a_root.device);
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

fn apply_with_trash(plan: &Plan, reference_dirs: &[PathBuf], protected: &HashSet<PathBuf>, trash_batch: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<Report> {
    let mut fresh = build_plan_for(&plan.a, &plan.b, (!plan.grouped_trash).then_some(plan.c.as_path()), plan.match_by_hash)?;
    // Sibling activity beside A does not affect a new, exclusively created Trash batch.
    if plan.grouped_trash && fresh.c_root.same_identity(&plan.c_root) {
        fresh.c_root = plan.c_root.clone();
    }
    if &fresh != plan {
        return Err(io::Error::other("The folders changed after preview. Preview the new plan before applying it."));
    }
    if !plan.has_changes() {
        return Err(io::Error::other("The preview contains no operations to apply"));
    }
    check_volume(plan)?;
    check_references(plan, reference_dirs)?;
    check_protected(plan, protected)?;

    let archive = create_archive(&plan.c, if plan.grouped_trash { ".krokiet-recovery-" } else { "krokiet-mirror-" })?;
    let (files, batch_name) = if plan.grouped_trash && (!plan.archive_files.is_empty() || !plan.archive_dirs.is_empty()) {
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
        let receipt = OpenOptions::new().write(true).create_new(true).open(archive.join("plan.json"))?;
        serde_json::to_writer_pretty(
            &receipt,
            &serde_json::json!({
                "version": 1,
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
        let mut journal = OpenOptions::new().write(true).create_new(true).open(archive.join("completed.jsonl"))?;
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
            trash_batch(&files).map_err(|error| io::Error::other(format!("Could not send the batch to Trash: {error}. Recover it at {files:?}")))?;
        }
        Ok(())
    })();
    result.map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("Stopped after {completed} operations: {error}. Check {archive:?} for the plan and completed operations before retrying."),
        )
    })?;
    Ok(Report {
        archive,
        trash_batch: batch_name,
        completed,
        missing: plan.missing.len(),
        unresolved: plan.blocked.len(),
    })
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

fn check_references(plan: &Plan, reference_dirs: &[PathBuf]) -> io::Result<()> {
    for reference in reference_dirs {
        let reference = match fs::canonicalize(reference) {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(path_error(reference, &error)),
        };
        if overlaps(&plan.a, &reference) || (!plan.grouped_trash && overlaps(&plan.c, &reference)) {
            return Err(io::Error::other(format!("A and the archive must be outside configured reference folders: {reference:?}")));
        }
    }
    Ok(())
}

fn check_protected(plan: &Plan, protected: &HashSet<PathBuf>) -> io::Result<()> {
    for saved in protected {
        let canonical = match fs::canonicalize(saved) {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => saved.clone(),
            Err(error) => return Err(path_error(saved, &error)),
        };
        let affected = plan
            .archive_files
            .iter()
            .chain(&plan.archive_dirs)
            .chain(&plan.create_dirs)
            .chain(plan.move_files.iter().flat_map(|item| [&item.source, &item.destination]));
        if affected.into_iter().any(|path| overlaps(&plan.a.join(path), &canonical)) || (!plan.grouped_trash && overlaps(&plan.c, &canonical)) {
            return Err(io::Error::other(format!("The mirror plan would touch a protected path: {saved:?}")));
        }
    }
    Ok(())
}

fn overlaps(first: &Path, second: &Path) -> bool {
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
}

fn operations(plan: &Plan, files: &Path) -> Vec<Operation> {
    let mut result = Vec::new();
    result.extend(plan.archive_files.iter().map(|path| Operation::ArchiveFile {
        source: plan.a.join(path),
        destination: files.join(path),
    }));
    result.extend(plan.create_dirs.iter().map(|path| Operation::CreateFolder { destination: plan.a.join(path) }));
    result.extend(plan.move_files.iter().map(|item| Operation::MoveFile {
        source: plan.a.join(&item.source),
        destination: plan.a.join(&item.destination),
    }));
    result.extend(plan.archive_dirs.iter().map(|path| Operation::ArchiveFolder {
        source: plan.a.join(path),
        destination: files.join(path),
    }));
    result
}

fn perform_operation(operation: &Operation, plan: &Plan, archive: &Path) -> io::Result<()> {
    match operation {
        Operation::ArchiveFile { source, destination } | Operation::MoveFile { source, destination } => {
            let destination_root = if matches!(operation, Operation::ArchiveFile { .. }) { archive } else { &plan.a };
            ensure_parent(&plan.a, source, false)?;
            ensure_parent(destination_root, destination, destination_root == archive)?;
            check_source(plan, source, false)?;
            rename_exclusive(source, destination)
        }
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

fn check_source(plan: &Plan, path: &Path, directory: bool) -> io::Result<()> {
    let relative = path.strip_prefix(&plan.a).map_err(io::Error::other)?;
    let expected = plan.a_entries.get(relative).ok_or_else(|| io::Error::other("Source is absent from the preview"))?;
    let actual = EntryStamp::read(path).map_err(|error| path_error(path, &error))?;
    let unchanged = if directory {
        actual.kind == EntryKind::Directory && actual.same_identity(expected)
    } else {
        &actual == expected
    };
    if unchanged {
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
    let parent = path.parent().ok_or_else(|| io::Error::other("Destination has no parent folder"))?;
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
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => make_directory(path).map_err(|error| path_error(path, &error)),
        Err(error) => Err(path_error(path, &error)),
    }
}

fn path_error(path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("{path:?}: {error}"))
}

fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    rename_no_replace(source, destination).map_err(|error| io::Error::new(error.kind(), format!("Could not move {source:?} to {destination:?}: {error}")))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn rename_no_replace(source: &Path, destination: &Path) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    let (source_dir, source_name) = open_parent(source)?;
    let (destination_dir, destination_name) = open_parent(destination)?;
    renameat_with(source_dir, source_name, destination_dir, destination_name, RenameFlags::NOREPLACE).map_err(io::Error::from)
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
    Err(io::Error::new(io::ErrorKind::Unsupported, "Non-overwriting rename is unavailable"))
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos", windows)))]
mod tests {
    use super::super::plan::build_plan;
    use super::*;

    struct Fixture {
        _temp: tempfile::TempDir,
        a: PathBuf,
        b: PathBuf,
        c: PathBuf,
    }

    fn fixture() -> io::Result<Fixture> {
        let temp = tempfile::tempdir()?;
        let base = fs::canonicalize(temp.path())?;
        let a = base.join("a");
        let b = base.join("b");
        let c = base.join("archive");
        for directory in [&a, &b, &c] {
            fs::create_dir(directory)?;
        }
        Ok(Fixture { _temp: temp, a, b, c })
    }

    #[test]
    fn mirrors_existing_names_and_archives_extras_with_recovery_record() {
        let f = fixture().unwrap();
        fs::create_dir_all(f.a.join("old/deep")).unwrap();
        fs::create_dir(f.a.join("empty-extra")).unwrap();
        fs::create_dir_all(f.b.join("new/empty")).unwrap();
        fs::write(f.a.join("same.jpg"), "A contents").unwrap();
        fs::write(f.b.join("same.jpg"), "different B contents").unwrap();
        fs::write(f.a.join("old/photo.jpg"), "source").unwrap();
        fs::write(f.b.join("new/photo.jpg"), "template").unwrap();
        fs::write(f.b.join("missing.jpg"), "do not copy").unwrap();
        fs::write(f.a.join("old/deep/extra.jpg"), "archive me").unwrap();

        let plan = build_plan(&f.a, &f.b, &f.c, false).unwrap();
        assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
        let result = apply(&plan, &[], &HashSet::new()).unwrap();
        assert_eq!(fs::read_to_string(f.a.join("same.jpg")).unwrap(), "A contents");
        assert_eq!(fs::read_to_string(f.a.join("new/photo.jpg")).unwrap(), "source");
        assert_eq!(fs::read_to_string(f.b.join("new/photo.jpg")).unwrap(), "template");
        assert!(!f.a.join("missing.jpg").exists());
        assert!(!f.a.join("old").exists());
        assert!(f.a.join("new/empty").is_dir());
        assert!(result.archive.join("files/empty-extra").is_dir());
        assert_eq!(fs::read_to_string(result.archive.join("files/old/deep/extra.jpg")).unwrap(), "archive me");
        assert!(result.archive.join("plan.json").is_file());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&result.archive).unwrap().permissions().mode() & 0o077, 0);
        }
        assert_eq!(fs::read_to_string(result.archive.join("completed.jsonl")).unwrap().lines().count(), result.completed);
        assert_eq!(result.missing, 1);
    }

    #[test]
    fn grouped_trash_contains_both_trees_and_respects_the_read_only_template() {
        let f = fixture().unwrap();
        let extra_paths = ["E/bbbb/cccc", "F/aaaa/gggg"];
        for name in extra_paths {
            let file = f.a.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, name).unwrap();
        }
        fs::write(f.b.join("missing"), "template").unwrap();
        let plan = build_plan_for(&f.a, &f.b, None, false).unwrap();
        assert!(plan.grouped_trash);
        assert!(f.a.join(extra_paths[0]).is_file());
        fs::write(f.a.parent().unwrap().join("unrelated sibling"), b"outside the plan").unwrap();
        let result = apply_with_trash(&plan, std::slice::from_ref(&f.b), &HashSet::new(), |batch| {
            assert!(batch.file_name().unwrap().to_str().unwrap().starts_with("C-Krokiet-"));
            fs::rename(batch, f.c.join(batch.file_name().unwrap()))
        })
        .unwrap();
        let batch = f.c.join(result.trash_batch.unwrap());
        for name in extra_paths {
            assert_eq!(fs::read_to_string(batch.join(name)).unwrap(), name);
            assert!(!f.a.join(name).exists());
        }
        assert_eq!(fs::read_dir(&f.c).unwrap().count(), 1);
        assert_eq!(fs::read_to_string(f.b.join("missing")).unwrap(), "template");
        assert!(result.archive.join("completed.jsonl").is_file());
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "uses the macOS Trash with a generated fixture"]
    fn grouped_trash_round_trip_on_macos() {
        let f = fixture().unwrap();
        fs::create_dir(f.a.join("extras")).unwrap();
        fs::write(f.a.join("extras/receipt"), b"Krokiet synthetic trash test").unwrap();
        let plan = build_plan_for(&f.a, &f.b, None, false).unwrap();
        let result = apply(&plan, &[], &HashSet::new()).unwrap();
        let batch = result.trash_batch.unwrap();
        let path = home::home_dir().unwrap().join(".Trash").join(batch);
        assert_eq!(fs::read(path.join("extras/receipt")).unwrap(), b"Krokiet synthetic trash test");
        rename_exclusive(&path, &f.c.join("restored")).unwrap();
        assert_eq!(fs::read(f.c.join("restored/extras/receipt")).unwrap(), b"Krokiet synthetic trash test");
    }

    #[test]
    fn trash_rejection_keeps_the_entire_batch_and_journal_recoverable() {
        let f = fixture().unwrap();
        fs::write(f.a.join("extra"), "recover").unwrap();
        let plan = build_plan_for(&f.a, &f.b, None, false).unwrap();
        let mut retained = PathBuf::new();
        let error = apply_with_trash(&plan, &[], &HashSet::new(), |batch| {
            retained = batch.to_owned();
            Err(io::Error::other("Trash unavailable"))
        })
        .err()
        .unwrap();
        assert!(error.to_string().contains(retained.to_str().unwrap()));
        assert_eq!(fs::read_to_string(retained.join("extra")).unwrap(), "recover");
        assert!(retained.parent().unwrap().join("plan.json").is_file());
    }

    #[test]
    fn stale_or_protected_plan_stops_before_any_writes() {
        let f = fixture().unwrap();
        fs::write(f.a.join("extra"), "do not move").unwrap();
        let plan = build_plan(&f.a, &f.b, &f.c, false).unwrap();
        assert!(apply(&plan, &[], &HashSet::from([f.a.join("extra")])).is_err());
        assert!(apply(&plan, std::slice::from_ref(&f.a), &HashSet::new()).is_err());
        fs::write(f.a.join("new-file"), "changed inventory").unwrap();
        assert!(apply(&plan, &[], &HashSet::new()).is_err());
        assert_eq!(fs::read_to_string(f.a.join("extra")).unwrap(), "do not move");
        assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
    }

    #[test]
    fn blake3_disambiguates_names_only_for_unique_matching_content() {
        let f = fixture().unwrap();
        for (root, path, bytes) in [
            (&f.a, "picked/same.jpg", b"match".as_slice()),
            (&f.a, "tie1/same.jpg", b"repeat".as_slice()),
            (&f.a, "tie2/same.jpg", b"repeat".as_slice()),
            (&f.a, "unmatched/same.jpg", b"source only".as_slice()),
            (&f.a, "old/unique.jpg", b"different A".as_slice()),
            (&f.b, "layout/same.jpg", b"match".as_slice()),
            (&f.b, "blocked/same.jpg", b"repeat".as_slice()),
            (&f.b, "new/unique.jpg", b"different B".as_slice()),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let names = build_plan(&f.a, &f.b, &f.c, false).unwrap();
        assert_eq!(names.move_files.len(), 1);
        assert!(names.source_hashes.is_empty());
        let hashed = build_plan(&f.a, &f.b, &f.c, true).unwrap();
        assert_eq!(hashed.move_files.len(), 2);
        assert_eq!(
            hashed.source_hashes.get(Path::new("picked/same.jpg")).unwrap(),
            hashed.template_hashes.get(Path::new("layout/same.jpg")).unwrap()
        );
        assert!(!hashed.source_hashes.contains_key(Path::new("old/unique.jpg")));
        assert_eq!(hashed.ambiguous.len(), 3);
        assert_eq!(hashed.blocked, [PathBuf::from("blocked/same.jpg")]);
        assert!(hashed.archive_files.is_empty());

        let changed = f.b.join("layout/same.jpg");
        let before = EntryStamp::read(&changed).unwrap();
        let mtime = fs::metadata(&changed).unwrap().modified().unwrap();
        fs::write(&changed, b"other").unwrap();
        fs::File::options().write(true).open(&changed).unwrap().set_modified(mtime).unwrap();
        assert_eq!(EntryStamp::read(&changed).unwrap(), before);
        assert!(apply(&hashed, &[], &HashSet::new()).is_err());
        assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
        assert_eq!(fs::read(f.a.join("picked/same.jpg")).unwrap(), b"match");

        fs::write(&changed, b"match").unwrap();
        let confirmed = build_plan(&f.a, &f.b, &f.c, true).unwrap();
        let report = apply(&confirmed, &[], &HashSet::new()).unwrap();
        assert_eq!(fs::read(f.a.join("layout/same.jpg")).unwrap(), b"match");
        assert_eq!(fs::read(f.a.join("tie1/same.jpg")).unwrap(), b"repeat");
        assert_eq!(fs::read(f.a.join("unmatched/same.jpg")).unwrap(), b"source only");
        let receipt: serde_json::Value = serde_json::from_reader(fs::File::open(report.archive.join("plan.json")).unwrap()).unwrap();
        assert_eq!(receipt["source_blake3"]["picked/same.jpg"], receipt["template_blake3"]["layout/same.jpg"]);
    }

    #[test]
    fn exclusive_move_cannot_clobber_an_existing_file() {
        let f = fixture().unwrap();
        let source = f.a.join("source");
        let target = f.c.join("target");
        fs::write(&source, "source").unwrap();
        fs::write(&target, "existing").unwrap();
        assert!(rename_no_replace(&source, &target).is_err());
        assert_eq!(fs::read_to_string(&source).unwrap(), "source");
        assert_eq!(fs::read_to_string(&target).unwrap(), "existing");
    }

    #[test]
    fn directory_with_a_late_arrival_is_never_removed() {
        let f = fixture().unwrap();
        let source = f.a.join("extra");
        fs::create_dir(&source).unwrap();
        let plan = build_plan(&f.a, &f.b, &f.c, false).unwrap();
        fs::write(source.join("new-file"), "keep it in A").unwrap();
        let operation = Operation::ArchiveFolder {
            source: source.clone(),
            destination: f.c.join("extra"),
        };
        assert!(perform_operation(&operation, &plan, &f.c).is_err());
        assert_eq!(fs::read_to_string(source.join("new-file")).unwrap(), "keep it in A");
        assert!(!f.c.join("extra/new-file").exists());
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn native_rename_refuses_a_symlink_in_the_destination_ancestry() {
        let f = fixture().unwrap();
        let source = f.a.join("source");
        fs::write(&source, "source").unwrap();
        std::os::unix::fs::symlink(&f.b, f.c.join("alias")).unwrap();
        assert!(rename_no_replace(&source, &f.c.join("alias/unexpected")).is_err());
        assert!(source.is_file());
        assert!(!f.b.join("unexpected").exists());
    }
}
