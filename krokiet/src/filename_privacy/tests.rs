use std::os::unix::fs::{PermissionsExt, symlink};

use tempfile::TempDir;

use super::*;

struct Fixture {
    _temp: TempDir,
    folder: PathBuf,
    backup: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();
        let folder = base.join("upload");
        std_fs::create_dir(&folder).unwrap();
        Self {
            _temp: temp,
            folder,
            backup: base.join("private.json"),
        }
    }

    fn open(&self) -> Target {
        Target::open(&self.folder, &self.backup).unwrap()
    }

    fn sample(&self, relative: &str, data: &[u8]) {
        let path = self.folder.join(relative);
        std_fs::create_dir_all(path.parent().unwrap()).unwrap();
        std_fs::write(path, data).unwrap();
    }
}

#[test]
fn private_round_trip_hides_extensions_and_identical_contents_independently() {
    let f = Fixture::new();
    f.sample("mock key.txt", b"synthetic");
    f.sample("album/sample.photo.jpg", b"synthetic");
    let target = f.open();
    let plan = target.save(target.plan().unwrap()).unwrap();
    assert_eq!(plan.len(), 2);
    assert_eq!(plan.entries[0].blake3, plan.entries[1].blake3);
    assert_ne!(plan.entries[0].opaque, plan.entries[1].opaque);
    assert_eq!(std_fs::metadata(&f.backup).unwrap().mode() & 0o777, 0o600);
    assert_eq!(target.run(&plan, false).unwrap(), 2);
    for entry in &plan.entries {
        assert!(is_alias(&entry.opaque));
        assert_eq!(
            std_fs::read(f.folder.join(&entry.folder).join(&entry.opaque)).unwrap(),
            b"synthetic"
        );
    }
    drop(target);
    let target = f.open();
    let backup = target.load().unwrap();
    assert_eq!(target.run(&backup, true).unwrap(), 2);
    assert_eq!(target.run(&backup, true).unwrap(), 0);
    assert_eq!(std_fs::read(f.folder.join("mock key.txt")).unwrap(), b"synthetic");
    assert_eq!(
        std_fs::read(f.folder.join("album/sample.photo.jpg")).unwrap(),
        b"synthetic"
    );
}

#[test]
fn interrupted_hide_and_restore_recover_after_restart_without_progress_log() {
    let f = Fixture::new();
    f.sample("a", b"one");
    f.sample("b", b"two");
    let target = f.open();
    let plan = target.save(target.plan().unwrap()).unwrap();
    assert!(
        target
            .apply_entry(
                &plan.entries[0],
                target.verify(&plan.entries[0], true, false).unwrap(),
                false
            )
            .unwrap()
    );
    drop(target);
    let target = f.open();
    let plan = target.load().unwrap();
    assert_eq!(target.run(&plan, true).unwrap(), 1);
    assert_eq!(target.run(&plan, false).unwrap(), 2);
    assert!(
        target
            .apply_entry(
                &plan.entries[0],
                target.verify(&plan.entries[0], true, true).unwrap(),
                true
            )
            .unwrap()
    );
    drop(target);
    let target = f.open();
    assert_eq!(target.run(&target.load().unwrap(), true).unwrap(), 1);
}

#[test]
fn conflicts_tampered_content_and_same_bytes_replacement_are_preserved() {
    let f = Fixture::new();
    f.sample("a", b"one");
    f.sample("b", b"two");
    let target = f.open();
    let plan = target.save(target.plan().unwrap()).unwrap();
    let alias = f.folder.join(&plan.entries[1].opaque);
    std_fs::write(&alias, b"unrelated").unwrap();
    target.run(&plan, false).unwrap_err();
    assert_eq!(std_fs::read(&alias).unwrap(), b"unrelated");
    assert!(f.folder.join("a").exists());
    std_fs::remove_file(&alias).unwrap();
    target.run(&plan, false).unwrap();
    std_fs::write(f.folder.join("a"), b"new occupant").unwrap();
    target.run(&plan, true).unwrap_err();
    assert_eq!(std_fs::read(f.folder.join("a")).unwrap(), b"new occupant");
    std_fs::remove_file(f.folder.join("a")).unwrap();
    std_fs::write(&alias, b"changed").unwrap();
    target.run(&plan, true).unwrap_err();
    assert!(!f.folder.join("a").exists());
    std_fs::rename(&alias, f.folder.join("held")).unwrap();
    std_fs::write(&alias, b"two").unwrap();
    target.run(&plan, true).unwrap_err();
    assert_eq!(std_fs::read(&alias).unwrap(), b"two");
}

#[test]
fn restore_downloaded_copy_requires_relative_alias_and_full_content_match() {
    let f = Fixture::new();
    f.sample("album/private.txt", b"mock document");
    let source = f.open();
    let plan = source.save(source.plan().unwrap()).unwrap();
    source.run(&plan, false).unwrap();
    let fresh = Fixture::new();
    let alias = Path::new("album").join(&plan.entries[0].opaque);
    fresh.sample(alias.to_str().unwrap(), b"wrong bytes");
    let target = Target::open(&fresh.folder, &f.backup).unwrap();
    let backup = target.load().unwrap();
    target.run(&backup, true).unwrap_err();
    assert!(!fresh.folder.join("album/private.txt").exists());
    std_fs::copy(f.folder.join(&alias), fresh.folder.join(&alias)).unwrap();
    assert_eq!(target.run(&backup, true).unwrap(), 1);
    assert_eq!(target.run(&backup, true).unwrap(), 0);
    assert_eq!(
        std_fs::read(fresh.folder.join("album/private.txt")).unwrap(),
        b"mock document"
    );
}

