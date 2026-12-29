use std::thread;

use czkawka_core::{
    common::{
        consts::DEFAULT_THREAD_SIZE,
        format_time, split_path,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        similar_images,
        similar_images::{ImagesEntry, SimilarImages, SimilarImagesParameters, core::describe_image_match},
    },
};
use rayon::prelude::*;
use slint::{ComponentHandle, SharedString, Weak};

use crate::{
    ActiveTab, FileSizeMode, GuiState, MainWindow,
    common::{MAX_INT_DATA_SIMILAR_IMAGES, MAX_STR_DATA_SIMILAR_IMAGES, split_u64_into_i32s},
    connect_scan::{
        MessagesData, PlainRow, RowContent, ScanData, get_dt_timestamp_string, get_text_messages, grouped_rows,
        reset_selection_at_end, rows_into_model, set_common_settings,
    },
    flk,
    settings::model::{ComboBoxItems, SettingsCustom},
};

fn parameters(settings: &SettingsCustom, combo: &ComboBoxItems) -> SimilarImagesParameters {
    let hash_size: u16 = settings
        .similar_images_sub_hash_size
        .parse()
        .unwrap_or_else(|_| panic!("Cannot parse hash size {}", settings.similar_images_sub_hash_size));
    let size = settings.similar_images_size;
    let mut params = SimilarImagesParameters::new(
        settings.similar_images_sub_similarity as u32,
        hash_size,
        combo.image_hash_alg.value,
        combo.resize_algorithm.value,
        size.mode() == FileSizeMode::Different,
        settings.similar_images_sub_ignore_same_resolution,
        combo.image_geometric_invariance.value,
    )
    .with_size_filters(
        size.mode() == FileSizeMode::Equal,
        size.limit(settings.similar_images_sub_size_ratio),
    );
    params.exact_pixels = settings.similar_images_exact_pixels;
    params
}

pub(crate) fn scan_similar_images(a: Weak<MainWindow>, sd: ScanData) {
    thread::Builder::new()
        .stack_size(DEFAULT_THREAD_SIZE)
        .spawn(move || {
            let params = parameters(&sd.custom_settings, &sd.combo_box_items);
            let hash_size = params.hash_size;
            let exact_pixels = params.exact_pixels;
            let mut tool = SimilarImages::new(params);

            set_common_settings(&mut tool, &sd.custom_settings, &sd.stop_flag);

            tool.search(&sd.stop_flag, Some(&sd.progress_sender));

            let (critical, messages) = get_text_messages(&tool);

            let mut vector: Vec<_> = if tool.get_use_reference() {
                tool.get_similar_images_referenced()
                    .iter()
                    .cloned()
                    .map(|(original, others)| (Some(original), others))
                    .collect()
            } else {
                tool.get_similar_images()
                    .iter()
                    .cloned()
                    .map(|items| (None, items))
                    .collect()
            };

            for (_first_entry, vec_fe) in &mut vector {
                vec_fe.par_sort_unstable_by_key(|e| (e.difference, u64::MAX - e.size));
            }
            vector.sort_by_key(|(_header, vc)| u64::MAX - vc.iter().map(|e| e.size).sum::<u64>()); // Also sorts by size, to show the biggest groups first

            let info = tool.get_information();
            let stopped_search = tool.get_stopped_search();
            let items_found = info.number_of_duplicates;
            let groups = info.number_of_groups;
            sd.shared_models
                .lock()
                .expect("Mutex poisoned")
                .shared_similar_images_state = Some(tool);

            let messages_data = MessagesData { critical, messages };

            let rows = grouped_rows(vector, |fe| {
                prepare_data_model_similar_images(fe, hash_size, exact_pixels)
            });
            a.upgrade_in_event_loop(move |app| {
                write_similar_images_results(
                    &app,
                    rows,
                    messages_data,
                    info,
                    sd,
                    stopped_search,
                    hash_size,
                    items_found,
                    groups,
                );
            })
        })
        .expect("Cannot start thread - not much we can do here");
}
fn write_similar_images_results(
    app: &MainWindow,
    rows: Vec<PlainRow>,
    messages_data: MessagesData,
    info: similar_images::Info,
    sd: ScanData,
    stopped_search: bool,
    _hash_size: u16,
    items_found: usize,
    groups: usize,
) {
    let scanning_time_str = format_time(info.scanning_time);

    app.set_similar_images_model(rows_into_model(rows));
    if let Some(critical) = messages_data.critical {
        app.invoke_scan_ended(critical.into());
    } else {
        if !stopped_search && sd.basic_settings.play_audio_on_scan_completion {
            sd.audio_player.play_scan_completed();
        }
        let result_message = flk!(
            "rust_found_similar_images",
            items_found = items_found,
            groups = groups,
            time = scanning_time_str
        );
        if !stopped_search && sd.basic_settings.show_notification_on_scan_completion {
            crate::notification_manager::send_scan_completed_notification("Similar Images", &result_message);
        }
        app.invoke_scan_ended(result_message.into());
    }
    app.global::<GuiState>().set_info_text(messages_data.messages.into());
    reset_selection_at_end(app, ActiveTab::SimilarImages);
}
fn prepare_data_model_similar_images(fe: ImagesEntry, hash_size: u16, exact_pixels: bool) -> RowContent {
    let (directory, file) = split_path(fe.get_path());
    let data_model_str_arr: [SharedString; MAX_STR_DATA_SIMILAR_IMAGES] = [
        describe_image_match(fe.difference, hash_size, exact_pixels).into(),
        format_size_exact(fe.size).into(),
        format!("{}x{}", fe.width, fe.height).into(),
        file.into(),
        directory.into(),
        get_dt_timestamp_string(fe.get_modified_date()).into(),
    ];
    let data_model_str = data_model_str_arr.to_vec();
    let modification_split = split_u64_into_i32s(fe.get_modified_date());
    let size_split = split_u64_into_i32s(fe.size);
    let data_model_int_arr: [i32; MAX_INT_DATA_SIMILAR_IMAGES] = [
        modification_split.0,
        modification_split.1,
        size_split.0,
        size_split.1,
        fe.width as i32,
        fe.height as i32,
        (fe.width as u64 * fe.height as u64) as i32, // Limited to 2000MP, but using u64, because in cache it can exceed i32
        fe.difference as i32,
    ];
    let data_model_int = data_model_int_arr.to_vec();
    (data_model_str, data_model_int)
}

