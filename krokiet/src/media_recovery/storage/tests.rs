use super::*;

fn roots() -> (tempfile::TempDir, Root, Root) {
    let dir = tempfile::tempdir().expect("create isolated recovery test roots");
    let source = dir.path().join("source");
    let destination = dir.path().join("destination");
    fs::create_dir(&source).expect("create isolated recovery test roots");
    fs::create_dir(&destination).expect("create isolated recovery test roots");
    (
        dir,
        Root::new(&source).expect("create isolated recovery test roots"),
        Root::new(&destination).expect("create isolated recovery test roots"),
    )
}

#[test]
fn copy_verifies_bytes_and_never_overwrites() {
    let (_dir, source, destination) = roots();
    fs::create_dir(source.path().join("nested")).unwrap();
    fs::write(source.path().join("nested/photo.avif"), b"original").unwrap();
    let relative = Path::new("nested/photo.avif");
    let stamp = source.stamp(relative).unwrap();
    source
        .apply_checked(relative, &stamp, &destination, Operation::Copy)
        .unwrap();
    assert_eq!(fs::read(destination.path().join(relative)).unwrap(), b"original");
    assert!(
        source
            .apply_checked(relative, &stamp, &destination, Operation::Copy)
            .is_err()
    );
    assert_eq!(fs::read(destination.path().join(relative)).unwrap(), b"original");
    assert_eq!(fs::read(source.path().join(relative)).unwrap(), b"original");
}

#[test]
fn move_keeps_bytes_and_removes_only_the_original_name() {
    let (_dir, source, destination) = roots();
    let relative = Path::new("one.jpg");
    fs::write(source.path().join(relative), b"photo").unwrap();
    let stamp = source.stamp(relative).unwrap();
    source
        .apply_checked(relative, &stamp, &destination, Operation::Move)
        .unwrap();
    assert!(!source.path().join(relative).exists());
    assert_eq!(fs::read(destination.path().join(relative)).unwrap(), b"photo");
}

#[test]
fn changed_sources_and_traversal_are_rejected() {
    let (_dir, source, destination) = roots();
    let relative = Path::new("one.jpg");
    fs::write(source.path().join(relative), b"old").unwrap();
    let stamp = source.stamp(relative).unwrap();
    fs::write(source.path().join(relative), b"new").unwrap();
    assert!(
        source
            .apply_checked(relative, &stamp, &destination, Operation::Copy)
            .is_err()
    );
    assert!(!destination.path().join(relative).exists());
    source.stamp(Path::new("../destination/one.jpg")).unwrap_err();
}

#[test]
fn symlinks_and_hardlinks_are_rejected() {
    use std::os::unix::fs::symlink;
    let (_dir, source, destination) = roots();
    fs::write(source.path().join("one.jpg"), b"photo").unwrap();
    symlink(source.path().join("one.jpg"), source.path().join("link.jpg")).unwrap();
    source.stamp(Path::new("link.jpg")).unwrap_err();
    fs::hard_link(source.path().join("one.jpg"), source.path().join("hard.jpg")).unwrap();
    source.stamp(Path::new("one.jpg")).unwrap_err();
    fs::create_dir(source.path().join("sub")).unwrap();
    fs::write(source.path().join("sub/two.jpg"), b"photo").unwrap();
    let stamp = source.stamp(Path::new("sub/two.jpg")).unwrap();
    symlink(source.path().join("sub"), destination.path().join("sub")).unwrap();
    assert!(
        source
            .apply_checked(Path::new("sub/two.jpg"), &stamp, &destination, Operation::Copy)
            .is_err()
    );
}
#[test]
fn cross_volume_retirement_requires_two_unchanged_copies_and_keeps_errors_recoverable() {
    let (_dir, source, destination) = roots();
    let relative = Path::new("test.png");
    let input = source.path().join(relative);
    let output = destination.path().join(relative);
    fs::write(&input, b"original").unwrap();
    let stamp = source.stamp(relative).unwrap();
    source
        .apply_checked(relative, &stamp, &destination, Operation::Copy)
        .unwrap();
    let denied = source.retire_copy(relative, &stamp, &destination, |path| {
        assert_eq!(path, input);
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    });
    assert_eq!(denied.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&output).unwrap(), b"original");
    assert_eq!(fs::read(&input).unwrap(), b"original");
    fs::write(&output, b"modified").unwrap();
    assert!(
        source
            .retire_copy(relative, &stamp, &destination, |_| panic!(
                "modified output must not retire the source"
            ))
            .is_err()
    );
    fs::write(&output, b"original").unwrap();
    fs::write(&input, b"modified").unwrap();
    assert!(
        source
            .retire_copy(relative, &stamp, &destination, |_| panic!(
                "changed source must not be retired"
            ))
            .is_err()
    );
}

#[test]
fn bad_jxl_never_publishes_or_leaves_a_staging_file() {
    let (_dir, source, destination) = roots();
    let relative = Path::new("damaged.jxl");
    fs::write(source.path().join(relative), b"broken").unwrap();
    let stamp = source.stamp(relative).unwrap();
    assert!(
        source
            .apply_checked(
                relative,
                &stamp,
                &destination,
                Operation::Jpeg(blake3::hash(b"expected"))
            )
            .is_err()
    );
    assert_eq!(fs::read_dir(destination.path()).unwrap().count(), 0);
    assert_eq!(fs::read(source.path().join(relative)).unwrap(), b"broken");
}

#[test]
fn verifies_decoder_bytes_for_both_lf_modes() -> io::Result<()> {
    let jpeg = include_bytes!("../../../tests/fixtures/gradient-q55-s0.jpg.fixture");
    let expected = blake3::hash(jpeg);
    let mut wrong = jpeg.to_vec();
    wrong[100] ^= 1;
    for data in [
        include_bytes!("../../../tests/fixtures/gradient-q55-s0-default.jxl.fixture").as_slice(),
        include_bytes!("../../../tests/fixtures/gradient-q55-s0-0.jxl.fixture").as_slice(),
    ] {
        let (_dir, source, dest) = roots();
        let relative = Path::new("sample.jxl");
        let input = source.path().join(relative);
        fs::write(&input, data)?;
        assert_eq!(super::super::jpeg::check(&input)?, Some(expected));
        verify_decoder_digest(expected, expected)?;
        let error = verify_decoder_digest(blake3::hash(&wrong), expected).unwrap_err();
        assert!(error.to_string().contains("djxl compatibility"));
        let decoded = std::process::Command::new("djxl")
            .args(["-", "-", "--output_format=jpg", "--reconstruct_jpeg"])
            .stdin(File::open(&input)?)
            .output();
        let decoded = match decoded {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                log::info!("Skipping the external JPEG comparison because djxl is unavailable");
                continue;
            }
            other => other?,
        };
        let stamp = source.stamp(relative)?;
        let target = dest.path().join("sample.jpg");
        let result = source.apply_checked(relative, &stamp, &dest, Operation::Jpeg(expected));
        if decoded.status.success() && decoded.stdout == jpeg.as_slice() {
            result?;
            assert_eq!(fs::read(target)?, jpeg.as_slice());
        } else {
            let error = result.unwrap_err();
            if decoded.status.success() {
                assert!(error.to_string().contains("djxl compatibility"));
            } else {
                assert!(error.to_string().contains("verification failed"));
            }
            assert!(!target.exists());
            assert_eq!(fs::read_dir(dest.path())?.count(), 0);
        }
        assert_eq!(fs::read(&input)?, data);
    }
    Ok(())
}
