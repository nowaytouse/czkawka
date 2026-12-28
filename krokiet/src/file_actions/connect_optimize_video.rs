use std::{
    path::MAIN_SEPARATOR,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crossbeam_channel::Sender;
use czkawka_core::{
    common::progress_data::ProgressData,
    tools::video_optimizer::{
        HardwareEncoder, NoiseReductionMethod, VideoCropFixParams, VideoCropSingleFixParams, VideoTranscodeFixParams,
    },
};
use slint::{ComponentHandle, Weak};

use crate::{
    Callabler, GuiState, MainWindow, Settings,
    common::IntDataVideoOptimizer,
    model_operations::model_processor::{MessageType, ModelProcessor, ProcessFunction},
    settings::collect_combo_box_settings,
    simpler_model::{SimplerSingleMainListModel, ToSimplerVec},
};

pub(crate) fn connect_optimize_video(
    app: &MainWindow,
    progress_sender: Sender<ProgressData>,
    stop_flag: Arc<AtomicBool>,
) {
    let a = app.as_weak();

    let progress_sender_crop = progress_sender.clone();
    let stop_flag_crop = stop_flag.clone();
    app.global::<Callabler>().on_crop_video_items(move || {
        let weak_app = a.clone();
        let progress_sender = progress_sender_crop.clone();
        let stop_flag = stop_flag_crop.clone();
        stop_flag.store(false, Ordering::Relaxed);
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();

        ModelProcessor::new(active_tab).crop_selected_videos(
            progress_sender,
            weak_app,
            stop_flag,
            crop_parameters(&app),
        );
    });

    let a2 = app.as_weak();
    app.global::<Callabler>().on_reencode_video_items(move || {
        let weak_app = a2.clone();
        let progress_sender = progress_sender.clone();
        let stop_flag = stop_flag.clone();
        stop_flag.store(false, Ordering::Relaxed);
        let app = a2.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();

        let settings = app.global::<Settings>();
        let combo = collect_combo_box_settings(&app);
        let codec = combo.video_optimizer_video_codec.value;
        let fail_if_bigger = settings.get_popup_reencode_video_fail_if_bigger();
        let overwrite_files = settings.get_popup_reencode_video_overwrite_files();
        let video_quality = settings.get_popup_reencode_video_quality();

        let max_dimensions = settings.get_popup_reencode_video_limit_video_size().then(|| {
            let max_width = settings
                .get_popup_reencode_video_max_width()
                .parse::<u32>()
                .unwrap_or(1920);
            let max_height = settings
                .get_popup_reencode_video_max_height()
                .parse::<u32>()
                .unwrap_or(1920);
            (max_width, max_height)
        });

        let max_fps = settings
            .get_popup_reencode_video_limit_fps()
            .then(|| settings.get_popup_reencode_video_max_fps().parse::<u32>().unwrap_or(60));

        let noise_reduction = combo.video_optimizer_noise_reduction.value;
        let noise_reduction_strength = settings.get_video_optimizer_sub_noise_reduction_strength().round() as u32;
        let use_custom_command = settings.get_video_optimizer_sub_use_custom_command();
        let custom_ffmpeg_command =
            use_custom_command.then(|| settings.get_video_optimizer_sub_custom_command().to_string());
        let hardware_encoder = settings
            .get_video_optimizer_sub_hardware_encoder_value()
            .to_lowercase()
            .parse::<HardwareEncoder>()
            .unwrap_or_default();

        let params = VideoTranscodeFixParams {
            codec,
            hardware_encoder,
            quality: video_quality.round() as u32,
            fail_if_not_smaller: fail_if_bigger,
            overwrite_original: overwrite_files,
            max_dimensions,
            max_fps,
            noise_reduction,
            noise_reduction_strength,
            custom_ffmpeg_command,
        };
        ModelProcessor::new(active_tab).optimize_selected_videos(progress_sender, weak_app, stop_flag, params);
    });

    let a3 = app.as_weak();
    app.global::<Callabler>().on_generate_video_optimizer_template(move || {
        let app = a3.upgrade().expect("Failed to upgrade app :(");
        let settings = app.global::<Settings>();
        let combo = collect_combo_box_settings(&app);
        let codec = combo.video_optimizer_video_codec.value;
        let quality = settings.get_popup_reencode_video_quality().round() as u32;
        let nr = combo.video_optimizer_noise_reduction.value;
        let nr_strength = settings.get_video_optimizer_sub_noise_reduction_strength().round() as u32;
        let limit = settings.get_popup_reencode_video_limit_video_size();
        let max_w = settings
            .get_popup_reencode_video_max_width()
            .parse::<u32>()
            .unwrap_or(1920);
        let max_h = settings
            .get_popup_reencode_video_max_height()
            .parse::<u32>()
            .unwrap_or(1920);
        let limit_fps = settings.get_popup_reencode_video_limit_fps();
        let max_fps = settings.get_popup_reencode_video_max_fps().parse::<u32>().unwrap_or(60);

        let mut parts: Vec<String> = vec![
            "ffmpeg".into(),
            "-i".into(),
            "{PATH}".into(),
            "-nostdin".into(),
            "-c:v".into(),
            codec.as_str().into(),
            "-crf".into(),
            quality.to_string(),
        ];
        let mut filters: Vec<String> = Vec::new();
        if limit {
            filters.push(format!(
                "scale='min({max_w},iw):min({max_h},ih):force_original_aspect_ratio=decrease'"
            ));
        }
        if let Some(f) = nr.to_ffmpeg_filter(nr_strength) {
            filters.push(f);
        }
        if limit_fps {
            filters.push(format!("fps={max_fps}"));
        }
        if !filters.is_empty() {
            parts.extend(["-vf".into(), filters.join(",")]);
        }
        parts.extend(["-c:a".into(), "copy".into()]);

        settings.set_video_optimizer_sub_custom_command(parts.join(" ").into());
    });
}

fn crop_parameters(app: &MainWindow) -> VideoCropFixParams {
    let settings = app.global::<Settings>();
    let combo = collect_combo_box_settings(app);
    let reencode = settings.get_popup_crop_video_reencode();
    VideoCropFixParams {
        overwrite_original: settings.get_popup_crop_video_overwrite_files(),
        target_codec: reencode.then_some(combo.video_optimizer_video_codec.value),
        quality: reencode.then(|| settings.get_popup_crop_video_quality().round() as u32),
        crop_mechanism: combo.video_optimizer_crop_type.value,
    }
}

fn needs_transcode(params: &VideoTranscodeFixParams, codec: &str, width: u32, height: u32) -> bool {
    params.custom_ffmpeg_command.is_some()
        || codec != params.codec.as_ffprobe_codec_name()
        || params
            .max_dimensions
            .is_some_and(|(max_width, max_height)| width > max_width || height > max_height)
        || params.max_fps.is_some()
        || params.noise_reduction != NoiseReductionMethod::None
}

impl ModelProcessor {
    fn optimize_selected_videos(
        self,
        progress_sender: Sender<ProgressData>,
        weak_app: Weak<MainWindow>,
        stop_flag: Arc<AtomicBool>,
        params: VideoTranscodeFixParams,
    ) {
        let model = self
            .active_tab
            .get_tool_model(&weak_app.upgrade().expect("Failed to upgrade app :("));
        let mut simpler_model = model.to_simpler_enumerated_vec();
        thread::spawn(move || {
            let path_idx = self.active_tab.get_str_path_idx();
            let name_idx = self.active_tab.get_str_name_idx();
            let size_idx = self.active_tab.get_int_size_idx();
            let codec_idx = self.active_tab.get_str_video_codec_idx();

            // An Ok from the worker counts as a completed file and removes its row.
            // Exclude no-ops from the queue before computing totals instead.
            for (_, item) in &mut simpler_model {
                item.checked = item.checked
                    && needs_transcode(
                        &params,
                        &item.val_str[codec_idx],
                        item.val_int[IntDataVideoOptimizer::Width as usize] as u32,
                        item.val_int[IntDataVideoOptimizer::Height as usize] as u32,
                    );
            }
            let stop_flag_clone = stop_flag.clone();
            let optimize_fnc = move |data: &SimplerSingleMainListModel| {
                let full_path = format!("{}{MAIN_SEPARATOR}{}", data.val_str[path_idx], data.val_str[name_idx]);
                optimize_single_video(&stop_flag_clone, &full_path, data.get_size(size_idx), &params)
            };

            self.process_and_update_gui_state(
                &weak_app,
                stop_flag,
                &progress_sender,
                simpler_model,
                &ProcessFunction::Simple(Box::new(optimize_fnc)),
                MessageType::OptimizeVideo,
                true,
            );
        });
    }

    fn crop_selected_videos(
        self,
        progress_sender: Sender<ProgressData>,
        weak_app: Weak<MainWindow>,
        stop_flag: Arc<AtomicBool>,
        params: VideoCropFixParams,
    ) {
        let model = self
            .active_tab
            .get_tool_model(&weak_app.upgrade().expect("Failed to upgrade app :("));
        let simpler_model = model.to_simpler_enumerated_vec();

        thread::spawn(move || {
            let path_idx = self.active_tab.get_str_path_idx();
            let name_idx = self.active_tab.get_str_name_idx();
            let size_idx = self.active_tab.get_int_size_idx();
            let codec_idx = self.active_tab.get_str_video_codec_idx();

            let rect_left_idx = IntDataVideoOptimizer::RectLeft as usize;
            let rect_top_idx = IntDataVideoOptimizer::RectTop as usize;
            let rect_right_idx = IntDataVideoOptimizer::RectRight as usize;
            let rect_bottom_idx = IntDataVideoOptimizer::RectBottom as usize;

            let stop_flag_clone = stop_flag.clone();
            let crop_fnc = move |data: &SimplerSingleMainListModel| {
                let full_path = format!("{}{MAIN_SEPARATOR}{}", data.val_str[path_idx], data.val_str[name_idx]);
                let original_size = data.get_size(size_idx);
                let codec = &data.val_str[codec_idx];

                let left = data.val_int[rect_left_idx] as u32;
                let top = data.val_int[rect_top_idx] as u32;
                let right = data.val_int[rect_right_idx] as u32;
                let bottom = data.val_int[rect_bottom_idx] as u32;

                crop_single_video(
                    &stop_flag_clone,
                    &full_path,
                    original_size,
                    VideoCropSingleFixParams {
                        overwrite_original: params.overwrite_original,
                        target_codec: params.target_codec,
                        quality: params.quality,
                        crop_rectangle: (left, top, right, bottom),
                        crop_mechanism: params.crop_mechanism,
                    },
                    codec,
                )
            };

            self.process_and_update_gui_state(
                &weak_app,
                stop_flag,
                &progress_sender,
                simpler_model,
                &ProcessFunction::Simple(Box::new(crop_fnc)),
                MessageType::OptimizeVideo,
                true,
            );
        });
    }
}

#[cfg(not(test))]
fn optimize_single_video(
    stop_flag: &Arc<AtomicBool>,
    video_path: &str,
    original_size: u64,
    transcode_params: &VideoTranscodeFixParams,
) -> Result<(), String> {
    czkawka_core::tools::video_optimizer::core::process_video(stop_flag, video_path, original_size, transcode_params)
}

#[cfg(test)]
fn optimize_single_video(
    _stop_flag: &Arc<AtomicBool>,
    video_path: &str,
    _original_size: u64,
    _transcode_params: &VideoTranscodeFixParams,
) -> Result<(), String> {
    if video_path.contains("test_error") {
        return Err(format!("Test error for item: {video_path}"));
    }
    Ok(())
}

#[cfg(not(test))]
fn crop_single_video(
    stop_flag: &Arc<AtomicBool>,
    full_path: &str,
    _original_size: u64,
    params: VideoCropSingleFixParams,
    codec: &str,
) -> Result<(), String> {
    czkawka_core::tools::video_optimizer::core::fix_video_crop(
        std::path::Path::new(full_path),
        &params,
        stop_flag,
        codec,
    )
}

#[cfg(test)]
fn crop_single_video(
    _stop_flag: &Arc<AtomicBool>,
    video_path: &str,
    _original_size: u64,
    _params: VideoCropSingleFixParams,
    _codec: &str,
) -> Result<(), String> {
    if video_path.contains("test_error") {
        return Err(format!("Test error for item: {video_path}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use czkawka_core::tools::video_optimizer::VideoCodec;

    use super::*;

    #[test]
    fn same_codec_skips_only_when_no_filter_is_requested() {
        let mut params = VideoTranscodeFixParams {
            codec: VideoCodec::H264,
            hardware_encoder: HardwareEncoder::None,
            quality: 21,
            fail_if_not_smaller: false,
            overwrite_original: false,
            max_dimensions: None,
            max_fps: None,
            noise_reduction: NoiseReductionMethod::None,
            noise_reduction_strength: 4,
            custom_ffmpeg_command: None,
        };
        let same = |params: &VideoTranscodeFixParams| needs_transcode(params, "h264", 128, 96);
        assert!(!same(&params));
        assert!(needs_transcode(&params, "hevc", 128, 96));
        params.max_dimensions = Some((128, 96));
        assert!(!same(&params));
        params.max_dimensions = Some((64, 96));
        assert!(same(&params));
        params.max_dimensions = Some((128, 48));
        assert!(same(&params));
        params.max_dimensions = None;
        params.max_fps = Some(12);
        assert!(same(&params));
        params.max_fps = None;
        params.noise_reduction = NoiseReductionMethod::Hqdn3d;
        assert!(same(&params));
        params.noise_reduction = NoiseReductionMethod::None;
        params.custom_ffmpeg_command = Some("-c:v libx264".into());
        assert!(same(&params));
    }

    #[cfg(any(feature = "winit_software", feature = "software"))]
    #[test]
    fn crop_uses_its_own_displayed_quality_only_when_reencoding() {
        use std::rc::Rc;

        use slint::platform::{Platform, WindowAdapter, software_renderer::MinimalSoftwareWindow};

        struct Headless;

        impl Platform for Headless {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(MinimalSoftwareWindow::new(Default::default()))
            }
        }

        slint::platform::set_platform(Box::new(Headless)).unwrap();
        let app = MainWindow::new().unwrap();
        let settings = app.global::<Settings>();
        settings.set_video_optimizer_sub_video_quality(41.);
        settings.set_popup_reencode_video_quality(33.);
        settings.set_popup_crop_video_quality(16.6);
        settings.set_popup_crop_video_overwrite_files(true);
        settings.set_popup_crop_video_reencode(true);
        let crop = crop_parameters(&app);
        assert!(crop.overwrite_original);
        assert!(crop.target_codec.is_some());
        assert_eq!(crop.quality, Some(17));
        settings.set_popup_crop_video_reencode(false);
        let crop = crop_parameters(&app);
        assert_eq!((crop.target_codec, crop.quality), (None, None));
    }
}
