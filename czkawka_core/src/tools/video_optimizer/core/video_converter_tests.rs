use super::*;
use crate::tools::video_optimizer::{NoiseReductionMethod, VideoCodec};

#[test]
fn protects_original_and_existing_outputs() {
    if VideoTool::Ffmpeg.command().is_err() || VideoTool::Ffprobe.command().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("sample.mp4");
    let status = VideoTool::Ffmpeg
        .command()
        .unwrap()
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=size=64x64:rate=5:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:duration=1",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-c:v",
            "mpeg4",
            "-c:a",
            "aac",
        ])
        .arg(&input)
        .status()
        .unwrap();
    assert!(status.success());
    let original = fs::read(&input).unwrap();
    let existing = dir.path().join("sample.mp4.czkawka_optimized.mp4");
    fs::write(&existing, b"existing").unwrap();
    let params = VideoTranscodeFixParams {
        codec: VideoCodec::H264,
        hardware_encoder: HardwareEncoder::None,
        quality: 23,
        fail_if_not_smaller: false,
        overwrite_original: true,
        max_dimensions: None,
        max_fps: None,
        noise_reduction: NoiseReductionMethod::None,
        noise_reduction_strength: 0,
        custom_ffmpeg_command: Some("ffmpeg -v error -i {PATH} -map 0:v:0 -map 0:a:0 -c copy".to_string()),
    };
    let result = process_video(
        &Arc::new(AtomicBool::new(false)),
        input.to_str().unwrap(),
        original.len() as u64,
        &params,
    );
    assert!(result.unwrap_err().contains("audio: 2 -> 1"));
    assert_eq!(fs::read(&input).unwrap(), original);
    assert_eq!(fs::read(&existing).unwrap(), b"existing");
    assert!(dir.path().join("sample.mp4.czkawka_optimized_1.mp4").exists());

    for extension in ["mp4", "mov", "mkv"] {
        let source = dir.path().join(format!("single.{extension}"));
        assert!(
            VideoTool::Ffmpeg
                .command()
                .unwrap()
                .args(["-v", "error", "-i"])
                .arg(&input)
                .args(["-map", "0:v:0", "-map", "0:a:0", "-c", "copy"])
                .arg(&source)
                .status()
                .unwrap()
                .success()
        );
        let before = fs::read(&source).unwrap();
        let result = process_video(
            &Arc::new(AtomicBool::new(false)),
            source.to_str().unwrap(),
            before.len() as u64,
            &params,
        );
        if extension == "mp4" {
            assert!(result.is_ok(), "{result:?}");
        } else {
            assert!(result.unwrap_err().contains("Original preserved"));
            assert_eq!(fs::read(&source).unwrap(), before);
            assert!(
                dir.path()
                    .join(format!("single.{extension}.czkawka_optimized.mp4"))
                    .exists()
            );
        }
    }

    let mut preserve = params.clone();
    preserve.overwrite_original = false;
    preserve.custom_ffmpeg_command = Some("ffmpeg -v error -i {PATH} -map 0 -c copy".to_owned());
    for stem in ["a".repeat(236), "图".repeat(79), "e\u{301}".repeat(78)] {
        let source = dir.path().join(format!("{stem}.mp4"));
        fs::write(&source, &original).unwrap();
        let target = Sidecar::Optimized.path(&source, 0).unwrap();
        process_video(
            &Arc::new(AtomicBool::new(false)),
            source.to_str().unwrap(),
            original.len() as u64,
            &preserve,
        )
        .unwrap();
        assert_eq!(fs::read(&source).unwrap(), original);
        compare_output(&source, &ffprobe(&target).unwrap()).unwrap();
    }

    let mut failing = params.clone();
    failing.custom_ffmpeg_command = Some("ffmpeg -v error -i {PATH} -invalid_option".to_string());
    assert!(
        process_video(
            &Arc::new(AtomicBool::new(false)),
            input.to_str().unwrap(),
            original.len() as u64,
            &failing
        )
        .is_err()
    );
    assert_eq!(fs::read(&existing).unwrap(), b"existing");
    assert_eq!(fs::read(&input).unwrap(), original);
    let mut too_large = params.clone();
    too_large.fail_if_not_smaller = true;
    assert!(
        process_video(
            &Arc::new(AtomicBool::new(false)),
            input.to_str().unwrap(),
            0,
            &too_large
        )
        .is_err()
    );
    assert_eq!(fs::read(&existing).unwrap(), b"existing");
    assert!(
        process_video(
            &Arc::new(AtomicBool::new(true)),
            input.to_str().unwrap(),
            original.len() as u64,
            &params
        )
        .is_err()
    );
    assert_eq!(fs::read(&existing).unwrap(), b"existing");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.path().join("symlink-output");
        fs::write(&script, "#!/bin/sh\nln -s \"$1\" \"$3\"\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        let mut symlink = params;
        symlink.custom_ffmpeg_command = Some(format!("{} {{PATH}}", script.display()));
        let result = process_video(
            &Arc::new(AtomicBool::new(false)),
            input.to_str().unwrap(),
            original.len() as u64,
            &symlink,
        );
        assert!(result.unwrap_err().contains("not a regular file"));
        assert_eq!(fs::read(&input).unwrap(), original);
    }
}

