use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use super::{copied_payloads, fix_video_crop, verify_crop};
use crate::{
    common::ffmpeg_utils::VideoTool,
    helpers::ffprobe::ffprobe,
    tools::video_optimizer::{VideoCodec, VideoCropSingleFixParams, VideoCroppingMechanism},
};

fn params(overwrite_original: bool) -> VideoCropSingleFixParams {
    VideoCropSingleFixParams {
        overwrite_original,
        target_codec: Some(VideoCodec::H264),
        quality: Some(26),
        crop_rectangle: (0, 16, 128, 80),
        crop_mechanism: VideoCroppingMechanism::BlackBars,
    }
}

fn sample(directory: &Path) -> PathBuf {
    let subtitle = directory.join("sample.srt");
    fs::write(&subtitle, "1\n00:00:00,100 --> 00:00:00,800\nTest caption\n\n").unwrap();
    let source = directory.join("video sample.mp4");
    let status = VideoTool::Ffmpeg
        .command()
        .unwrap()
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=128x96:r=8:d=1",
        ])
        .args(["-f", "lavfi", "-i", "sine=frequency=379:duration=1"])
        .args(["-f", "lavfi", "-i", "sine=frequency=827:duration=1"])
        .arg("-i")
        .arg(subtitle)
        .args(["-map", "0:v", "-map", "1:a", "-map", "2:a", "-map", "3:s"])
        .args(["-c:v", "mpeg4", "-threads", "1", "-c:a", "aac", "-c:s", "mov_text"])
        .args(["-metadata:s:a:0", "language=eng", "-metadata:s:a:1", "language=fra"])
        .args(["-metadata:s:s:0", "language=spa", "-disposition:s:0", "default+forced"])
        .arg(&source)
        .status()
        .unwrap();
    assert!(status.success());
    source
}

fn check_output(source: &Path, cropped: &Path) {
    let expected = ffprobe(source).unwrap();
    let actual = ffprobe(cropped).unwrap();
    assert_eq!(actual.streams.len(), 4);
    let video = actual.streams.first().unwrap();
    assert_eq!(video.codec_name.as_deref(), Some("h264"));
    assert_eq!((video.width, video.height), (Some(128), Some(64)));
    assert_eq!(video.nb_frames.as_deref(), Some("8"));
    for (before, after) in expected.streams.iter().zip(&actual.streams).skip(1) {
        assert_eq!(before.codec_name, after.codec_name);
        assert_eq!(before.disposition, after.disposition);
        assert_eq!(
            before.tags.as_ref().unwrap().language,
            after.tags.as_ref().unwrap().language
        );
    }
    let hashes = |path: &Path| copied_payloads(path, 3, &Arc::default()).unwrap();
    assert_eq!(hashes(cropped), hashes(source));
}

#[test]
fn failed_crop_leaves_the_source_and_existing_sidecar_intact() {
    if VideoTool::Ffmpeg.command().is_err() || VideoTool::Ffprobe.command().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = sample(dir.path());
    let sidecar = source.with_extension("czkawka_cropped_blackbars.mp4");
    let original = fs::read(&source).unwrap();
    for overwrite in [false, true] {
        fs::copy(&source, &sidecar).unwrap();
        let mut invalid = params(overwrite);
        invalid.crop_rectangle = (0, 0, 160, 96);
        fix_video_crop(&source, &invalid, &Arc::default(), "mpeg4").unwrap_err();
        // The rectangle fits, but the YUV420 H.264 encoder cannot encode this exact odd width.
        invalid.crop_rectangle = (0, 16, 127, 80);
        fix_video_crop(&source, &invalid, &Arc::default(), "mpeg4").unwrap_err();
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::metadata(&sidecar).unwrap().len(), original.len() as u64);
        assert_eq!(fs::read(&sidecar).unwrap(), original);
        fix_video_crop(&source, &params(overwrite), &Arc::new(AtomicBool::new(true)), "mpeg4").unwrap_err();
        assert_eq!(fs::read(&source).unwrap(), original);
        assert_eq!(fs::read(&sidecar).unwrap(), original);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
    }
}

#[test]
fn crop_publishes_a_verified_sibling_or_replaces_only_the_requested_original() {
    if VideoTool::Ffmpeg.command().is_err() || VideoTool::Ffprobe.command().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = sample(dir.path());
    let sidecar = source.with_extension("czkawka_cropped_blackbars.mp4");
    let original = fs::read(&source).unwrap();
    let witness = dir.path().join("old.mp4");
    fs::hard_link(&source, &witness).unwrap();
    fs::copy(&source, &sidecar).unwrap();
    fix_video_crop(&source, &params(false), &Arc::default(), "mpeg4").unwrap();
    assert_eq!(fs::read(&source).unwrap(), original);
    assert_eq!(fs::metadata(&sidecar).unwrap().len(), original.len() as u64);
    assert_eq!(fs::read(&sidecar).unwrap(), original);
    let sibling = source.with_extension("czkawka_cropped_blackbars_1.mp4");
    check_output(&source, &sibling);
    let saved = fs::read(&sibling).unwrap();

    fix_video_crop(&source, &params(true), &Arc::default(), "mpeg4").unwrap();
    assert_eq!(fs::read(&witness).unwrap(), original);
    assert_eq!(fs::read(&sidecar).unwrap(), original);
    assert_eq!(fs::read(&sibling).unwrap(), saved);
    check_output(&witness, &source);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 5);
}

#[test]
fn default_crop_keeps_the_source_codec_and_static_content_name() {
    if VideoTool::Ffmpeg.command().is_err() || VideoTool::Ffprobe.command().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = sample(dir.path());
    let mut options = params(false);
    options.crop_mechanism = VideoCroppingMechanism::StaticContent;
    options.target_codec = None;
    options.quality = None;
    fix_video_crop(&source, &options, &Arc::default(), "mpeg4").unwrap();
    let output = source.with_extension("czkawka_cropped_staticcontent.mp4");
    let probe = ffprobe(&output).unwrap();
    let video = probe.streams.first().unwrap();
    assert_eq!(video.codec_name.as_deref(), Some("mpeg4"));
    assert_eq!((video.width, video.height), (Some(128), Some(64)));
    assert_eq!(probe.streams.len(), 4);
}

#[test]
fn a_valid_but_short_matroska_crop_cannot_replace_an_uncounted_source() {
    if VideoTool::Ffmpeg.command().is_err() || VideoTool::Ffprobe.command().is_err() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("input.mkv");
    let partial = dir.path().join("short.mkv");
    for (path, size, frames) in [(&source, "128x96", "8"), (&partial, "128x64", "2")] {
        let status = VideoTool::Ffmpeg
            .command()
            .unwrap()
            .args(["-nostdin", "-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("testsrc2=s={size}:r=8:d=1"))
            .args(["-c:v", "libx264", "-threads", "1", "-frames:v", frames])
            .arg(path)
            .status()
            .unwrap();
        assert!(status.success());
    }
    let before = ffprobe(&source).unwrap();
    assert!(before.streams[0].nb_frames.is_none());
    let stop = Arc::default();
    let err = verify_crop(&source, &before, &partial, 0, &params(true), &stop).unwrap_err();
    assert!(err.contains("frame count"), "{err}");
    fix_video_crop(&source, &params(true), &stop, "h264").unwrap();
    assert_eq!(super::decoded_frames(&source, 0, &stop).unwrap(), 8);
}
