use std::{
    fs,
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

#[cfg(unix)]
use super::video_output::copy_permissions;
use super::{
    video_converter::run_ffmpeg_command,
    video_output::{Sidecar, TemporaryDirectory, matches_stream},
};
use crate::{
    common::{ffmpeg_utils::VideoTool, process_utils::run_command_interruptible},
    flc,
    helpers::ffprobe::{FfProbe, ffprobe},
    tools::video_optimizer::VideoCropSingleFixParams,
};

#[derive(PartialEq)]
struct OriginalFile {
    size: u64,
    modified: SystemTime,
    #[cfg(unix)]
    id: (u64, u64),
    #[cfg(windows)]
    id: file_id::FileId,
}

impl OriginalFile {
    fn read(path: &Path) -> Result<Self, String> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;

        let reason = |e| format!("Cannot identify original video {}: {e}", path.display());
        let metadata = fs::symlink_metadata(path).map_err(reason)?;
        if !metadata.is_file() {
            return Err(format!("Cannot replace a non-regular video file: {}", path.display()));
        }
        Ok(Self {
            size: metadata.len(),
            modified: metadata.modified().map_err(reason)?,
            #[cfg(unix)]
            id: (metadata.dev(), metadata.ino()),
            #[cfg(windows)]
            id: file_id::get_file_id(path).map_err(reason)?,
        })
    }

    fn ensure_unchanged(&self, path: &Path) -> Result<(), String> {
        if *self != Self::read(path)? {
            return Err(format!("Original video changed during cropping: {}", path.display()));
        }
        Ok(())
    }
}

/// Stage the crop beside its input. Replace only a verified original or publish a new, unused sibling.
pub fn fix_video_crop(
    video_path: &Path,
    params: &VideoCropSingleFixParams,
    stop_flag: &Arc<AtomicBool>,
    current_codec: &str,
) -> Result<(), String> {
    check_stop(stop_flag)?;
    let original = params
        .overwrite_original
        .then(|| OriginalFile::read(video_path))
        .transpose()?;
    let source = ffprobe(video_path).map_err(|error| {
        flc!(
            "core_failed_to_crop_video_file",
            file = video_path.to_string_lossy(),
            reason = error.to_string()
        )
    })?;
    let index = crop_stream(&source, params)?;
    let extension = video_path
        .extension()
        .ok_or_else(|| format!("Missing video extension: {}", video_path.display()))?;
    let stage = TemporaryDirectory::create(video_path.parent().unwrap_or_else(|| Path::new(".")))?;
    let temp = stage.0.join("crop").with_extension(extension);
    let command = crop_command(video_path, &temp, &source, index, params)?;
    let codec = params.target_codec.map_or(current_codec, |c| c.as_ffprobe_codec_name());
    check_stop(stop_flag)?;
    run_ffmpeg_command(command, &video_path.to_string_lossy(), codec, stop_flag, &temp)?;
    check_stop(stop_flag)?;
    verify_crop(video_path, &source, &temp, index, params, stop_flag)?;
    if let Some(before) = &original {
        before.ensure_unchanged(video_path)?;
        let tracks = source
            .streams
            .iter()
            .filter(|s| matches!(s.codec_type.as_deref(), Some("audio" | "subtitle")))
            .count();
        if tracks > 0 && copied_payloads(video_path, tracks, stop_flag)? != copied_payloads(&temp, tracks, stop_flag)? {
            return Err(format!(
                "Cropping changed the audio or subtitle payloads: {}",
                video_path.display()
            ));
        }
    }
    #[cfg(unix)]
    copy_permissions(video_path, &temp)?;
    if let Some(before) = original {
        before.ensure_unchanged(video_path)?;
        check_stop(stop_flag)?;
        fs::rename(&temp, video_path).map_err(|e| format!("Cannot replace {}: {e}", video_path.display()))?;
    } else {
        Sidecar::Cropped(params.crop_mechanism).deliver(video_path, &temp, stop_flag)?;
    }
    Ok(())
}

fn check_stop(stop: &AtomicBool) -> Result<(), String> {
    if stop.load(Ordering::Relaxed) {
        return Err(flc!("core_video_processing_stopped_by_user"));
    }
    Ok(())
}

fn crop_stream(source: &FfProbe, params: &VideoCropSingleFixParams) -> Result<usize, String> {
    let mut videos = source
        .streams
        .iter()
        .enumerate()
        .filter(|(_, s)| s.codec_type.as_deref() == Some("video") && s.disposition.attached_pic == 0);
    let (index, stream) = videos.next().ok_or_else(|| "No video stream to crop".to_string())?;
    if videos.next().is_some() {
        return Err("Cannot determine the crop target for multiple video streams".to_string());
    }
    let (Some(mut width), Some(mut height)) = (stream.width, stream.height) else {
        return Err("Cannot verify the input video dimensions".to_string());
    };
    // The crop preview and the filter both see FFmpeg's autorotated frame.
    let rotation = stream.side_data_list.iter().find_map(|data| data.rotation).unwrap_or(0);
    if rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut width, &mut height);
    }
    let (left, top, right, bottom) = params.crop_rectangle;
    if left >= right || top >= bottom || i64::from(right) > width || i64::from(bottom) > height {
        return Err(flc!(
            "core_invalid_crop_rectangle",
            left = left,
            top = top,
            right = right,
            bottom = bottom
        ));
    }
    Ok(index)
}

