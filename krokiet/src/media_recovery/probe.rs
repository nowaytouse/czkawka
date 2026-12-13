use std::{
    collections::BTreeSet,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

mod container;
mod extra;
use container::check_stop;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Feature {
    Hdr,
    DolbyVision,
    UltraHdr,
    GainMap,
    Spatial,
    Depth,
    AuxiliaryImage,
    MotionPhoto,
    Animation,
    AnimatedAlpha,
    VideoAlpha,
    StaticAlpha,
    HighBitDepth,
    SpecialColor,
    MultiImage,
    MultiVideo,
    SpecialVideo,
    SpecialAudio,
    Attachments,
    Credentials,
}

pub(super) fn supported(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "jpg"
            | "jpeg"
            | "jpe"
            | "png"
            | "apng"
            | "webp"
            | "gif"
            | "tif"
            | "tiff"
            | "heic"
            | "heics"
            | "heifs"
            | "hif"
            | "mpo"
            | "avifs"
            | "dng"
            | "heif"
            | "avif"
            | "jxl"
            | "exr"
            | "mp4"
            | "mov"
            | "m4v"
            | "mkv"
            | "webm"
            | "avi"
            | "mts"
            | "m2ts"
            | "3gp"
            | "m2t"
            | "ts"
            | "mxf"
            | "mks"
            | "m2v"
            | "h265"
            | "hevc"
    )
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn is_image(ext: &str) -> bool {
    matches!(
        ext,
        "jpg"
            | "jpeg"
            | "jpe"
            | "png"
            | "apng"
            | "webp"
            | "gif"
            | "tif"
            | "tiff"
            | "heic"
            | "heics"
            | "heifs"
            | "hif"
            | "mpo"
            | "avifs"
            | "dng"
            | "heif"
            | "avif"
            | "jxl"
            | "exr"
    )
}

// ExifTool startup dominates small images. Bind records by full path, never by output order.
// A failed batch falls back to individual probes so one bad file cannot hide its siblings.
pub(super) fn metadata(paths: &[&Path], stop: &AtomicBool) -> Result<Vec<Value>, String> {
    check_stop(stop)?;
    let output = run("exiftool", &["-G1:4", "-s", "-j", "-a", "-n", "--"], paths, stop)?;
    serde_json::from_slice(&output).map_err(|e| format!("invalid exiftool output: {e}"))
}

pub(super) fn probe(path: &Path, stop: &AtomicBool) -> Result<Vec<Feature>, String> {
    check_stop(stop)?;
    let path = path.canonicalize().map_err(|e| format!("cannot open media: {e}"))?;
    let record = metadata(&[&path], stop)?.pop().ok_or("no metadata record")?;
    classify(&path, &record, stop)
}

pub(super) fn classify(path: &Path, record: &Value, stop: &AtomicBool) -> Result<Vec<Feature>, String> {
    let tags = record.as_object().ok_or("invalid exiftool output")?;
    if tags.keys().any(|k| k.ends_with(":Error")) || !tags.keys().any(|k| k.ends_with(":FileType")) {
        return Err("unreadable or unrecognized media".into());
    }
    let ext = extension(path);
    let detected = tags
        .iter()
        .find(|(key, _)| key.ends_with(":FileTypeExtension"))
        .and_then(|(_, value)| value.as_str())
        .map_or(ext, str::to_ascii_lowercase);
    let image = is_image(&detected);
    let mut features = BTreeSet::new();
    let mut alpha = false;
    inspect_tags(tags, &mut features, &mut alpha);
    if matches!(detected.as_str(), "tif" | "tiff")
        && tags.keys().any(|k| k.starts_with("IFD1:") || k.starts_with("SubIFD"))
    {
        features.insert(Feature::MultiImage);
    }
    container::inspect_container(path, &mut features, &mut alpha, stop)?;
    if detected == "jxl" {
        extra::inspect_jxl(path, stop, &mut features, &mut alpha)?;
    }
    if !image || matches!(detected.as_str(), "avif" | "avifs" | "gif" | "webp" | "apng") {
        let mut args = vec![
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_streams",
            "-show_format",
            "-show_chapters",
            "-of",
            "json",
        ];
        if !image {
            // Some encoders put the Dolby Vision RPU only in the video, with no stream declaration.
            args.extend([
                "-read_intervals",
                "%+#20",
                "-show_frames",
                "-show_entries",
                "frame=media_type:frame_side_data=side_data_type:stream:format:chapter",
            ]);
        }
        args.push("-i");
        let data = run("ffprobe", &args, &[path], stop)?;
        let json: Value = serde_json::from_slice(&data).map_err(|e| format!("invalid ffprobe output: {e}"))?;
        inspect_streams(&json, image, &mut features, &mut alpha)?;
    }
    if image && alpha {
        features.insert(if features.contains(&Feature::Animation) {
            Feature::AnimatedAlpha
        } else {
            Feature::StaticAlpha
        });
    }
    Ok(features.into_iter().collect())
}

fn run(tool: &str, args: &[&str], paths: &[&Path], stop: &AtomicBool) -> Result<Vec<u8>, String> {
    fn spawn(tool: &str, args: &[&str], paths: &[&Path]) -> std::io::Result<std::process::Child> {
        Command::new(tool)
            .args(args)
            .args(paths)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    }
    let mut child = match spawn(tool, args, paths) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => spawn(&format!("/opt/homebrew/bin/{tool}"), args, paths),
        result => result,
    }
    .map_err(|e| format!("cannot start {tool}: {e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("cannot read {tool} output"))?;
    let reader = thread::spawn(move || {
        let mut out = Vec::new();
        stdout.take(4 * 1024 * 1024 + 1).read_to_end(&mut out).map(|_| out)
    });
    let started = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) || started.elapsed() > Duration::from_secs(60) {
            child.kill().map_err(|e| format!("cannot stop {tool}: {e}"))?;
            child.wait().map_err(|e| format!("cannot wait for {tool}: {e}"))?;
            let _ = reader.join();
            return Err(if stop.load(Ordering::Relaxed) {
                "cancelled".into()
            } else {
                format!("{tool} timed out")
            });
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = reader
                    .join()
                    .map_err(|_| format!("{tool} output reader failed"))?
                    .map_err(|e| format!("cannot read {tool} output: {e}"))?;
                if !status.success() {
                    return Err(format!("{tool} could not read media"));
                }
                if output.len() > 4 * 1024 * 1024 {
                    return Err(format!("{tool} output exceeded limit"));
                }
                return Ok(output);
            }
            Ok(None) => thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(format!("cannot wait for {tool}: {e}")),
        }
    }
}

