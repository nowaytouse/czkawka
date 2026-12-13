mod fs;
#[cfg(test)]
mod tests;

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{self as std_fs, File},
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

use rustix::fs::FileType;
use serde::{Deserialize, Serialize};

use self::fs::{Identity, Stamp, absolute_dir, fingerprint, invalid, kind, relative_dir, valid_component};

const MAGIC: &str = "krokiet-filename-backup-v1";
const PREFIX: &str = "kp-";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    folder: PathBuf,
    original: String,
    opaque: String,
    identity: Identity,
    blake3: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Plan {
    format: String,
    root: Identity,
    entries: Vec<Entry>,
    #[serde(skip)]
    receipt: Option<Stamp>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Backup {
    checksum: String,
    plan: Plan,
}

pub(super) struct Target {
    root: File,
    root_id: Identity,
    path: PathBuf,
    backup_dir: File,
    backup_parent: PathBuf,
    backup_name: String,
}

impl Target {
    pub(super) fn open(root: &Path, backup: &Path) -> io::Result<Self> {
        let (root_dir, chain) = absolute_dir(root)?;
        if chain.len() < 2 {
            return Err(invalid(crate::flk!("privacy_err_root")));
        }
        let root_id = Identity::of(&root_dir.metadata()?);
        let backup_parent = backup
            .parent()
            .ok_or_else(|| invalid(crate::flk!("privacy_err_backup_folder")))?;
        let (backup_dir, parents) = absolute_dir(backup_parent)?;
        if parents.contains(&root_id) {
            return Err(invalid(crate::flk!("privacy_err_outside")));
        }
        let backup_name = backup
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or_else(|| invalid(crate::flk!("privacy_err_backup_name")))?
            .to_owned();
        root_dir
            .try_lock()
            .map_err(|error| io::Error::other(crate::flk!("privacy_err_lock", reason = error.to_string())))?;
        Ok(Self {
            root: root_dir,
            root_id,
            path: root.to_path_buf(),
            backup_dir,
            backup_parent: backup_parent.to_owned(),
            backup_name,
        })
    }

    pub(super) fn guard(&self, protected: impl Iterator<Item = PathBuf>) -> io::Result<()> {
        let (_, root_chain) = absolute_dir(&self.path)?;
        let (_, backup_chain) = absolute_dir(&self.backup_parent)?;
        let backup_id = Identity::of(&self.backup_dir.metadata()?);
        if root_chain.last() != Some(&self.root_id)
            || backup_chain.last() != Some(&backup_id)
            || backup_chain.contains(&self.root_id)
        {
            return Err(invalid(crate::flk!("privacy_err_target_changed")));
        }
        for blocked in protected {
            let mut existing = blocked.as_path();
            loop {
                match std_fs::canonicalize(existing) {
                    Ok(canonical) => {
                        let metadata = std_fs::metadata(&canonical)?;
                        let is_directory = metadata.is_dir();
                        let parent = if is_directory {
                            canonical.as_path()
                        } else {
                            canonical
                                .parent()
                                .ok_or_else(|| invalid(crate::flk!("privacy_err_invalid_protected")))?
                        };
                        let (_, ancestors) = absolute_dir(parent)?;
                        let blocked_id = Identity::of(&metadata);
                        let overlaps_root = ancestors.contains(&self.root_id)
                            || (existing == blocked && is_directory && root_chain.contains(&blocked_id));
                        let backup_protected = blocked == self.backup_parent.join(&self.backup_name)
                            || (existing == blocked && is_directory && backup_chain.contains(&blocked_id));
                        if overlaps_root || backup_protected {
                            return Err(invalid(crate::flk!("privacy_err_protected")));
                        }
                        break;
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        existing = existing
                            .parent()
                            .ok_or_else(|| invalid(crate::flk!("privacy_err_protection_path")))?;
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(())
    }

    pub(super) fn plan(&self) -> io::Result<Plan> {
        if kind(&self.backup_dir, self.backup_name.as_ref())?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                crate::flk!("privacy_err_backup_exists"),
            ));
        }
        let mut random = File::open("/dev/urandom")?;
        let mut entries = Vec::new();
        let mut aliases = HashSet::new();
        self.walk(|directory, folder, name| {
            let original = name
                .to_str()
                .ok_or_else(|| invalid(crate::flk!("privacy_err_utf8")))?
                .to_owned();
            if is_alias(&original) {
                return Err(invalid(crate::flk!("privacy_err_already_hidden")));
            }
            let (stamp, blake3) = fingerprint(directory, name)?;
            let opaque = next_alias(&mut random, &blake3, directory, &mut aliases)?;
            entries.push(Entry {
                folder: folder.to_owned(),
                original,
                opaque,
                identity: stamp.identity,
                blake3,
            });
            Ok(())
        })?;
        Ok(Plan {
            format: MAGIC.into(),
            root: self.root_id,
            entries,
            receipt: None,
        })
    }

    fn walk(&self, mut visit: impl FnMut(&File, &Path, &OsStr) -> io::Result<()>) -> io::Result<()> {
        let mut folders = vec![PathBuf::new()];
        let mut visited = HashSet::new();
        while let Some(folder) = folders.pop() {
            let directory = relative_dir(&self.root, &folder)?;
            let meta = directory.metadata()?;
            if !visited.insert((meta.dev(), meta.ino())) {
                return Err(invalid(crate::flk!("privacy_err_mount")));
            }
            for name in fs::children(&directory)? {
                match kind(&directory, &name)? {
                    Some(FileType::Directory) => folders.push(folder.join(name)),
                    Some(FileType::RegularFile) => visit(&directory, &folder, &name)?,
                    _ => return Err(invalid(crate::flk!("privacy_err_symlink"))),
                }
            }
        }
        Ok(())
    }

    fn check_layout(&self, plan: &Plan, finished: bool) -> io::Result<()> {
        let mut allowed = HashSet::new();
        for entry in &plan.entries {
            allowed.insert(entry.folder.join(&entry.opaque));
            if !finished {
                allowed.insert(entry.folder.join(&entry.original));
            }
        }
        let mut count = 0;
        self.walk(|_, folder, name| {
            count += 1;
            if !allowed.contains(&folder.join(name)) {
                return Err(invalid(crate::flk!("privacy_err_tree_changed")));
            }
            Ok(())
        })?;
        if count != plan.len() {
            return Err(invalid(crate::flk!("privacy_err_tree_changed")));
        }
        Ok(())
    }

    pub(super) fn save(&self, plan: Plan) -> io::Result<Plan> {
        let mut backup = Backup {
            checksum: checksum(&plan)?,
            plan,
        };
        let mut writer = fs::create_backup(&self.backup_dir, self.backup_name.as_ref())?;
        serde_json::to_writer(&mut writer, &backup)?;
        writer.flush()?;
        writer.sync_all()?;
        self.backup_dir.sync_all()?;
        backup.plan.receipt = Some(Stamp::of(&writer.metadata()?));
        Ok(backup.plan)
    }

    pub(super) fn load(&self) -> io::Result<Plan> {
        let reader = fs::regular(&self.backup_dir, self.backup_name.as_ref())?;
        if !fs::private_permissions(&reader)? {
            return Err(invalid(crate::flk!("privacy_err_permissions")));
        }
        let before = Stamp::of(&reader.metadata()?);
        let mut backup: Backup = serde_json::from_reader(io::BufReader::new(&reader))?;
        if Stamp::of(&reader.metadata()?) != before {
            return Err(invalid(crate::flk!("privacy_err_backup_changed")));
        }
        if backup.plan.format != MAGIC || checksum(&backup.plan)? != backup.checksum {
            return Err(invalid(crate::flk!("privacy_err_checksum")));
        }
        backup.plan.validate()?;
        backup.plan.receipt = Some(before);
        Ok(backup.plan)
    }

    pub(super) fn run(&self, plan: &Plan, restore: bool) -> io::Result<usize> {
        let receipt = plan
            .receipt
            .ok_or_else(|| invalid(crate::flk!("privacy_err_backup_changed")))?;
        self.verify_backup(receipt)?;
        let same_tree = self.root_id == plan.root;
        if !restore && !same_tree {
            return Err(invalid(crate::flk!("privacy_err_source_root")));
        }
        if !restore {
            self.check_layout(plan, false)?;
        }
        let verified = plan
            .entries
            .iter()
            .map(|entry| {
                self.verify(entry, same_tree, restore)
                    .map_err(|error| entry.error(&error))
            })
            .collect::<io::Result<Vec<_>>>()?;
        let mut changed = 0;
        for (entry, stamp) in plan.entries.iter().zip(verified) {
            self.verify_backup(receipt)?;
            changed += usize::from(
                self.apply_entry(entry, stamp, restore)
                    .map_err(|error| entry.error(&error))?,
            );
        }
        if !restore {
            self.check_layout(plan, true)?;
        }
        Ok(changed)
    }

    fn verify_backup(&self, receipt: Stamp) -> io::Result<()> {
        let backed_up = fs::regular(&self.backup_dir, self.backup_name.as_ref()).and_then(|file| file.metadata())?;
        if Stamp::of(&backed_up) != receipt {
            return Err(invalid(crate::flk!("privacy_err_backup_changed")));
        }
        Ok(())
    }

    fn verify(&self, entry: &Entry, same_tree: bool, restore: bool) -> io::Result<Stamp> {
        let (directory, name, _, _) = self.locate(entry, restore)?;
        let (stamp, digest) = fingerprint(&directory, name)?;
        if (same_tree && stamp.identity != entry.identity) || digest != entry.blake3 {
            return Err(invalid(crate::flk!("privacy_err_mismatch")));
        }
        Ok(stamp)
    }

    fn apply_entry(&self, entry: &Entry, verified: Stamp, restore: bool) -> io::Result<bool> {
        let (directory, name, dest, pending) = self.locate(entry, restore)?;
        if Stamp::of(&fs::regular(&directory, name)?.metadata()?) != verified {
            return Err(invalid(crate::flk!("privacy_err_changed")));
        }
        if pending {
            fs::rename(&directory, name, dest)?;
        }
        Ok(pending)
    }

    fn locate<'a>(&self, entry: &'a Entry, restore: bool) -> io::Result<(File, &'a OsStr, &'a OsStr, bool)> {
        let directory = relative_dir(&self.root, &entry.folder)?;
        let (source, dest) = if restore {
            (&entry.opaque, &entry.original)
        } else {
            (&entry.original, &entry.opaque)
        };
        let source = OsStr::new(source);
        let dest = OsStr::new(dest);
        let (name, pending) = match (kind(&directory, source)?, kind(&directory, dest)?) {
            (Some(FileType::RegularFile), None) => (source, true),
            (None, Some(FileType::RegularFile)) => (dest, false),
            _ => return Err(invalid(crate::flk!("privacy_err_conflict"))),
        };
        Ok((directory, name, dest, pending))
    }
}

impl Entry {
    fn error(&self, error: &io::Error) -> io::Error {
        io::Error::new(
            error.kind(),
            crate::flk!(
                "privacy_err_item",
                name = self.opaque.as_str(),
                reason = error.to_string()
            ),
        )
    }
}

impl Plan {
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    fn validate(&self) -> io::Result<()> {
        let mut paths = HashSet::new();
        for entry in &self.entries {
            if !entry
                .folder
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
                || !valid_component(entry.original.as_ref())
                || is_alias(&entry.original)
                || !is_alias(&entry.opaque)
                || entry.blake3.len() != 64
                || !entry.blake3.bytes().all(|b| b.is_ascii_hexdigit())
                || !paths.insert(entry.folder.join(&entry.original))
                || !paths.insert(entry.folder.join(&entry.opaque))
            {
                return Err(invalid(crate::flk!("privacy_err_invalid_entry")));
            }
        }
        Ok(())
    }
}

fn checksum(plan: &Plan) -> io::Result<String> {
    czkawka_core::tools::duplicate::blake3_digest(serde_json::to_vec(plan)?.as_slice())
}

fn is_alias(name: &str) -> bool {
    name.strip_prefix(PREFIX)
        .is_some_and(|token| token.len() == 32 && token.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn next_alias(random: &mut impl Read, digest: &str, dir: &File, generated: &mut HashSet<String>) -> io::Result<String> {
    let mut seed = [0; 96];
    seed[32..].copy_from_slice(digest.as_bytes());
    for _ in 0..32 {
        random.read_exact(&mut seed[..32])?;
        let token = czkawka_core::tools::duplicate::blake3_digest(&seed[..])?;
        let name = format!("{PREFIX}{token:.32}");
        if kind(dir, name.as_ref())?.is_none() && generated.insert(name.clone()) {
            return Ok(name);
        }
    }
    Err(invalid(crate::flk!("privacy_err_allocate")))
}
