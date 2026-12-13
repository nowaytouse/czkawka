use std::{
    collections::BTreeMap,
    io::{self, BufRead, BufReader, Read},
    mem,
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use crossbeam_channel::Sender;
use rayon::prelude::*;

use super::{SimilarVideos, VideosEntry, core::exclude_same_size_and_resolution};
use crate::common::{
    ffmpeg_utils::VideoTool,
    model::WorkContinueStatus,
    progress_data::{ProgressData, SimilarVideosMode, SimilarVideosStage, ToolStage},
    progress_stop_handler::prepare_thread_handler_common,
};

const ENTRIES: &str = concat!(
    "packet=stream_index,pts,dts,duration,flags,size,data_hash:packet_side_data:",
    "stream=index,codec_name,codec_type,profile,level,width,height,pix_fmt,sample_aspect_ratio,color_range,color_space,",
    "color_transfer,color_primaries,chroma_location,sample_rate,channels,channel_layout,time_base,extradata_hash,nb_read_packets:",
    "stream_disposition:stream_side_data:stream_tags="
);

impl SimilarVideos {
    pub(super) fn group_exact_packets(
        &mut self,
        stop: &Arc<AtomicBool>,
        sender: Option<&Sender<ProgressData>>,
    ) -> WorkContinueStatus {
        let stage = ToolStage::SimilarVideos(SimilarVideosMode::VisualHash, SimilarVideosStage::CalculatingHashes);
        let progress = prepare_thread_handler_common(sender, stage, self.videos_to_check.len(), 0);
        let entries: Vec<_> = mem::take(&mut self.videos_to_check)
            .into_par_iter()
            .map(|(_, entry)| {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                let result = packet_fingerprint(&entry.path, stop)
                    .map_err(|error| format!("{}: {error}", entry.path.display()))
                    .map(|hash| (hash, entry));
                progress.increase_items(1);
                Some(result)
            })
            .while_some()
            .collect();
        progress.join_thread();
        if stop.load(Ordering::Relaxed) {
            return WorkContinueStatus::Stop;
        }

        let mut groups = BTreeMap::<[u8; 32], Vec<VideosEntry>>::new();
        for result in entries {
            match result {
                Ok((hash, entry)) => groups.entry(hash).or_default().push(entry),
                Err(error) => self.common_data.text_messages.warnings.push(error),
            }
        }
        let matches = groups
            .into_values()
            .filter(|g| g.len() > 1)
            .map(|g| g.into_iter().map(Self::read_video_properties).collect())
            .collect();
        self.similar_vectors =
            exclude_same_size_and_resolution(matches, self.params.exclude_videos_with_same_size, false);
        let status = if self.params.generate_thumbnails {
            self.create_thumbnails(sender, stop)
        } else if stop.load(Ordering::Relaxed) {
            WorkContinueStatus::Stop
        } else {
            WorkContinueStatus::Continue
        };
        self.remove_from_reference_folders();
        self.count_groups();
        status
    }
}

/// Fingerprint all demuxed packets, timestamps and stream descriptors. Container tags and chapters are outside this comparison.
fn packet_fingerprint(path: &Path, stop: &AtomicBool) -> io::Result<[u8; 32]> {
    let mut child = VideoTool::Ffprobe
        .command()?
        .args([
            "-v",
            "error",
            "-show_data_hash",
            "sha256",
            "-show_entries",
            ENTRIES,
            "-of",
            "default",
            "-i",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("ffprobe stdout was explicitly piped");
    let stderr = child.stderr.take().expect("ffprobe stderr was explicitly piped");
    thread::scope(|scope| {
        let report = scope.spawn(move || hash_report(BufReader::new(stdout)));
        let diagnostics = scope.spawn(move || {
            let mut stderr = BufReader::new(stderr);
            let mut prefix = Vec::new();
            stderr.by_ref().take(4096).read_to_end(&mut prefix)?;
            io::copy(&mut stderr, &mut io::sink())?;
            io::Result::Ok(prefix)
        });
        let status = loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                child.wait()?;
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Scan cancelled"));
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(Duration::from_millis(50)),
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(error);
                }
            }
        };
        let diagnostics = diagnostics
            .join()
            .map_err(|_| io::Error::other("ffprobe diagnostic reader stopped"))??;
        let result = report
            .join()
            .map_err(|_| io::Error::other("ffprobe packet reader stopped"))?;
        if !status.success() || !diagnostics.is_empty() {
            return Err(io::Error::other(format!(
                "ffprobe {status}: {}",
                String::from_utf8_lossy(&diagnostics).trim()
            )));
        }
        result
    })
}

fn hash_report(mut reader: impl BufRead) -> io::Result<[u8; 32]> {
    let mut hash = blake3::Hasher::new();
    let mut line = String::new();
    let (mut packets, mut hashes, mut stream_packets) = (0_u64, 0_u64, 0_u64);
    let mut complete = false;
    let (mut video_stream, mut has_video_packets) = (false, false);
    loop {
        line.clear();
        let read = reader.by_ref().take(1 << 20).read_line(&mut line)?;
        if read == 0 {
            break;
        }
        if read == 1 << 20 {
            return Err(io::Error::other("ffprobe report field exceeds 1 MiB"));
        }
        hash.update(line.as_bytes());
        complete = line.trim_end() == "[/STREAM]";
        match line.trim_end() {
            "[PACKET]" => packets += 1,
            "[STREAM]" => video_stream = false,
            "codec_type=video" => video_stream = true,
            value
                if value
                    .strip_prefix("data_hash=SHA256:")
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())) =>
            {
                hashes += 1;
            }
            value if value.starts_with("nb_read_packets=") => {
                let count = value.trim_start_matches("nb_read_packets=").parse::<u64>().unwrap_or(0);
                has_video_packets |= video_stream && count > 0;
                stream_packets = stream_packets.saturating_add(count);
            }
            _ => (),
        }
    }
    if !complete || !has_video_packets || packets == 0 || packets != hashes || packets != stream_packets {
        return Err(io::Error::other("Incomplete video packet hashes"));
    }
    Ok(*hash.finalize().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::hash_report;

    #[test]
    fn exact_packets_reject_audio_only_empty_and_partial_reports() {
        let packet = format!("[PACKET]\ndata_hash=SHA256:{}\n[/PACKET]\n", "a".repeat(64));
        let video = "[STREAM]\ncodec_type=video\nnb_read_packets=1\n[/STREAM]\n";
        hash_report(format!("{packet}{video}").as_bytes()).unwrap();
        hash_report(format!("{packet}[STREAM]\ncodec_type=audio\nnb_read_packets=1\n[/STREAM]\n").as_bytes())
            .unwrap_err();
        hash_report(video.as_bytes()).unwrap_err();
        hash_report(format!("{packet}[PACKET]\n[/PACKET]\n{video}").as_bytes()).unwrap_err();
    }
}