fn positive(value: &Value) -> bool {
    match value {
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64().is_some_and(|n| n > 0.0),
        Value::String(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "false" | "no" | "none" | "unknown" | "normal" | "mono" | "undefined"
        ),
        Value::Array(v) => v.iter().any(positive),
        _ => false,
    }
}

fn inspect_tags(tags: &serde_json::Map<String, Value>, features: &mut BTreeSet<Feature>, alpha: &mut bool) {
    for (key, value) in tags {
        let group = key.split(':').next().unwrap_or("");
        let name = key.rsplit(':').next().unwrap_or("");
        let text = value.as_str().unwrap_or("").to_ascii_lowercase();
        extra::inspect_tag(group, name, value, features);
        if group.starts_with("JUMBF") || group.starts_with("C2PA") {
            features.insert(Feature::Credentials);
        }
        match name {
            "MotionPhoto" | "MicroVideo" | "MicroVideoOffset" if positive(value) => {
                features.insert(Feature::MotionPhoto);
            }
            "ProjectionType" if group.contains("GPano") && positive(value) => {
                features.insert(Feature::Spatial);
            }
            "StereoMode" | "Stereo3D" if positive(value) => {
                features.insert(Feature::Spatial);
            }
            "Version" | "GainMapVersion" | "GainMapMax" | "HDRCapacityMax"
                if group.contains("hdrgm") && positive(value) =>
            {
                features.insert(Feature::UltraHdr);
                features.insert(Feature::GainMap);
            }
            "AuxiliaryImageType" | "AuxiliaryImage" | "AuxiliaryType" if positive(value) => {
                if text.contains("alpha") {
                    *alpha = true;
                } else if text.contains("depth") || text.contains("disparity") {
                    features.insert(Feature::Depth);
                } else if text.contains("gain") || text.contains("hdr") {
                    features.insert(Feature::GainMap);
                } else {
                    features.insert(Feature::AuxiliaryImage);
                }
            }
            "BitsPerSample" | "ImagePixelDepth" => {
                if value
                    .to_string()
                    .split(|c: char| !c.is_ascii_digit())
                    .filter_map(|v| v.parse::<u32>().ok())
                    .any(|n| n > 8 && n <= 64)
                {
                    features.insert(Feature::HighBitDepth);
                }
            }
            "ColorComponents" if value.as_u64().is_some_and(|v| v == 4) => {
                features.insert(Feature::SpecialColor);
            }
            "ColorSpace" if text == "cmyk" || text == "ycck" => {
                features.insert(Feature::SpecialColor);
            }
            "NumberOfImages" | "MPFNumberOfImages" if value.as_u64().is_some_and(|v| v > 1) => {
                features.insert(Feature::MultiImage);
            }
            "TransferCharacteristics" if matches!(value.as_u64(), Some(16 | 18)) => {
                features.insert(Feature::Hdr);
            }
            "FrameCount" | "NumberOfFrames" if value.as_u64().is_some_and(|v| v > 1) => {
                features.insert(Feature::Animation);
            }
            "AlphaChannel" if positive(value) => *alpha = true,
            "TransparentColor" if group == "GIF" => *alpha = true,
            _ => {}
        }
    }
}