#[test]
fn refuses_unsafe_backup_locations_paths_permissions_and_replaced_ancestors() {
    let f = Fixture::new();
    f.sample("sub/file", b"test");
    assert!(Target::open(&f.folder, &f.folder.join("manifest")).is_err());
    let target = f.open();
    assert!(target.guard([f.folder.join("sub/file")].into_iter()).is_err());
    assert!(
        target
            .guard([f.folder.parent().unwrap().to_owned()].into_iter())
            .is_err()
    );
    let plan = target.save(target.plan().unwrap()).unwrap();
    target.save(target.load().unwrap()).unwrap_err();
    std_fs::rename(f.folder.join("sub"), f.folder.join("moved")).unwrap();
    symlink(f.folder.join("moved"), f.folder.join("sub")).unwrap();
    target.run(&plan, false).unwrap_err();
    assert_eq!(std_fs::read(f.folder.join("moved/file")).unwrap(), b"test");
    let mut backup: Backup = serde_json::from_slice(&std_fs::read(&f.backup).unwrap()).unwrap();
    backup.plan.entries[0].original = "../outside".into();
    std_fs::write(&f.backup, serde_json::to_vec(&backup).unwrap()).unwrap();
    target.load().unwrap_err();
    backup.checksum = checksum(&backup.plan).unwrap();
    std_fs::write(&f.backup, serde_json::to_vec(&backup).unwrap()).unwrap();
    target.load().unwrap_err();
    std_fs::set_permissions(&f.backup, std_fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(target.load().unwrap_err().kind(), io::ErrorKind::InvalidData);
}

#[test]
fn refuses_symlinks_hardlinks_and_overlapping_runs_before_writing() {
    let f = Fixture::new();
    f.sample("sample", b"test");
    let target = f.open();
    assert!(Target::open(&f.folder, &f.backup).is_err());
    symlink(f.folder.join("sample"), f.folder.join("link")).unwrap();
    target.plan().unwrap_err();
    std_fs::remove_file(f.folder.join("link")).unwrap();
    std_fs::hard_link(f.folder.join("sample"), f.folder.join("hard")).unwrap();
    target.plan().unwrap_err();
    assert!(!f.backup.exists());
}

#[test]
fn alias_generator_retries_existing_and_planned_collisions() {
    let f = Fixture::new();
    let target = f.open();
    let digest = "0".repeat(64);
    let mut names = HashSet::new();
    let occupied = next_alias(&mut &[1; 32][..], &digest, &target.root, &mut names).unwrap();
    f.sample(&occupied, b"existing");
    names.clear();
    let reserved = next_alias(&mut &[2; 32][..], &digest, &target.root, &mut names).unwrap();
    let randomness = [[1; 32], [2; 32], [3; 32]].concat();
    let unique = next_alias(&mut randomness.as_slice(), &digest, &target.root, &mut names).unwrap();
    assert_ne!(unique, occupied);
    assert_ne!(unique, reserved);
    assert_eq!(std_fs::read(f.folder.join(occupied)).unwrap(), b"existing");
}

#[test]
fn fresh_files_and_protected_backup_folder_are_detected_before_renaming() {
    let f = Fixture::new();
    f.sample("before", b"first");
    let target = f.open();
    assert!(target.guard([f.backup.clone()].into_iter()).is_err());
    let plan = target.save(target.plan().unwrap()).unwrap();
    f.sample("late arrival.txt", b"new");
    target.run(&plan, false).unwrap_err();
    assert!(f.folder.join("before").exists());
    assert!(f.folder.join("late arrival.txt").exists());
}

#[test]
fn change_between_verification_and_rename_preserves_replacement() {
    let f = Fixture::new();
    f.sample("checked", b"data");
    let target = f.open();
    let plan = target.save(target.plan().unwrap()).unwrap();
    let entry = &plan.entries[0];
    let stamp = target.verify(entry, true, false).unwrap();
    std_fs::rename(f.folder.join("checked"), f.folder.join("held")).unwrap();
    f.sample("checked", b"data");
    target.apply_entry(entry, stamp, false).unwrap_err();
    assert!(!f.folder.join(&entry.opaque).exists());
}

#[test]
fn missing_or_replaced_backup_prevents_any_rename() {
    let f = Fixture::new();
    f.sample("sample", b"test");
    let target = f.open();
    let plan = target.plan().unwrap();
    target.run(&plan, false).unwrap_err();
    let plan = target.save(plan).unwrap();
    std_fs::rename(&f.backup, f.backup.with_extension("relocated")).unwrap();
    std_fs::write(&f.backup, b"unrelated backup").unwrap();
    target.run(&plan, false).unwrap_err();
    assert!(f.folder.join("sample").is_file());
}

#[cfg(target_os = "macos")]
#[test]
fn inherited_macos_acl_is_rejected_before_private_names_are_written() {
    let f = Fixture::new();
    f.sample("sensitive-name.txt", b"test");
    let backup_dir = f.backup.with_extension("directory");
    std_fs::create_dir(&backup_dir).unwrap();
    let status = std::process::Command::new("/bin/chmod")
        .args(["+a", "everyone allow read,file_inherit"])
        .arg(&backup_dir)
        .status()
        .unwrap();
    assert!(status.success());
    let backup = backup_dir.join("backup.json");
    let target = Target::open(&f.folder, &backup).unwrap();
    target.save(target.plan().unwrap()).unwrap_err();
    assert_eq!(std_fs::metadata(backup).unwrap().len(), 0);
    assert!(f.folder.join("sensitive-name.txt").exists());
}
