use super::*;

fn replica(f: &Fixture) -> io::Result<Plan> {
    build_plan_in_mode(&f.a, &f.b, Some(&f.c), MirrorMode::Replica)
}

#[test]
fn replica_copies_template_and_archives_every_old_type_without_modifying_b() {
    let f = fixture().unwrap();
    fs::create_dir_all(f.a.join("tree/nested")).unwrap();
    fs::create_dir_all(f.b.join("flat/empty")).unwrap();
    fs::write(f.a.join("tree/nested/old"), b"old subtree").unwrap();
    fs::write(f.a.join("flat"), b"old file").unwrap();
    fs::write(f.a.join("equal"), b"retain").unwrap();
    fs::write(f.a.join("changed"), b"aaaa").unwrap();
    fs::write(f.a.join("extra"), b"archive").unwrap();
    fs::write(f.b.join("tree"), b"new file").unwrap();
    fs::write(f.b.join("changed"), b"bbbb").unwrap();
    fs::write(f.b.join("equal"), b"retain").unwrap();
    fs::write(f.b.join("missing"), b"new contents").unwrap();

    let plan = replica(&f).unwrap();
    assert_eq!(plan.copy_files, ["changed", "missing", "tree"].map(PathBuf::from));
    assert_eq!(plan.unchanged, 1);
    let rows = plan.preview_rows();
    let saved = crate::flk!("folder_mirror_replica_preserve");
    let extra = crate::flk!("folder_mirror_archive_file");
    let replacement = crate::flk!("folder_mirror_replica_replace");
    assert!(
        rows.iter()
            .any(|row| row[0] == saved && row[1] == "A/changed" && row[3] == plan.source_hashes[Path::new("changed")])
    );
    assert!(rows.iter().any(|row| row[0] == replacement
        && row[1] == "B/changed"
        && row[3] == plan.template_hashes[Path::new("changed")]));
    assert!(rows.iter().any(|row| row[0] == extra && row[1] == "A/extra"));
    assert_eq!(
        plan.archive_files,
        ["changed", "extra", "flat", "tree/nested/old"].map(PathBuf::from)
    );
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
    let equal = EntryStamp::read(&f.a.join("equal")).unwrap();
    let report = apply(&plan, &[], &HashSet::new()).unwrap();
    assert!(report.replica_verified);
    assert!(equal.same_identity(&EntryStamp::read(&f.a.join("equal")).unwrap()));
    assert!(f.a.join("flat/empty").is_dir());
    assert_eq!(fs::read(f.a.join("tree")).unwrap(), b"new file");
    assert_eq!(fs::read(f.a.join("changed")).unwrap(), b"bbbb");
    assert_eq!(fs::read(f.a.join("missing")).unwrap(), b"new contents");
    assert!(!f.a.join("extra").exists());
    let backup = report.archive.join("files");
    for (path, data) in [
        ("flat", b"old file".as_slice()),
        ("changed", b"aaaa"),
        ("tree/nested/old", b"old subtree"),
        ("extra", b"archive"),
    ] {
        assert_eq!(fs::read(backup.join(path)).unwrap(), data);
    }
    let receipt: serde_json::Value =
        serde_json::from_reader(fs::File::open(report.archive.join("plan.json")).unwrap()).unwrap();
    assert_eq!(receipt["mode"], "replica");
    assert_ne!(
        receipt["source_blake3"]["changed"],
        receipt["template_blake3"]["changed"]
    );
    let journal = fs::read_to_string(report.archive.join("completed.jsonl")).unwrap();
    assert_eq!(journal.lines().count(), report.completed);
    assert!(journal.contains("copy_template"));
    let final_plan = replica(&f).unwrap();
    assert_eq!(plan.b_entries, final_plan.b_entries);
    assert_eq!(plan.template_hashes, final_plan.template_hashes);
    assert!(!final_plan.has_changes());
}