fn inspect_streams(
    json: &Value,
    image: bool,
    features: &mut BTreeSet<Feature>,
    alpha: &mut bool,
) -> Result<(), String> {
    let streams = json["streams"]
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or("ffprobe found no streams")?;
    if let Some(frames) = json["frames"].as_array() {
        for frame in frames {
            inspect_side_data(frame, features);
        }
    }
    let mut video_count = 0;
    let mut audio_count = 0;
    for stream in streams {
        let kind = stream["codec_type"].as_str().unwrap_or("");
        if kind == "video" {
            if stream["disposition"]["attached_pic"].as_u64() == Some(1) {
                features.insert(Feature::Attachments);
            } else {
                video_count += 1;
            }
            inspect_video(
                stream,
                image,
                features,
                alpha,
                json["format"]["format_name"].as_str() == Some("gif"),
            );
        } else if kind == "audio" {
            audio_count += 1;
            let codec = stream["codec_name"].as_str().unwrap_or("");
            let channels = stream["channels"].as_u64().unwrap_or(0);
            let rate = number(&stream["sample_rate"]);
            if channels > 2
                || rate > 48000
                || number(&stream["bits_per_raw_sample"]) > 16
                || matches!(codec, "truehd" | "dts" | "mlp" | "eac3" | "ac3" | "iamf" | "apac")
                || codec.starts_with("dsd_")
                || codec.starts_with("pcm_f")
            {
                features.insert(Feature::SpecialAudio);
            }
        } else if matches!(kind, "subtitle" | "attachment" | "data") {
            features.insert(Feature::Attachments);
        }
    }
    if !image && video_count > 1 {
        features.insert(Feature::MultiVideo);
    }
    if !image && *alpha {
        features.insert(Feature::VideoAlpha);
        features.insert(Feature::SpecialVideo);
    }
    if audio_count > 1 {
        features.insert(Feature::SpecialAudio);
    }
    if json["chapters"].as_array().is_some_and(|v| !v.is_empty()) {
        features.insert(Feature::Attachments);
    }
    Ok(())
}

fn number(v: &Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}

fn inspect_video(s: &Value, image: bool, features: &mut BTreeSet<Feature>, alpha: &mut bool, gif: bool) {
    let pix = s["pix_fmt"].as_str().unwrap_or("");
    if (!gif
        && (pix.starts_with("yuva")
            || pix.starts_with("rgba")
            || pix.starts_with("bgra")
            || pix.starts_with("argb")
            || pix.starts_with("abgr")
            || pix.starts_with("gbrap")
            || pix.starts_with("ya")))
        || s["tags"]["alpha_mode"].as_str() == Some("1")
    {
        *alpha = true;
    }
    if number(&s["bits_per_raw_sample"]) > 8
        || ["p9", "p10", "p12", "p14", "p16", "48", "64"]
            .iter()
            .any(|suffix| pix.contains(suffix))
    {
        features.insert(Feature::HighBitDepth);
    }
    if image && number(&s["nb_frames"]) > 1 {
        features.insert(Feature::Animation);
    }
    if matches!(s["color_transfer"].as_str(), Some("smpte2084" | "arib-std-b67")) {
        features.insert(Feature::Hdr);
    }
    if !image {
        let sar = s["sample_aspect_ratio"].as_str().unwrap_or("");
        let field = s["field_order"].as_str().unwrap_or("");
        if (!sar.is_empty() && sar != "1:1" && sar != "0:1" && sar != "N/A")
            || (!field.is_empty() && field != "unknown" && field != "progressive")
            || pix.contains("422")
            || pix.contains("444")
            || pix.starts_with("gbr")
            || pix.starts_with("rgb")
            || pix.starts_with("bgr")
            || pix.starts_with("xyz")
            || matches!(s["color_transfer"].as_str(), Some("log100" | "log316"))
            || matches!(
                s["codec_name"].as_str(),
                Some("prores" | "rawvideo" | "dnxhd" | "cfhd" | "r210")
            )
            || s["disposition"]["multilayer"].as_u64() == Some(1)
        {
            features.insert(Feature::SpecialVideo);
        }
    }
    if s["tags"]["stereo_mode"]
        .as_str()
        .is_some_and(|v| !matches!(v, "" | "mono" | "2D"))
    {
        features.insert(Feature::Spatial);
    }
    inspect_side_data(s, features);
}

fn inspect_side_data(s: &Value, features: &mut BTreeSet<Feature>) {
    if let Some(side) = s["side_data_list"].as_array() {
        for item in side {
            match item["side_data_type"].as_str().unwrap_or("") {
                "DOVI configuration record"
                | "DOVI metadata"
                | "Dolby Vision Metadata"
                | "Dolby Vision RPU Data"
                | "DOVI RPU Data" => {
                    features.insert(Feature::DolbyVision);
                }
                "HDR Dynamic Metadata SMPTE2094-40 (HDR10+)"
                | "HDR Dynamic Metadata SMPTE2094-10 (HDR Vivid)"
                | "Dynamic HDR Plus"
                | "Mastering display metadata"
                | "Content light level metadata"
                | "Ambient viewing environment" => {
                    features.insert(Feature::Hdr);
                }
                "Stereo 3D" | "Spherical Mapping" => {
                    features.insert(Feature::Spatial);
                }
                "Film grain parameters" => {
                    features.insert(Feature::SpecialVideo);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "probe/tests.rs"]
mod tests;
