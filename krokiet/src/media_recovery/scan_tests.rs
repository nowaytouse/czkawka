use super::*;

#[test]
fn a_filter_does_not_lose_overlapping_features() {
    let item = Item::new(
        "a.avif".into(),
        Kind::Media(vec![Feature::AnimatedAlpha, Feature::HighBitDepth]),
        None,
    );
    assert!(item.visible(0) && item.visible(4) && item.visible(5) && item.visible(6));
    assert!(!item.visible(2) && !item.visible(3));
}

#[test]
fn cancelled_directory_scan_does_not_invent_actions() {
    let source = tempfile::tempdir().unwrap();
    fs::write(source.path().join("test.jpg"), b"invalid").unwrap();
    let preview = run(source.path(), false, &AtomicBool::new(true), |_| panic!("cancelled")).unwrap();
    assert_eq!(preview.checked, 0);
    assert!(preview.items.is_empty());
}

#[test]
#[ignore = "requires synthetic media, ExifTool, FFprobe and an isolated config folder"]
fn backup_scan_and_selective_recovery() {
    let fixtures = PathBuf::from(std::env::var_os("KROKIET_PROBE_FIXTURES").unwrap());
    assert!(std::env::var_os("CZKAWKA_CONFIG_PATH").is_some());
    assert!(std::env::var_os("CZKAWKA_CACHE_PATH").is_some());
    czkawka_core::common::config_cache_path::set_config_cache_path("Czkawka", "Krokiet");
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("source");
    let parent = root.join("2025/trip");
    let output = temp.path().join("output");
    fs::create_dir_all(&parent).unwrap();
    fs::create_dir(&output).unwrap();
    for name in ["opaque.jpg", "subtle.avif", "alpha.png", "ordinary.mp4"] {
        fs::copy(fixtures.join(name), parent.join(name)).unwrap();
    }
    for name in ["subtle.xmp", "subtle.avif.AAE", "opaque.xmp"] {
        fs::write(parent.join(name), b"synthetic").unwrap();
    }
    let stop = AtomicBool::new(false);
    let mut preview = run(&root, false, &stop, |_| {}).unwrap();
    assert_eq!(preview.checked, 4);
    assert_eq!(preview.items.len(), 4, "{:?}", preview.items);
    assert!(preview.items.iter().all(Item::selectable));
    assert_eq!(preview.items.iter().filter(|i| i.visible(2)).count(), 2);
    assert_eq!(preview.items.iter().filter(|i| i.visible(4)).count(), 1);
    assert_eq!(preview.items.iter().filter(|i| i.visible(5)).count(), 2);
    let destination = Root::new(&output).unwrap();
    for row in &mut preview.items {
        row.selected = row.visible(2) || row.visible(4);
    }
    preview.apply(&destination, false, &[], &stop, |_| {});
    for row in &preview.items {
        let original = root.join(&row.path);
        let target = output.join(&row.path);
        if row.visible(2) || row.visible(4) {
            assert!(matches!(row.finished, Some(Ok(()))), "{row:?}");
            assert_eq!(fs::read(original).unwrap(), fs::read(target).unwrap());
        } else {
            assert!(original.exists() && !target.exists());
        }
    }
    let mut single = run(&parent.join("alpha.png"), false, &stop, |_| {}).unwrap();
    assert_eq!(single.items.len(), 1);
    single.items[0].selected = true;
    single.apply(&destination, true, std::slice::from_ref(&root), &stop, |_| {});
    assert!(single.items[0].needs_review());
    assert!(parent.join("alpha.png").exists());
    assert!(!output.join("alpha.png").exists());

    let input = parent.join("photo.jxl");
    let original = fixtures.join("opaque.jpg");
    let encoded = std::process::Command::new("cjxl")
        .arg(&original)
        .arg(&input)
        .arg("--lossless_jpeg=1")
        .output()
        .unwrap();
    assert!(encoded.status.success());
    let initial = fs::read(&input).unwrap();
    fs::write(parent.join("photo.xmp"), b"sidecar").unwrap();
    let mut jxl = run(&root, true, &stop, |_| {}).unwrap();
    assert_eq!(jxl.items.len(), 2);
    for row in &mut jxl.items {
        row.selected = true;
    }
    jxl.apply(&destination, false, &[], &stop, |_| {});
    assert!(
        jxl.items.iter().all(|r| matches!(r.finished, Some(Ok(())))),
        "{:?}",
        jxl.items
    );
    assert_eq!(
        fs::read(output.join("2025/trip/photo.jpg")).unwrap(),
        fs::read(&original).unwrap()
    );
    assert_eq!(fs::read(output.join("2025/trip/photo.xmp")).unwrap(), b"sidecar");
    assert_eq!(fs::read(&input).unwrap(), initial);

    let mut again = run(&root, true, &stop, |_| {}).unwrap();
    for row in &mut again.items {
        row.selected = true;
    }
    again.apply(&destination, false, &[], &stop, |_| {});
    assert!(again.items.iter().all(Item::needs_review));
    assert_eq!(fs::read(&input).unwrap(), initial);
    assert_eq!(
        fs::read(output.join("2025/trip/photo.jpg")).unwrap(),
        fs::read(&original).unwrap()
    );
}