#[test]
fn stale_template_with_identical_size_and_time_or_protected_copy_is_refused_before_writing() {
    let f = fixture().unwrap();
    let template = f.b.join("missing");
    fs::write(&template, b"plan").unwrap();
    let plan = replica(&f).unwrap();
    assert!(apply(&plan, &[], &HashSet::from([f.a.join("missing")])).is_err());
    let modified = fs::metadata(&template).unwrap().modified().unwrap();
    fs::write(&template, b"edit").unwrap();
    fs::File::options()
        .write(true)
        .open(&template)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    assert!(apply(&plan, &[], &HashSet::new()).is_err());
    assert!(!f.a.join("missing").exists());
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn missing_protected_paths_are_resolved_through_existing_aliases() {
    let f = fixture().unwrap();
    fs::write(f.b.join("missing"), b"template").unwrap();
    let alias = f.a.parent().unwrap().join("alias");
    std::os::unix::fs::symlink(&f.a, &alias).unwrap();
    let plan = replica(&f).unwrap();
    let protected = alias.join("missing");
    assert!(apply(&plan, &[], &HashSet::from([protected.clone()])).is_err());
    assert!(apply(&plan, &[protected], &HashSet::new()).is_err());
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
    assert!(!f.a.join("missing").exists());
}

#[test]
fn late_arrival_at_copy_destination_is_preserved() {
    let f = fixture().unwrap();
    fs::write(f.b.join("file"), b"template").unwrap();
    let plan = replica(&f).unwrap();
    fs::write(f.a.join("file"), b"concurrent").unwrap();
    let archive = f.c.join("files");
    fs::create_dir(&archive).unwrap();
    assert!(copy_template(&plan, &archive, &f.b.join("file"), &f.a.join("file")).is_err());
    assert_eq!(fs::read(f.a.join("file")).unwrap(), b"concurrent");
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 1);
}

#[test]
fn substituted_staging_path_and_replaced_target_parent_are_refused_without_deleting_foreign_files() {
    let f = fixture().unwrap();
    let target_parent = f.a.join("folder");
    fs::create_dir(&target_parent).unwrap();
    let destination = target_parent.join("result");
    let plan = replica(&f).unwrap();
    let recovery_stamp = EntryStamp::read(&f.c).unwrap();
    let target_stamp = EntryStamp::read(&target_parent).unwrap();

    let stage = tempfile::NamedTempFile::new_in(&f.c).unwrap();
    let staged_path = stage.path().to_owned();
    fs::rename(&staged_path, f.c.join("displaced")).unwrap();
    fs::write(&staged_path, b"belongs to someone else").unwrap();
    assert!(publish_copy(&plan, stage, &destination, &target_stamp, &recovery_stamp).is_err());
    assert_eq!(fs::read(&staged_path).unwrap(), b"belongs to someone else");
    assert!(!destination.exists());

    let stage = tempfile::NamedTempFile::new_in(&f.c).unwrap();
    let staged_path = stage.path().to_owned();
    fs::rename(&target_parent, f.a.join("displaced-folder")).unwrap();
    fs::create_dir(&target_parent).unwrap();
    assert!(publish_copy(&plan, stage, &destination, &target_stamp, &recovery_stamp).is_err());
    assert!(!staged_path.exists());
    assert!(!destination.exists());
}

#[test]
fn final_verification_reports_drift_and_retains_the_recovery_journal() {
    let f = fixture().unwrap();
    fs::write(f.a.join("extra"), b"recover").unwrap();
    fs::write(f.b.join("copy"), b"read only").unwrap();
    let plan = build_plan_in_mode(&f.a, &f.b, None, MirrorMode::Replica).unwrap();
    let mut records = PathBuf::new();
    let error = apply_with_trash(&plan, &[], &HashSet::new(), |batch| {
        records = batch.parent().unwrap().to_owned();
        fs::rename(batch, f.c.join("trashed"))?;
        fs::write(f.a.join("copy"), b"late edit")
    })
    .err()
    .unwrap();
    assert!(error.to_string().contains("Replica verification failed"));
    assert!(error.to_string().contains("sent to Trash"));
    assert_eq!(fs::read(f.c.join("trashed/extra")).unwrap(), b"recover");
    assert!(records.join("completed.jsonl").is_file());
    assert_eq!(fs::read(f.b.join("copy")).unwrap(), b"read only");
}

