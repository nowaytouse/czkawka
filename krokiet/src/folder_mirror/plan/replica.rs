use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

use super::{
    EntryKind, EntryStamp, MirrorMode, Plan, at, build_plan_in_mode, check_case_collisions, hash, invalid,
    is_recovery_directory,
};

pub(super) fn check_selected_roots(a: &Path, b: &Path, archive: Option<&Path>) -> io::Result<()> {
    for path in [Some(a), Some(b), archive].into_iter().flatten() {
        if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
            return Err(invalid(
                path,
                "Choose an absolute folder without parent-directory components",
            ));
        }
        for ancestor in path.ancestors() {
            if is_recovery_directory(ancestor) || EntryStamp::read(ancestor)?.kind != EntryKind::Directory {
                return Err(invalid(ancestor, "Choose a normal folder outside recovery records"));
            }
        }
    }
    for root in [a, b] {
        let parent = root
            .parent()
            .ok_or_else(|| invalid(root, "Select a folder below the filesystem root"))?;
        #[cfg(any(unix, windows))]
        if EntryStamp::read(root)?.device != EntryStamp::read(parent)?.device {
            return Err(invalid(root, "Select a folder below the volume root"));
        }
    }
    if let Some(home) = home::home_dir().and_then(|home| fs::canonicalize(home).ok())
        && home.starts_with(at(a, fs::canonicalize(a))?)
    {
        return Err(invalid(a, "Select a target below or outside the home folder"));
    }
    Ok(())
}

impl Plan {
    pub(super) fn classify_replica(&mut self) -> io::Result<()> {
        check_case_collisions(
            &self.a,
            self.a_entries.keys().chain(self.b_entries.keys()).map(PathBuf::as_path),
        )?;
        self.source_hashes = file_manifest(&self.a, &self.a_entries)?;
        self.template_hashes = file_manifest(&self.b, &self.b_entries)?;
        for (path, entry) in &self.a_entries {
            let expected = self.b_entries.get(path);
            if expected.is_some_and(|other| other.kind == entry.kind)
                && (entry.kind == EntryKind::Directory || self.source_hashes[path] == self.template_hashes[path])
            {
                self.unchanged += usize::from(entry.kind == EntryKind::File);
            } else {
                match entry.kind {
                    EntryKind::File => self.archive_files.push(path.clone()),
                    EntryKind::Directory => self.archive_dirs.push(path.clone()),
                }
            }
        }
        for (path, entry) in &self.b_entries {
            if !self.a_entries.contains_key(path) {
                check_absent(&self.a.join(path))?;
            }
            match entry.kind {
                EntryKind::File if self.source_hashes.get(path) != self.template_hashes.get(path) => {
                    self.copy_files.push(path.clone());
                }
                EntryKind::Directory
                    if !self
                        .a_entries
                        .get(path)
                        .is_some_and(|other| other.kind == EntryKind::Directory) =>
                {
                    self.create_dirs.push(path.clone());
                }
                _ => {}
            }
        }
        self.create_dirs.sort_by_key(|path| path.components().count());
        self.archive_dirs
            .sort_by_key(|path| std::cmp::Reverse(path.components().count()));
        Ok(())
    }

    pub(in crate::folder_mirror) fn verify_replica(&self) -> io::Result<()> {
        let fresh = build_plan_in_mode(
            &self.a,
            &self.b,
            (!self.grouped_trash).then_some(self.c.as_path()),
            MirrorMode::Replica,
        )?;
        if !fresh.a_root.same_identity(&self.a_root)
            || !fresh.c_root.same_identity(&self.c_root)
            || fresh.b_root != self.b_root
            || fresh.b_entries != self.b_entries
            || fresh.template_hashes != self.template_hashes
            || fresh.has_changes()
        {
            return Err(io::Error::other(
                "Replica verification failed. A or the read-only template changed; review a fresh preview.",
            ));
        }
        Ok(())
    }
}

fn check_absent(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(invalid(path, "Destination aliases an existing name")),
        Err(error) if matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(()),
        Err(error) => at(path, Err(error)),
    }
}

fn file_manifest(root: &Path, entries: &BTreeMap<PathBuf, EntryStamp>) -> io::Result<BTreeMap<PathBuf, String>> {
    entries
        .iter()
        .filter(|(_, entry)| entry.kind == EntryKind::File)
        .map(|(relative, stamp)| {
            let path = root.join(relative);
            #[cfg(any(unix, windows))]
            if stamp.links != 1 {
                return Err(invalid(&path, "Hard-linked files are unsupported in replica mode"));
            }
            Ok((relative.clone(), hash::fingerprint(&path, stamp, MirrorMode::Replica)?))
        })
        .collect()
}