#[test]
fn delivers_long_sidecar_names_without_overwriting() {
    let dir = tempfile::tempdir().unwrap();
    let stop = AtomicBool::new(false);
    let temp = dir.path().join("validated.mp4");
    fs::write(&temp, b"validated").unwrap();
    for name in [
        format!("{}.mp4", "a".repeat(236)),
        format!("{}.mp4", "图".repeat(79)),
        format!("{}.mov", "b".repeat(229)),
    ] {
        let source = dir.path().join(&name);
        fs::write(&source, b"original").unwrap();
        let conventional = dir.path().join(format!("{name}.czkawka_optimized.mp4"));
        let has_existing = name.len() == 233;
        if has_existing {
            fs::write(&conventional, b"existing").unwrap();
        }
        let first = Sidecar::Optimized.deliver(&source, &temp, &stop).unwrap();
        let second = Sidecar::Optimized.deliver(&source, &temp, &stop).unwrap();
        assert_ne!(first, second);
        for output in [&first, &second] {
            assert!(output.file_name().unwrap().to_str().unwrap().len() <= 255);
            assert_eq!(fs::read(output).unwrap(), b"validated");
        }
        assert_eq!(fs::read(&source).unwrap(), b"original");
        if has_existing {
            assert_eq!(fs::read(&conventional).unwrap(), b"existing");
        }
        Sidecar::Optimized
            .deliver(&source, &temp, &AtomicBool::new(true))
            .unwrap_err();
    }
}

#[test]
fn delivers_distinct_long_names_with_shared_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join(format!("{}-a.mov", "界".repeat(78)));
    let b = dir.path().join(format!("{}-b.mkv", "界".repeat(78)));
    let temp_a = dir.path().join("validated_a.mp4");
    let temp_b = dir.path().join("validated_b.mp4");
    fs::write(&a, b"original a").unwrap();
    fs::write(&b, b"original b").unwrap();
    fs::write(&temp_a, b"output a").unwrap();
    fs::write(&temp_b, b"output b").unwrap();
    let stop = AtomicBool::new(false);
    let out_a = Sidecar::Optimized.deliver(&a, &temp_a, &stop).unwrap();
    let out_b = Sidecar::Optimized.deliver(&b, &temp_b, &stop).unwrap();
    assert_ne!(out_a, out_b);
    assert_eq!(fs::read(&out_a).unwrap(), b"output a");
    assert_eq!(fs::read(&out_b).unwrap(), b"output b");
    assert_eq!(fs::read(&a).unwrap(), b"original a");
    assert_eq!(fs::read(&b).unwrap(), b"original b");
}

#[test]
fn verifies_regular_file_identity_size_and_modification_time() {
    let stop = AtomicBool::new(false);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.mp4");
    assert!(OriginalFile::read(dir.path(), &stop).is_err());
    fs::write(&path, b"original").unwrap();
    let stamp = fs::metadata(&path).unwrap().modified().unwrap();
    let snapshot = OriginalFile::read(&path, &stop).unwrap();
    snapshot.ensure_unchanged(&path).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH)
        .unwrap();
    assert!(snapshot.ensure_unchanged(&path).is_err());
    fs::write(&path, b"longer original").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    assert!(snapshot.ensure_unchanged(&path).is_err());
    fs::rename(&path, dir.path().join("old")).unwrap();
    fs::write(&path, b"replaced").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(stamp)
        .unwrap();
    assert!(snapshot.ensure_unchanged(&path).is_err());
    #[cfg(unix)]
    {
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(OriginalFile::read(&link, &stop).is_err());
    }
}

