use std::{
    fs,
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use log::{error, warn};

#[cfg(unix)]
use super::video_output::copy_permissions;
use super::video_output::{OriginalFile, Sidecar, TemporaryDirectory, matches_stream};
use crate::{
    common::{
        ffmpeg_utils::{VideoTool, find_vaapi_device},
        process_utils::run_command_interruptible,
        video_utils::VideoMetadata,
    },
    flc,
    helpers::ffprobe::{FfProbe, Stream, ffprobe},
    tools::video_optimizer::{HardwareEncoder, VideoTranscodeEntry, VideoTranscodeFixParams},
};

pub fn check_video(mut entry: VideoTranscodeEntry) -> VideoTranscodeEntry {
    let metadata = match VideoMetadata::from_path(&entry.path) {
        Ok(metadata) => metadata,
        Err(e) => {
            entry.error = Some(flc!(
                "core_failed_to_get_video_metadata",
                file = entry.path.to_string_lossy(),
                reason = e
            ));
            return entry;
        }
    };

    let Some(current_codec) = metadata.codec.clone() else {
        entry.error = Some(flc!(
            "core_failed_to_get_video_codec",
            file = entry.path.to_string_lossy()
        ));
        return entry;
    };

    let Some(duration) = metadata.duration else {
        entry.error = Some(flc!(
            "core_failed_to_get_video_duration",
            file = entry.path.to_string_lossy()
        ));
        return entry;
    };

    entry.codec = current_codec;
    entry.duration = duration;
    entry.bitrate = metadata.bitrate;
    match (metadata.width, metadata.height) {
        (Some(width), Some(height)) => {
            entry.width = width;
            entry.height = height;
        }
        _ => {
            entry.error = Some(flc!(
                "core_failed_to_get_video_dimensions",
                file = entry.path.to_string_lossy()
            ));
            return entry;
        }
    }

    entry
}

pub fn process_video(
    stop_flag: &Arc<AtomicBool>,
    video_path: &str,
    original_size: u64,
    params: &VideoTranscodeFixParams,
) -> Result<(), String> {
    let source = Path::new(video_path);
    let original = params
        .overwrite_original
        .then(|| OriginalFile::read(source, stop_flag))
        .transpose()?;
    let temp_dir = TemporaryDirectory::create(source.parent().unwrap_or_else(|| Path::new(".")))?;
    let temp_output = temp_dir.0.join("output.mp4");

    let applied_fps = if let Some(ref cmd) = params.custom_ffmpeg_command {
        run_custom_command(cmd, video_path, &temp_output, stop_flag)?;
        None
    } else {
        run_standard_command(params, video_path, &temp_output, stop_flag)?
    };

    if let Some(original) = &original {
        original.ensure_unchanged(source)?;
    }
    let metadata = fs::symlink_metadata(&temp_output).map_err(|e| {
        let _ = fs::remove_file(&temp_output);
        flc!(
            "core_failed_to_get_metadata_of_optimized_file",
            file = temp_output.to_string_lossy(),
            reason = e.to_string()
        )
    })?;
    if !metadata.file_type().is_file() {
        return Err("Output is not a regular file".to_string());
    }

    let new_size = metadata.len();

    if params.fail_if_not_smaller && new_size >= original_size {
        let _ = fs::remove_file(&temp_output);
        return Err(flc!(
            "core_optimized_file_larger",
            optimized = temp_output.to_string_lossy(),
            new_size = new_size,
            original = video_path,
            original_size = original_size
        ));
    }

    #[cfg(unix)]
    copy_permissions(source, &temp_output)?;

    if stop_flag.load(Ordering::Relaxed) {
        return Err(flc!("core_video_processing_stopped_by_user"));
    }
    let output_probe = ffprobe(&temp_output).map_err(|e| format!("Cannot verify output container: {e}"))?;
    if !is_mp4(&output_probe) {
        return Err("Output is not a verified MP4 container".to_string());
    }
    let comparison = compare_output(source, &output_probe).and_then(|()| {
        if original.is_some() {
            verify_timing(source, &temp_output, applied_fps, stop_flag)?;
        }
        Ok(())
    });
    if stop_flag.load(Ordering::Relaxed) {
        return Err(flc!("core_video_processing_stopped_by_user"));
    }
    if let Some(original) = original
        && comparison.is_ok()
    {
        original.verify_before_replace(source, stop_flag)?;
        if stop_flag.load(Ordering::Relaxed) {
            return Err(flc!("core_video_processing_stopped_by_user"));
        }
        fs::rename(&temp_output, video_path).map_err(|e| {
            let _ = fs::remove_file(&temp_output);
            flc!(
                "core_failed_to_replace_with_optimized",
                file = video_path,
                reason = e.to_string()
            )
        })?;
        return Ok(());
    }

    let output = Sidecar::Optimized.deliver(source, &temp_output, stop_flag)?;
    match comparison {
        Ok(()) => Ok(()),
        Err(reason) => Err(format!(
            "Original preserved; output saved to {}: {reason}",
            output.display()
        )),
    }
}

fn is_mp4(probe: &FfProbe) -> bool {
    probe.format.format_name.split(',').any(|name| name == "mp4")
        && probe
            .format
            .tags
            .as_ref()
            .and_then(|tags| tags.major_brand.as_deref())
            .is_some_and(|brand| {
                matches!(
                    brand,
                    "isom" | "iso2" | "iso3" | "iso4" | "iso5" | "iso6" | "mp41" | "mp42" | "avc1" | "M4V " | "M4A "
                )
            })
}

fn compare_output(source: &Path, converted: &FfProbe) -> Result<(), String> {
    let original = ffprobe(source).map_err(|e| format!("Cannot verify input streams: {e}"))?;
    let mut missing = Vec::new();
    let mut kinds: Vec<_> = original
        .streams
        .iter()
        .map(|s| s.codec_type.as_deref().unwrap_or("unknown"))
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    for kind in kinds {
        let before = original
            .streams
            .iter()
            .filter(|s| s.codec_type.as_deref().unwrap_or("unknown") == kind)
            .count();
        let after = converted
            .streams
            .iter()
            .filter(|s| s.codec_type.as_deref().unwrap_or("unknown") == kind)
            .count();
        if after < before {
            missing.push(format!("{kind}: {before} -> {after}"));
        }
    }
    if !missing.is_empty() {
        return Err(format!("Missing streams ({})", missing.join(", ")));
    }
    let mut unmatched: Vec<_> = converted.streams.iter().collect();
    for stream in &original.streams {
        let found = unmatched.iter().position(|candidate| matches_stream(stream, candidate));
        match found {
            Some(index) => {
                unmatched.remove(index);
            }
            None => {
                return Err(format!(
                    "Cannot match input stream {} ({}) in output",
                    stream.index,
                    stream.codec_type.as_deref().unwrap_or("unknown")
                ));
            }
        }
    }
    if !source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
        || !is_mp4(&original)
        || !is_mp4(converted)
    {
        return Err("Input and output are not both verified MP4 containers".to_string());
    }
    Ok(())
}

// A successful encode can stop early on a truncated input. Count decoded
// frames only for otherwise eligible overwrites, keeping cancellation active.
fn decoded_probe(path: &Path, stop: &Arc<AtomicBool>) -> Result<FfProbe, String> {
    let mut cmd = VideoTool::Ffprobe
        .command()
        .map_err(|e| format!("Cannot start ffprobe: {e}"))?;
    cmd.args([
        "-v",
        "error",
        "-count_frames",
        "-show_format",
        "-show_streams",
        "-of",
        "json",
        "-i",
    ])
    .arg(path);
    let output =
        run_command_interruptible(cmd, stop).ok_or_else(|| flc!("core_video_processing_stopped_by_user"))??;
    if !output.status.success() || !output.stderr.trim().is_empty() {
        return Err(format!("Cannot fully decode {}", path.display()));
    }
    serde_json::from_str(&output.stdout).map_err(|e| format!("Cannot verify timing of {}: {e}", path.display()))
}

#[derive(PartialEq, Eq)]
struct Timing {
    start_us: i128,
    end_us: i128,
    samples: u64,
    decoded: u64,
}

fn timing(stream: &Stream) -> Option<Timing> {
    let (num, den) = stream.time_base.split_once('/')?;
    let num = num.parse::<u32>().ok()?;
    let den = den.parse::<u32>().ok()?;
    let duration = stream.duration_ts?;
    let start = stream.start_pts?;
    let samples = stream.nb_frames.as_ref()?.parse::<u64>().ok()?;
    let decoded = stream.nb_read_frames.as_ref()?.parse::<u64>().ok()?;
    if num == 0 || den == 0 || duration <= 0 || samples == 0 || decoded == 0 {
        return None;
    }
    // AAC priming can consume one packet before the first decoded frame.
    if samples != decoded && !(stream.codec_name.as_deref() == Some("aac") && samples.checked_sub(1) == Some(decoded)) {
        return None;
    }
    let micros = |ticks: i64| i128::from(ticks) * i128::from(num) * 1_000_000 / i128::from(den);
    Some(Timing {
        start_us: micros(start),
        end_us: micros(start.checked_add(duration)?),
        samples,
        decoded,
    })
}

fn same_timing(before: &Stream, after: &Stream, applied_fps: Option<u32>) -> bool {
    let (Some(input), Some(output)) = (timing(before), timing(after)) else {
        return false;
    };
    if input.start_us != output.start_us || input.end_us != output.end_us {
        return false;
    }
    if before.codec_type.as_deref() == Some("video")
        && let Some(fps) = applied_fps
    {
        let expected = (input.end_us - input.start_us).checked_mul(i128::from(fps));
        return expected == Some(i128::from(output.decoded) * 1_000_000);
    }
    input == output
}

// Stream decoded frames in display order. A diagnostic on the shared pipe is
// not a frame record, so an incomplete or noisy probe cannot authorize replacement.
struct FrameProbe(std::process::Child);

impl Drop for FrameProbe {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn frame_probe(path: &Path, index: i64) -> std::io::Result<(FrameProbe, std::io::PipeReader)> {
    use std::process::Stdio;
    let (reader, writer) = std::io::pipe()?;
    let child = VideoTool::Ffprobe
        .command()?
        .args([
            "-v",
            "error",
            "-threads",
            "1",
            "-select_streams",
            &index.to_string(),
            "-show_frames",
            "-show_entries",
            "frame=pts,duration,pkt_duration:frame_side_data=",
            "-of",
            "compact=p=1:nk=0",
            "-i",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(writer.try_clone()?)
        .stdout(writer)
        .spawn()?;
    Ok((FrameProbe(child), reader))
}

fn frame_scale(stream: &Stream) -> Option<(i128, i128)> {
    let (n, d) = stream.time_base.split_once('/')?;
    let n = n.parse::<u32>().ok()?;
    let d = d.parse::<u32>().ok()?;
    (n > 0 && d > 0).then_some((i128::from(n), i128::from(d)))
}

fn next_frame(reader: &mut impl std::io::BufRead, line: &mut String) -> Option<(i64, i64)> {
    use std::io::{BufRead, Read};
    line.clear();
    reader.take(128).read_line(line).ok()?;
    let (pts, duration) = line
        .strip_suffix('\n')?
        .trim_end_matches('\r')
        .strip_prefix("frame|pts=")?
        .split_once('|')?;
    // FFmpeg 7 emits an empty trailing field for frames with side data.
    let duration = duration.strip_suffix('|').unwrap_or(duration);
    let duration = duration
        .strip_prefix("duration=")
        .or_else(|| duration.strip_prefix("pkt_duration="))?;
    let duration = duration.parse::<i64>().ok()?;
    (duration > 0).then_some((pts.parse().ok()?, duration))
}

fn equal_frames(
    before: &Stream,
    after: &Stream,
    mut left: impl std::io::BufRead,
    mut right: impl std::io::BufRead,
) -> Option<()> {
    let (an, ad) = frame_scale(before)?;
    let (bn, bd) = frame_scale(after)?;
    let expected = timing(before)?.decoded;
    if expected != timing(after)?.decoded {
        return None;
    }
    let same = |a: i64, b: i64| i128::from(a) * an * bd == i128::from(b) * bn * ad;
    let mut line = String::new();
    let mut last = None;
    for _ in 0..expected {
        let (a, da) = next_frame(&mut left, &mut line)?;
        let (b, db) = next_frame(&mut right, &mut line)?;
        if !same(a, b) || !same(da, db) || last.is_some_and(|prev| a <= prev) {
            return None;
        }
        last = Some(a);
    }
    (left.fill_buf().ok()?.is_empty() && right.fill_buf().ok()?.is_empty()).then_some(())
}

fn verify_frames(
    source: &Path,
    target: &Path,
    before: &Stream,
    after: &Stream,
    stop: &Arc<AtomicBool>,
) -> std::io::Result<()> {
    use std::{
        io::{BufReader, Error},
        thread,
        time::Duration,
    };
    let (mut a, left) = frame_probe(source, before.index)?;
    let (mut b, right) = frame_probe(target, after.index)?;
    thread::scope(|scope| {
        let task = thread::Builder::new().spawn_scoped(scope, move || {
            equal_frames(before, after, BufReader::new(left), BufReader::new(right))
        })?;
        loop {
            if stop.load(Ordering::Relaxed) {
                drop((a, b));
                return Err(Error::other("Frame verification cancelled"));
            }
            if task.is_finished() {
                if !matches!(task.join(), Ok(Some(()))) {
                    return Err(Error::other("Missing or changed frame timestamps or durations"));
                }
                break;
            }
            thread::sleep(Duration::from_millis(25));
        }
        if !a.0.wait()?.success() || !b.0.wait()?.success() {
            return Err(Error::other("Frame probe failed"));
        }
        Ok(())
    })
}

fn verify_timing(source: &Path, target: &Path, applied_fps: Option<u32>, stop: &Arc<AtomicBool>) -> Result<(), String> {
    let original = decoded_probe(source, stop)?;
    let converted = decoded_probe(target, stop)?;
    let mut unmatched = converted.streams;
    for stream in &original.streams {
        if !matches!(stream.codec_type.as_deref(), Some("audio" | "video")) {
            continue;
        }
        let index = unmatched
            .iter()
            .position(|candidate| matches_stream(stream, candidate) && same_timing(stream, candidate, applied_fps))
            .ok_or_else(|| format!("Cannot verify timing or complete decode for stream {}", stream.index))?;
        let candidate = unmatched.remove(index);
        if applied_fps.is_none() && stream.codec_type.as_deref() == Some("video") {
            verify_frames(source, target, stream, &candidate, stop)
                .map_err(|error| format!("Cannot verify frame timing for stream {}: {error}", stream.index))?;
        }
    }
    Ok(())
}

fn run_standard_command(
    params: &VideoTranscodeFixParams,
    video_path: &str,
    temp_output: &Path,
    stop_flag: &Arc<AtomicBool>,
) -> Result<Option<u32>, String> {
    let mut command = VideoTool::Ffmpeg
        .command()
        .map_err(|error| flc!("core_failed_to_execute_ffmpeg", reason = error.to_string()))?;

    // Determine whether to use a hardware encoder or the software codec.
    let hw = params.hardware_encoder;
    let hw_encoder_name = if hw == HardwareEncoder::None {
        None
    } else {
        hw.encoder_name_for_codec(params.codec)
    };

    if hw != HardwareEncoder::None && hw_encoder_name.is_none() {
        warn!(
            "Hardware encoder '{}' does not support codec '{}', falling back to software encoder",
            hw.as_config_name(),
            params.codec.as_ffprobe_codec_name()
        );
    }

    // VAAPI requires the render device to be declared before the input file.
    let using_vaapi = hw == HardwareEncoder::Vaapi && hw_encoder_name.is_some();
    if using_vaapi {
        let device = find_vaapi_device().ok_or_else(|| "No VAAPI render device found in /dev/dri/".to_string())?;
        command.arg("-vaapi_device").arg(device);
    }

    command.arg("-i").arg(video_path).arg("-nostdin");

    if let Some(hw_name) = hw_encoder_name {
        command.arg("-c:v").arg(hw_name);
        command.args(hw.quality_args(params.quality));
    } else {
        command
            .arg("-c:v")
            .arg(params.codec.as_str())
            .arg("-crf")
            .arg(params.quality.to_string());
    }

    let mut filters: Vec<String> = Vec::new();

    let needs_probe = params.max_dimensions.is_some() || params.max_fps.is_some();
    let source_metadata = needs_probe
        .then(|| VideoMetadata::from_path(Path::new(video_path)).ok())
        .flatten();

    if let Some((max_width, max_height)) = params.max_dimensions {
        let exceeds_limit = source_metadata
            .as_ref()
            .is_none_or(|m| m.width.is_none_or(|w| w > max_width) || m.height.is_none_or(|h| h > max_height));
        if exceeds_limit {
            filters.push(format!(
                "scale='min({max_width},iw):min({max_height},ih):force_original_aspect_ratio=decrease'"
            ));
        }
    }
    if let Some(nr_filter) = params.noise_reduction.to_ffmpeg_filter(params.noise_reduction_strength) {
        filters.push(nr_filter);
    }
    let mut applied_fps = None;
    if let Some(max_fps) = params.max_fps {
        let exceeds_limit = source_metadata
            .as_ref()
            .is_none_or(|m| m.fps.is_none_or(|fps| fps > f64::from(max_fps)));
        if exceeds_limit {
            applied_fps = Some(max_fps);
            filters.push(format!("fps={max_fps}"));
        }
    }
    if using_vaapi {
        // Align dimensions to multiples of 16 before hwupload. VAAPI encoders pad
        // the coded picture to 16-aligned boundaries; players that ignore the
        // conformance-window crop signal show the padding as green pixels.
        // Scaling by at most 15 px per axis is imperceptible at typical resolutions.
        filters.push("scale=trunc(iw/16)*16:trunc(ih/16)*16".to_string());
        filters.push("format=nv12,hwupload".to_string());
    }
    if !filters.is_empty() {
        command.arg("-vf").arg(filters.join(","));
    }

    command.arg("-c:a").arg("copy").arg("-y").arg(temp_output);

    let codec_label = hw_encoder_name.unwrap_or_else(|| params.codec.as_ffprobe_codec_name());
    run_ffmpeg_command(command, video_path, codec_label, stop_flag, temp_output)?;
    Ok(applied_fps)
}

fn run_custom_command(
    cmd: &str,
    video_path: &str,
    temp_output: &Path,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    if !cmd.split_whitespace().any(|t| t == "{PATH}") {
        return Err(flc!("core_custom_command_missing_path_placeholder"));
    }

    let args: Vec<String> = cmd
        .split_whitespace()
        .map(|t| {
            if t == "{PATH}" {
                video_path.to_string()
            } else {
                t.to_string()
            }
        })
        .collect();

    let Some(first_arg) = args.first() else {
        return Err(flc!("core_custom_command_empty"));
    };
    let Some(next_args) = args.get(1..) else {
        return Err(flc!("core_custom_command_empty"));
    };

    let mut command = if first_arg == "ffmpeg" || first_arg == VideoTool::Ffmpeg.filename() {
        VideoTool::Ffmpeg
            .command()
            .map_err(|error| flc!("core_failed_to_execute_ffmpeg", reason = error.to_string()))?
    } else {
        Command::new(first_arg)
    };
    command.args(next_args).arg("-y").arg(temp_output);

    run_ffmpeg_command(command, video_path, "custom", stop_flag, temp_output)
}

pub(super) fn run_ffmpeg_command(
    command: Command,
    video_path: &str,
    codec_name: &str,
    stop_flag: &Arc<AtomicBool>,
    temp_output: &Path,
) -> Result<(), String> {
    match run_command_interruptible(command, stop_flag) {
        None => {
            let _ = fs::remove_file(temp_output);
            Err(flc!("core_video_processing_stopped_by_user"))
        }
        Some(Err(e)) => {
            let _ = fs::remove_file(temp_output);
            Err(flc!("core_failed_to_process_video", file = video_path, reason = e))
        }
        Some(Ok(output)) => {
            if !output.status.success() {
                let connected = format!("{} - {}", output.stdout, output.stderr);
                if connected.to_lowercase().contains("unknown encoder") {
                    return Err(flc!(
                        "core_ffmpeg_unknown_encoder",
                        file = video_path,
                        encoder = codec_name
                    ));
                }
                error!(
                    "FFmpeg failed to transcode video \"{}\" with status {}. Stdout: {}, Stderr: {}",
                    video_path, output.status, output.stdout, output.stderr
                );
                let _ = fs::remove_file(temp_output);
                return Err(flc!(
                    "core_ffmpeg_error",
                    file = video_path,
                    code = output.status.to_string(),
                    reason = output.stderr
                ));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "video_converter_tests.rs"]
mod tests;