#[test]
fn unreachable_template_or_changed_source_stops_without_making_a_copy() {
    let f = fixture().unwrap();
    let source = f.b.join("file");
    fs::write(&source, b"read only").unwrap();
    let plan = replica(&f).unwrap();
    fs::rename(&f.b, f.c.join("moved-template")).unwrap();
    assert!(apply(&plan, &[], &HashSet::new()).is_err());
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&f.a).unwrap().count(), 0);
    fs::rename(f.c.join("moved-template"), &f.b).unwrap();
    let stamp = fs::metadata(&source).unwrap().modified().unwrap();
    fs::write(&source, b"different").unwrap();
    fs::File::options()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    let files = f.c.join("files");
    fs::create_dir(&files).unwrap();
    assert!(copy_template(&plan, &files, &source, &f.a.join("file")).is_err());
    assert_eq!(fs::read_dir(&f.c).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&f.a).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn copy_from_read_only_template_and_recover_after_destination_permission_loss() {
    use std::os::unix::fs::PermissionsExt;

    let f = fixture().unwrap();
    let target = f.a.join("nested");
    let template = f.b.join("nested");
    fs::create_dir(&target).unwrap();
    fs::create_dir(&template).unwrap();
    fs::write(template.join("new"), b"original template").unwrap();
    fs::write(f.a.join("extra"), b"recover me").unwrap();
    fs::set_permissions(template.join("new"), fs::Permissions::from_mode(0o444)).unwrap();
    fs::set_permissions(&template, fs::Permissions::from_mode(0o555)).unwrap();
    let plan = replica(&f).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o555)).unwrap();
    let result = apply(&plan, &[], &HashSet::new());
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    if let Err(error) = result {
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("Stopped after 1 operations"));
        let records = fs::read_dir(&f.c).unwrap().next().unwrap().unwrap().path();
        assert_eq!(fs::read(records.join("files/extra")).unwrap(), b"recover me");
        assert_eq!(
            fs::read_to_string(records.join("completed.jsonl"))
                .unwrap()
                .lines()
                .count(),
            1
        );
        assert!(!target.join("new").exists());
        let retry = replica(&f).unwrap();
        assert!(apply(&retry, &[], &HashSet::new()).unwrap().replica_verified);
    } else {
        // Privileged test processes can still write to a mode-0555 directory.
        fs::File::options().write(true).open(template.join("new")).unwrap();
    }
    assert_eq!(fs::read(target.join("new")).unwrap(), b"original template");
    assert_eq!(
        fs::metadata(template.join("new")).unwrap().permissions().mode() & 0o777,
        0o444
    );
    fs::set_permissions(&template, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn replica_refuses_case_collisions_even_on_case_sensitive_volumes() {
    let f = fixture().unwrap();
    fs::write(f.a.join("Name"), b"one").unwrap();
    fs::write(f.b.join("name"), b"two").unwrap();
    assert!(replica(&f).unwrap_err().to_string().contains("collide"));
    let aliases = fixture().unwrap();
    fs::write(aliases.a.join("É"), b"composed").unwrap();
    fs::write(aliases.b.join("e\u{0301}"), b"decomposed").unwrap();
    assert!(replica(&aliases).unwrap_err().to_string().contains("collide"));
}

#[cfg(target_os = "macos")]
#[test]
fn nonempty_resource_forks_in_either_tree_stop_replication_before_writes() {
    use rustix::fs::{XattrFlags, removexattr, setxattr};

    let f = fixture().unwrap();
    fs::write(f.a.join("file"), b"old").unwrap();
    fs::write(f.b.join("file"), b"new").unwrap();
    let plan = replica(&f).unwrap();
    for path in [f.a.join("file"), f.b.join("file")] {
        setxattr(
            &path,
            "com.apple.ResourceFork",
            b"generated fork contents",
            XattrFlags::empty(),
        )
        .unwrap();
        let error = replica(&f).unwrap_err();
        assert!(error.to_string().contains("resource forks"), "{error}");
        assert!(apply(&plan, &[], &HashSet::new()).is_err());
        assert_eq!(fs::read_dir(&f.c).unwrap().count(), 0);
        assert_eq!(fs::read(f.a.join("file")).unwrap(), b"old");
        removexattr(&path, "com.apple.ResourceFork").unwrap();
    }
}

#[cfg(unix)]
#[test]
fn replica_rejects_links_special_files_and_linked_root_components() {
    use std::os::unix::{fs::symlink, net::UnixListener};
    let f = fixture().unwrap();
    let alias = f.a.parent().unwrap().join("alias");
    symlink(&f.b, &alias).unwrap();
    build_plan_in_mode(&f.a, &alias, Some(&f.c), MirrorMode::Replica).unwrap_err();
    fs::create_dir(f.b.join("subdir")).unwrap();
    build_plan_in_mode(&f.a, &alias.join("subdir"), Some(&f.c), MirrorMode::Replica).unwrap_err();
    let linked_file = f.b.join("linked");
    fs::write(f.a.join("outside"), b"same inode").unwrap();
    fs::hard_link(f.a.join("outside"), &linked_file).unwrap();
    assert!(replica(&f).unwrap_err().to_string().contains("Hard-linked"));
    fs::remove_file(linked_file).unwrap();
    let _socket = UnixListener::bind(f.b.join("socket")).unwrap();
    assert!(replica(&f).unwrap_err().to_string().contains("special files"));
}
