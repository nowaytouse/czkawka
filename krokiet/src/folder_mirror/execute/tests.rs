use super::{
    super::plan::{build_plan, build_plan_for},
    *,
};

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
    assert_eq!(
        fs::read_to_string(result.archive.join("files/old/deep/extra.jpg")).unwrap(),
        "archive me"
    );
    assert!(result.archive.join("plan.json").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(&result.archive).unwrap().permissions().mode() & 0o077, 0);
    }
    assert_eq!(
        fs::read_to_string(result.archive.join("completed.jsonl"))
            .unwrap()
            .lines()
            .count(),
        result.completed
    );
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
    assert_eq!(
        fs::read(path.join("extras/receipt")).unwrap(),
        b"Krokiet synthetic trash test"
    );
    rename_exclusive(&path, &f.c.join("restored")).unwrap();
    assert_eq!(
        fs::read(f.c.join("restored/extras/receipt")).unwrap(),
        b"Krokiet synthetic trash test"
    );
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
    let journal_dir = retained.parent().unwrap();
    assert!(
        error
            .to_string()
            .contains(&format!(r#"Check "{}" for"#, journal_dir.display()))
    );
    assert!(journal_dir.join("plan.json").is_file());
    assert!(journal_dir.join("completed.jsonl").is_file());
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
    fs::File::options()
        .write(true)
        .open(&changed)
        .unwrap()
        .set_modified(mtime)
        .unwrap();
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
    let receipt: serde_json::Value =
        serde_json::from_reader(fs::File::open(report.archive.join("plan.json")).unwrap()).unwrap();
    assert_eq!(
        receipt["source_blake3"]["picked/same.jpg"],
        receipt["template_blake3"]["layout/same.jpg"]
    );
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

mod replica;