fn format_size_exact(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut divisor = 1_u64;
    let mut unit = UNITS[0];
    for candidate in UNITS.iter().skip(1) {
        if size < divisor.saturating_mul(1_000) {
            break;
        }
        divisor = divisor.saturating_mul(1_000);
        unit = candidate;
    }
    if divisor == 1 {
        format!("{size} {unit}")
    } else {
        let whole = size / divisor;
        let remainder = size % divisor;
        if remainder == 0 {
            format!("{whole} {unit}")
        } else {
            format!("{whole}.{remainder:0width$} {unit}", width = divisor.ilog10() as usize)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ImagesEntry, MAX_INT_DATA_SIMILAR_IMAGES, MAX_STR_DATA_SIMILAR_IMAGES, format_size_exact,
        prepare_data_model_similar_images,
    };

    #[cfg(any(feature = "winit_software", feature = "software"))]
    #[test]
    fn displayed_size_ratio_includes_the_boundary_but_not_one_more_byte() {
        use std::{
            fs,
            sync::{Arc, atomic::AtomicBool},
        };

        use czkawka_core::{
            common::{tool_data::CommonData, traits::Search},
            tools::similar_images::SimilarImages,
        };
        use image::{RgbImage, codecs::jpeg::JpegEncoder};

        use crate::settings::{
            collect_combo_box_settings, collect_settings,
            model::{BasicSettings, SettingsCustom},
            set_settings_to_gui,
        };

        let app = crate::test_common::headless_window();
        crate::zeroing_all_models(&app);
        crate::set_initial_gui_info::set_initial_gui_infos(&app);

        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg)
            .encode_image(&RgbImage::new(16, 16))
            .unwrap();
        // Vary the JPEG comment, keeping the decoded pixels identical.
        let temp = tempfile::tempdir().unwrap();
        let save = |name, bytes: usize| {
            let mut tagged = vec![0xff, 0xd8, 0xff, 0xfe];
            tagged.extend_from_slice(&u16::try_from(bytes - jpeg.len() - 2).unwrap().to_be_bytes());
            tagged.resize(bytes - jpeg.len() + 2, b'x');
            tagged.extend_from_slice(&jpeg[2..]);
            fs::write(temp.path().join(name), tagged).unwrap();
        };
        save("small.jpg", 10_000);

        let mut preset: SettingsCustom = serde_json::from_value(serde_json::json!({
            "similar_images_exact_pixels": true,
            "similar_images_sub_size_ratio_enabled": true,
            "included_paths": [temp.path()],
        }))
        .unwrap();
        for (ratio, maximum) in [
            (preset.similar_images_sub_size_ratio, 10_500),
            (1.3, 13_000),
            (1.375, 13_750),
        ] {
            preset.similar_images_sub_size_ratio = ratio;
            set_settings_to_gui(&app, &preset, &BasicSettings::default(), None);
            let saved = collect_settings(&app);
            assert_eq!(saved.included_paths, [temp.path().to_path_buf()]);
            let combo = collect_combo_box_settings(&app);
            for bytes in [maximum, maximum + 1] {
                save("large.jpg", bytes);
                let mut finder = SimilarImages::new(super::parameters(&saved, &combo));
                finder.set_included_paths(saved.included_paths.clone());
                finder.set_minimal_file_size(1);
                finder.set_use_cache(false);
                finder.search(&Arc::new(AtomicBool::new(false)), None);
                assert_eq!(finder.get_information().initial_found_files, 2);
                assert_eq!(
                    finder.get_similar_images().len(),
                    usize::from(bytes == maximum),
                    "limit {ratio}, size {bytes}"
                );
            }
            assert_eq!(saved.similar_images_sub_size_ratio, ratio);
        }
        preset.similar_images_sub_size_ratio = 1e100;
        set_settings_to_gui(&app, &preset, &BasicSettings::default(), None);
        let params = super::parameters(&collect_settings(&app), &collect_combo_box_settings(&app));
        assert!(params.size_ratio_enabled && params.size_ratio.is_finite());
    }

    #[test]
    fn exact_size_formatting_preserves_remainder() {
        assert_eq!(format_size_exact(999), "999 B");
        assert_eq!(format_size_exact(1_001), "1.001 KB");
        assert_eq!(format_size_exact(1_000_001), "1.000001 MB");
    }

    #[test]
    fn prepared_rows_keep_large_hash_sizes_and_exact_file_sizes() {
        let entry = ImagesEntry {
            path: std::env::temp_dir().join("krokiet-row-large-hash.png"),
            size: 1_001,
            width: 1,
            height: 1,
            modified_date: 0,
            hashes: Vec::new(),
            difference: 0,
        };
        let (strings, numbers) = prepare_data_model_similar_images(entry, 8192, false);
        assert_eq!(strings.len(), MAX_STR_DATA_SIMILAR_IMAGES);
        assert_eq!(numbers.len(), MAX_INT_DATA_SIMILAR_IMAGES);
        assert_eq!(strings[1].as_str(), "1.001 KB");
    }
}
