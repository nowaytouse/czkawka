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
