use std::{
    fs::metadata,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use czkawka_core::{
    common::image::{ImgResizeOptions, check_if_can_display_image, load_image_from_path},
    helpers::debug_timer::Timer,
    re_exported::Image,
};
use log::{debug, error};
use slint::ComponentHandle;

use crate::{
    ActiveTab, Callabler, GuiState, LoadImagePreviewRequest, MainWindow, Settings, shared_models::SharedModels,
};

struct PreviewLoadResult {
    image_path: String,
    rgba_pixels: Vec<u8>,
    width: u32,
    height: u32,
    timer_report: String,
}

pub(crate) fn connect_show_preview(app: &MainWindow, shared_models: Arc<Mutex<SharedModels>>) {
    let preview_generation = Arc::new(AtomicU64::new(0));
    let a = app.as_weak();
    app.global::<Callabler>().on_load_image_preview(move |request| {
        let LoadImagePreviewRequest {
            path: image_path,
            crop_left,
            crop_top,
            crop_right,
            crop_bottom,
            original_width: orig_width,
            original_height: orig_height,
        } = request;
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let generation = preview_generation.fetch_add(1, Ordering::Relaxed) + 1;

        let settings = app.global::<Settings>();
        let gui_state = app.global::<GuiState>();

        let active_tab = gui_state.get_active_tab();

        if !((active_tab == ActiveTab::SimilarImages && settings.get_similar_images_show_image_preview())
            || ((active_tab == ActiveTab::DuplicateFiles || active_tab == ActiveTab::ExactFilenames)
                && settings.get_duplicate_image_preview())
            || ((active_tab == ActiveTab::SimilarVideos || active_tab == ActiveTab::VideoOptimizer)
                && settings.get_video_thumbnails_preview()))
        {
            set_preview_visible(&gui_state, None);
            return;
        }

        if !check_if_can_display_image(&image_path) {
            set_preview_visible(&gui_state, None);
            return;
        }

        // Video Thumbnails files can be empty if generation failed or thumbnails are disabled
        if metadata(&image_path).is_ok_and(|m| m.len() == 0) {
            set_preview_visible(&gui_state, None);
            return;
        }

        // Do not load the same image again
        if image_path == gui_state.get_preview_image_path() {
            return;
        }

        let images_in_thumbnails_line = if active_tab == ActiveTab::VideoOptimizer {
            shared_models
                .lock()
                .expect("Failed to lock model mutex")
                .shared_video_optimizer_state
                .as_ref()
                .map_or(1, |state| {
                    state.get_params().get_generate_number_of_items_in_thumbnail_grid()
                })
        } else {
            1
        };

        let path = image_path.to_string();

        let preview_generation_done = preview_generation.clone();
        let app_weak = a.clone();

        let images_in_thumbnails_line = images_in_thumbnails_line as u32;

        std::thread::spawn(move || {
            let Some(loaded) = load_preview_in_background(
                Path::new(&path),
                crop_left,
                crop_top,
                crop_right,
                crop_bottom,
                orig_width,
                orig_height,
                images_in_thumbnails_line,
            ) else {
                let _ = slint::invoke_from_event_loop(move || {
                    if !is_current_generation(&preview_generation_done, generation) {
                        return;
                    }
                    let Some(app) = app_weak.upgrade() else {
                        return;
                    };
                    let gui_state = app.global::<GuiState>();
                    set_preview_visible(&gui_state, None);
                });
                return;
            };

            let _ = slint::invoke_from_event_loop(move || {
                if !is_current_generation(&preview_generation_done, generation) {
                    return;
                }
                let Some(app) = app_weak.upgrade() else {
                    return;
                };
                let gui_state = app.global::<GuiState>();
                if gui_state.get_preview_image_path() == loaded.image_path.as_str() {
                    return;
                }
                gui_state.set_preview_image(convert_into_slint_image(
                    &loaded.rgba_pixels,
                    loaded.width,
                    loaded.height,
                ));
                debug!("{}", loaded.timer_report);
                set_preview_visible(&gui_state, Some(loaded.image_path.as_str()));
            });
        });
    });
}

fn is_current_generation(preview_generation: &AtomicU64, generation: u64) -> bool {
    preview_generation.load(Ordering::Relaxed) == generation
}

fn load_preview_in_background(
    path: &Path,
    crop_left: i32,
    crop_top: i32,
    crop_right: i32,
    crop_bottom: i32,
    orig_width: i32,
    orig_height: i32,
    images_in_thumbnails_line: u32,
) -> Option<PreviewLoadResult> {
    let (mut timer, img) = load_image(path)?;

    let (width, height) = (img.width(), img.height());
    let mut rgba = img.into_rgba8();

    if crop_left != -1 && crop_top != -1 && crop_right != -1 && crop_bottom != -1 && orig_width > 0 && orig_height > 0 {
        draw_crop_rectangle_on_image(
            &mut rgba,
            width,
            crop_left,
            crop_top,
            crop_right,
            crop_bottom,
            orig_width as u32,
            orig_height as u32,
            images_in_thumbnails_line,
        );
        timer.checkpoint("cropping image");
    }

    timer.checkpoint("preparing preview buffer");

    let timer_report = timer.report("total", true);
    Some(PreviewLoadResult {
        image_path: path.to_string_lossy().into_owned(),
        rgba_pixels: rgba,
        width,
        height,
        timer_report,
    })
}

fn set_preview_visible(gui_state: &GuiState, preview: Option<&str>) {
    if let Some(preview) = preview {
        gui_state.set_preview_image_path(preview.into());
        gui_state.set_preview_visible(true);
    } else {
        gui_state.set_preview_image_path("".into());
        gui_state.set_preview_visible(false);
    }
}

fn convert_into_slint_image(rgba: &[u8], width: u32, height: u32) -> slint::Image {
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(rgba, width, height);
    slint::Image::from_rgba8(buffer)
}

fn load_image(image_path: &Path) -> Option<(Timer, Image)> {
    if !image_path.is_file() {
        return None;
    }

    let mut debug_timer = Timer::new("Loading and converting image in slint");

    let img = match load_image_from_path(
        &image_path.to_string_lossy(),
        Some(ImgResizeOptions {
            max_width: 1024,
            max_height: 1024,
        }),
    ) {
        Ok(img) => img.image,
        Err(e) => {
            error!("Failed to load image \"{}\": {e}", image_path.to_string_lossy());
            return None;
        }
    };

    debug_timer.checkpoint("loading image");

    Some((debug_timer, img))
}

fn draw_crop_rectangle_on_image(
    buf: &mut [u8],
    buf_width: u32,
    crop_left: i32,
    crop_top: i32,
    crop_right: i32,
    crop_bottom: i32,
    original_width: u32,
    _original_height: u32,
    images_in_thumbnails_line: u32,
) {
    let width = buf_width / images_in_thumbnails_line;
    let height = (buf.len() / 4) as u32 / buf_width / images_in_thumbnails_line;

    let scale_factor = original_width as f32 / width as f32;

    let crop_left = (crop_left as f32 / scale_factor).round() as i32;
    let crop_top = (crop_top as f32 / scale_factor).round() as i32;
    let crop_right = (crop_right as f32 / scale_factor).round() as i32;
    let crop_bottom = (crop_bottom as f32 / scale_factor).round() as i32;

    let l = (crop_left.max(0) as u32).min(width.saturating_sub(1));
    let t = (crop_top.max(0) as u32).min(height.saturating_sub(1));
    let r = (crop_right.max(0) as u32).min(width.saturating_sub(1));
    let b = (crop_bottom.max(0) as u32).min(height.saturating_sub(1));

    if l > r || t > b {
        return;
    }

    let thickness = (width.max(height) / 100 * images_in_thumbnails_line).max(2);

    for x_im in 0..images_in_thumbnails_line {
        for y_im in 0..images_in_thumbnails_line {
            for side in [-1, 1] {
                for th in 0..(thickness as i32 / 2) {
                    let th_val = side * th;

                    let top_y = (t as i32 + th_val) as u32;
                    let bottom_y = (b as i32 - th_val) as u32;
                    let left_x = (l as i32) as u32;
                    let right_x = (r as i32) as u32;

                    for x in left_x..=right_x {
                        for y in [top_y, bottom_y] {
                            if (0..height).contains(&y) && (0..width).contains(&x) {
                                put_pixel(
                                    buf,
                                    buf_width,
                                    x + x_im * width,
                                    y + y_im * height,
                                    get_pixel_color(x, y),
                                );
                            }
                        }
                    }

                    let top_y = (t as i32) as u32;
                    let bottom_y = (b as i32) as u32;
                    let left_x = (l as i32 + th_val) as u32;
                    let right_x = (r as i32 - th_val) as u32;

                    for y in top_y..=bottom_y {
                        for x in [left_x, right_x] {
                            if (0..height).contains(&y) && (0..width).contains(&x) {
                                put_pixel(
                                    buf,
                                    buf_width,
                                    x + x_im * width,
                                    y + y_im * height,
                                    get_pixel_color(x, y),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

fn put_pixel(buf: &mut [u8], buf_width: u32, x: u32, y: u32, color: [u8; 4]) {
    let start = (y as usize * buf_width as usize + x as usize) * 4;
    buf[start..start + 4].copy_from_slice(&color);
}

#[inline]
fn get_pixel_color(x: u32, y: u32) -> [u8; 4] {
    match (x + y) % 9 {
        0 => [127u8, 0u8, 0u8, 255u8],
        1 => [0u8, 127u8, 0u8, 255u8],
        2 => [0u8, 0u8, 127u8, 255u8],
        3 => [255u8, 255u8, 0u8, 255u8],
        4 => [0u8, 255u8, 255u8, 255u8],
        5 => [255u8, 0u8, 255u8, 255u8],
        6 => [255u8, 255u8, 255u8, 255u8],
        7 => [128u8, 0u8, 128u8, 255u8],
        8 => [0u8, 0u8, 0u8, 255u8],
        _ => unreachable!("Modulo 9 should always be in 0..8"),
    }
}
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::is_current_generation;

    #[test]
    fn preview_generation_rejects_stale_results() {
        let generation = AtomicU64::new(1);
        assert!(is_current_generation(&generation, 1));
        generation.fetch_add(1, Ordering::Relaxed);
        assert!(!is_current_generation(&generation, 1));
    }
}