#[cfg(unix)]
#[test]
fn refuses_an_equal_size_and_time_replacement_during_encoding() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input.mp4");
    let script = dir.path().join("replace");
    fs::write(&input, b"original").unwrap();
    fs::write(
        &script,
        r#"#!/bin/sh
set -e
cp "$1" "$3"
printf replaced > "$1.new"
touch -r "$1" "$1.new"
mv "$1.new" "$1"
"#,
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let params = VideoTranscodeFixParams {
        codec: VideoCodec::H264,
        hardware_encoder: HardwareEncoder::None,
        quality: 23,
        fail_if_not_smaller: false,
        overwrite_original: true,
        max_dimensions: None,
        max_fps: None,
        noise_reduction: NoiseReductionMethod::None,
        noise_reduction_strength: 0,
        custom_ffmpeg_command: Some(format!("{} {{PATH}}", script.display())),
    };
    let error = process_video(&Arc::new(AtomicBool::new(false)), input.to_str().unwrap(), 8, &params).unwrap_err();
    assert!(error.contains("Original video changed"), "{error}");
    assert_eq!(fs::read(input).unwrap(), b"replaced");
}

#[test]
fn verifies_decoded_tracks_in_their_own_time_bases() {
    let video = Stream {
        codec_type: Some("video".into()),
        start_pts: Some(0),
        duration_ts: Some(24_576),
        time_base: "1/12288".into(),
        nb_frames: Some("48".into()),
        nb_read_frames: Some("48".into()),
        ..Stream::default()
    };
    let mut equivalent = video.clone();
    equivalent.time_base = "1/90000".into();
    equivalent.duration_ts = Some(180_000);
    assert!(same_timing(&video, &equivalent, None));
    let mut held = video.clone();
    held.duration_ts = Some(36_864);
    assert!(!same_timing(&held, &equivalent, None));
    equivalent.start_pts = Some(1);
    assert!(!same_timing(&video, &equivalent, None));
    for frames in [12, 24, 30, 42] {
        let mut broken = video.clone();
        broken.nb_read_frames = Some(frames.to_string());
        assert!(!same_timing(&broken, &broken, None));
        assert!(!same_timing(&broken, &video, Some(12)));
    }
    let mut limited = video.clone();
    limited.nb_frames = Some("24".into());
    limited.nb_read_frames = Some("24".into());
    assert!(same_timing(&video, &limited, Some(12)));
    assert!(!same_timing(&video, &limited, None));
    limited.duration_ts = None;
    assert!(!same_timing(&limited, &limited, None));
    let audio = Stream {
        codec_type: Some("audio".into()),
        codec_name: Some("aac".into()),
        start_pts: Some(0),
        duration_ts: Some(144_000),
        time_base: "1/48000".into(),
        nb_frames: Some("142".into()),
        nb_read_frames: Some("141".into()),
        ..Stream::default()
    };
    assert!(same_timing(&audio, &audio, Some(12)));
    let mut short = audio.clone();
    short.duration_ts = Some(96_000);
    assert!(!same_timing(&audio, &short, Some(12)));
}

#[test]
fn compares_exact_display_times_in_presentation_order() {
    let a = Stream {
        time_base: "1/1000".into(),
        start_pts: Some(0),
        duration_ts: Some(300),
        nb_frames: Some("2".into()),
        nb_read_frames: Some("2".into()),
        ..Stream::default()
    };
    let mut b = a.clone();
    b.time_base = "1/10000000".into();
    b.duration_ts = Some(3_000_000);
    let source = "frame|pts=0|duration=100\nframe|pts=100|duration=200\n";
    let good = "frame|pts=0|duration=1000000\nframe|pts=1000000|duration=2000000\n";
    let accepts = |text: &str| equal_frames(&a, &b, source.as_bytes(), text.as_bytes()).is_some();
    assert!(accepts(good));
    assert!(accepts(&good.replace("0000\n", "0000|\n")));
    assert!(accepts(&good.replace("duration=", "pkt_duration=")));
    for invalid in [
        good.replace("pts=1000000", "pts=1000001"),
        good.replace("duration=2000000", "duration=1999999"),
        good.replace("pts=1000000", "pts=N/A"),
        good.replace("duration=1000000", "duration=0"),
        good.replace("duration=1000000", "duration=N/A"),
        good.lines().next().unwrap().to_string() + "\n",
        good.replace("0000\n", "0000|error\n"),
        format!("{good}error\n"),
        format!("{good}{good}"),
    ] {
        assert!(!accepts(&invalid));
    }
    let reverse = "frame|pts=100|duration=200\nframe|pts=0|duration=100\n";
    assert!(equal_frames(&a, &a, reverse.as_bytes(), reverse.as_bytes()).is_none());
}
