use std::{
    ffi::{OsStr, OsString},
    fs::{File, Metadata},
    io,
    os::unix::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Component, Path},
};

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, open, openat, renameat_with, statat};
use serde::{Deserialize, Serialize};

pub(super) fn invalid(reason: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Identity {
    device: u64,
    inode: u64,
}

impl Identity {
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
        }
    }
}

pub(super) fn absolute_dir(path: &Path) -> io::Result<(File, Vec<Identity>)> {
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(invalid(crate::flk!("privacy_err_absolute")));
    }
    let mut current = File::from(open("/", dir_flags(), Mode::empty())?);
    let mut ancestors = vec![Identity::of(&current.metadata()?)];
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(invalid(crate::flk!("privacy_err_folder_path")));
        };
        current = child_dir(&current, name)?;
        ancestors.push(Identity::of(&current.metadata()?));
    }
    Ok((current, ancestors))
}

pub(super) fn relative_dir(root: &File, path: &Path) -> io::Result<File> {
    let device = root.metadata()?.dev();
    let mut current = root.try_clone()?;
    for part in path.components() {
        let Component::Normal(name) = part else {
            return Err(invalid(crate::flk!("privacy_err_relative")));
        };
        current = child_dir(&current, name)?;
        if current.metadata()?.dev() != device {
            return Err(invalid(crate::flk!("privacy_err_mount")));
        }
    }
    Ok(current)
}

fn dir_flags() -> OFlags {
    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC
}

pub(super) fn child_dir(parent: &File, name: &OsStr) -> io::Result<File> {
    Ok(File::from(openat(parent, name, dir_flags(), Mode::empty())?))
}

pub(super) fn children(parent: &File) -> io::Result<Vec<OsString>> {
    let mut names = Vec::new();
    for item in Dir::read_from(parent)? {
        let item = item?;
        let name = item.file_name().to_bytes();
        if name != b"." && name != b".." {
            names.push(OsString::from_vec(name.to_vec()));
        }
    }
    names.sort_unstable();
    Ok(names)
}

pub(super) fn kind(parent: &File, name: &OsStr) -> io::Result<Option<FileType>> {
    match statat(parent, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => Ok(Some(FileType::from_raw_mode(stat.st_mode))),
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(super) fn regular(parent: &File, name: &OsStr) -> io::Result<File> {
    if kind(parent, name)? != Some(FileType::RegularFile) {
        return Err(invalid(crate::flk!("privacy_err_regular")));
    }
    let file = File::from(openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Err(invalid(crate::flk!("privacy_err_hardlink")));
    }
    Ok(file)
}

pub(super) fn create_backup(parent: &File, name: &OsStr) -> io::Result<File> {
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let file = File::from(openat(parent, name, flags, Mode::RUSR | Mode::WUSR)?);
    let meta = file.metadata()?;
    if !meta.is_file() || meta.nlink() != 1 || !private_permissions(&file)? {
        return Err(invalid(crate::flk!("privacy_err_permissions")));
    }
    Ok(file)
}

pub(super) fn private_permissions(file: &File) -> io::Result<bool> {
    if file.metadata()?.mode() & 0o077 != 0 {
        return Ok(false);
    }
    #[cfg(target_os = "macos")]
    {
        use std::{
            ffi::{c_int, c_void},
            os::fd::AsRawFd,
        };

        unsafe extern "C" {
            fn acl_get_fd(fd: c_int) -> *mut c_void;
            fn acl_free(acl: *mut c_void) -> c_int;
        }
        // Darwin ACL entries can grant access independently of the 0600 mode.
        // SAFETY: The file descriptor stays open throughout this call.
        let acl = unsafe { acl_get_fd(file.as_raw_fd()) };
        if acl.is_null() {
            let error = io::Error::last_os_error();
            return if error.kind() == io::ErrorKind::NotFound {
                Ok(true)
            } else {
                Err(error)
            };
        }
        // SAFETY: acl_get_fd returned this owned, non-null ACL, freed once here.
        if unsafe { acl_free(acl) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(false)
    }
    #[cfg(not(target_os = "macos"))]
    Ok(true)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    pub(super) identity: Identity,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    links: u64,
}

impl Stamp {
    pub(super) fn of(m: &Metadata) -> Self {
        Self {
            identity: Identity::of(m),
            size: m.size(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
            links: m.nlink(),
        }
    }
}

pub(super) fn fingerprint(parent: &File, name: &OsStr) -> io::Result<(Stamp, String)> {
    let file = regular(parent, name)?;
    let before = Stamp::of(&file.metadata()?);
    let digest = czkawka_core::tools::duplicate::blake3_digest(&file)?;
    if before != Stamp::of(&file.metadata()?) || before != Stamp::of(&regular(parent, name)?.metadata()?) {
        return Err(invalid(crate::flk!("privacy_err_changed")));
    }
    Ok((before, digest))
}

pub(super) fn rename(parent: &File, old: &OsStr, new: &OsStr) -> io::Result<()> {
    renameat_with(parent, old, parent, new, RenameFlags::NOREPLACE)?;
    parent.sync_all()
}

pub(super) fn valid_component(name: &OsStr) -> bool {
    let p = Path::new(name);
    p.file_name() == Some(name) && !name.as_bytes().contains(&0)
}