fn crop_command(
    video_path: &Path,
    temp: &Path,
    source: &FfProbe,
    index: usize,
    params: &VideoCropSingleFixParams,
) -> Result<Command, String> {
    let mut command = VideoTool::Ffmpeg
        .command()
        .map_err(|error| flc!("core_failed_to_execute_ffmpeg", reason = error.to_string()))?;
    let (left, top, right, bottom) = params.crop_rectangle;
    command
        .args(["-nostdin", "-v", "error", "-xerror", "-i"])
        .arg(video_path)
        .args(["-map", "0"]);
    // Map every track, including cover art. Only the selected video can be re-encoded.
    for other in 0..source.streams.len() {
        if other != index {
            command.arg(format!("-c:{other}")).arg("copy");
        }
    }
    command
        .arg(format!("-filter:{index}"))
        .arg(format!("crop={}:{}:{left}:{top}:exact=1", right - left, bottom - top));
    match (params.target_codec, params.quality) {
        (None, None) => {
            // A crop requires encoding even when the user did not request a codec change.
            let codec = source
                .streams
                .get(index)
                .and_then(|s| s.codec_name.as_deref())
                .ok_or_else(|| "Cannot identify the input video codec".to_string())?;
            command.arg(format!("-c:{index}")).arg(codec);
        }
        (Some(codec), Some(quality)) => {
            command
                .arg(format!("-c:{index}"))
                .arg(codec.as_str())
                .arg("-crf")
                .arg(quality.to_string());
        }
        _ => return Err("Both target_codec and quality must be specified together".to_string()),
    }
    command.arg("-n").arg(temp);
    Ok(command)
}

fn verify_crop(
    input: &Path,
    source: &FfProbe,
    temp: &Path,
    index: usize,
    params: &VideoCropSingleFixParams,
    stop: &Arc<AtomicBool>,
) -> Result<(), String> {
    let metadata = fs::symlink_metadata(temp)
        .map_err(|_| flc!("core_cropped_video_not_created", temp = temp.to_string_lossy()))?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err("Cropped output is not a non-empty regular file".to_string());
    }
    let result = ffprobe(temp).map_err(|e| format!("Cannot verify cropped video: {e}"))?;
    if source.format.format_name != result.format.format_name || source.streams.len() != result.streams.len() {
        return Err("Cropping changed the container or stream count".to_string());
    }
    let (left, top, right, bottom) = params.crop_rectangle;
    for (i, (before, after)) in source.streams.iter().zip(&result.streams).enumerate() {
        if !matches_stream(before, after) || (before.nb_frames.is_some() && before.nb_frames != after.nb_frames) {
            return Err(format!("Cropping changed the properties or frame count of stream {i}"));
        }
        if i == index {
            let codec = params
                .target_codec
                .map_or(before.codec_name.as_deref(), |c| Some(c.as_ffprobe_codec_name()));
            if after.width != Some(i64::from(right - left))
                || after.height != Some(i64::from(bottom - top))
                || after.codec_name.as_deref() != codec
            {
                return Err("Cropped video dimensions or codec did not match".to_string());
            }
            // Matroska often omits nb_frames. A valid header alone cannot rule out a truncated crop.
            if before.nb_frames.is_none() && decoded_frames(input, index, stop)? != decoded_frames(temp, index, stop)? {
                return Err("Cropping changed the decoded video frame count".to_string());
            }
        } else if before.codec_name != after.codec_name
            || before.channels != after.channels
            || before.sample_rate != after.sample_rate
        {
            return Err(format!("Cropping changed copied stream {i}"));
        }
    }
    Ok(())
}

fn decoded_frames(path: &Path, index: usize, stop: &Arc<AtomicBool>) -> Result<u64, String> {
    let mut command = VideoTool::Ffprobe.command().map_err(|error| error.to_string())?;
    command
        .args(["-v", "error", "-threads", "2", "-select_streams"])
        .arg(index.to_string())
        .args([
            "-count_frames",
            "-show_entries",
            "stream=nb_read_frames",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path);
    let output =
        run_command_interruptible(command, stop).ok_or_else(|| flc!("core_video_processing_stopped_by_user"))??;
    let count = output.stdout.trim().parse::<u64>().ok();
    count
        .filter(|&n| n > 0 && output.status.success() && output.stderr.trim().is_empty())
        .ok_or_else(|| format!("Cannot verify decoded video frame count in {}", path.display()))
}

// Stream metadata alone cannot distinguish two equally labelled tracks. Before replacing the
// input, compare encoded audio and subtitle bytes. Ignore muxer headers such as MP4 bitrate boxes.
fn copied_payloads(path: &Path, tracks: usize, stop: &Arc<AtomicBool>) -> Result<Vec<String>, String> {
    let mut command = VideoTool::Ffmpeg
        .command()
        .map_err(|error| flc!("core_failed_to_execute_ffmpeg", reason = error.to_string()))?;
    command
        .args(["-nostdin", "-v", "error", "-xerror", "-i"])
        .arg(path)
        .args([
            "-map",
            "0:a?",
            "-map",
            "0:s?",
            "-c",
            "copy",
            "-f",
            "streamhash",
            "-hash",
            "sha256",
            "-",
        ]);
    let output =
        run_command_interruptible(command, stop).ok_or_else(|| flc!("core_video_processing_stopped_by_user"))??;
    if !output.status.success() {
        return Err(format!(
            "Cannot verify copied tracks in {}: {}",
            path.display(),
            output.stderr
        ));
    }
    let payloads: Vec<_> = output
        .stdout
        .lines()
        .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect();
    if payloads.len() != tracks {
        return Err(format!(
            "Expected {tracks} audio/subtitle hashes for {}, got {}",
            path.display(),
            payloads.len()
        ));
    }
    Ok(payloads)
}

#[cfg(test)]
#[path = "video_crop_tests.rs"]
mod tests;
