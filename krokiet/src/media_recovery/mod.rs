mod jpeg;
mod probe;
mod scan;
mod storage;

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

use rfd::FileDialog;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use self::{
    probe::Feature,
    scan::{Item, Kind, Preview},
    storage::Root,
};
use crate::{GuiState, MainWindow, MediaRecoveryState, RecoveryRow, Translations, flk, settings::collect_settings};

#[derive(Clone, Default)]
struct Session {
    preview: Arc<Mutex<Option<Preview>>>,
    stop: Arc<AtomicBool>,
}

fn feature_text(feature: Feature) -> String {
    match feature {
        Feature::Credentials => flk!("recovery_credentials"),
        Feature::VideoAlpha => flk!("recovery_video_alpha"),
        Feature::Hdr => "HDR".into(),
        Feature::DolbyVision => "Dolby Vision".into(),
        Feature::UltraHdr => "Ultra HDR".into(),
        Feature::GainMap => flk!("recovery_gain"),
        Feature::Spatial => flk!("recovery_spatial"),
        Feature::Depth => flk!("recovery_z"),
        Feature::AuxiliaryImage => flk!("recovery_aux"),
        Feature::MotionPhoto => flk!("recovery_motion"),
        Feature::Animation => flk!("recovery_dynamic"),
        Feature::AnimatedAlpha => flk!("recovery_anim_alpha"),
        Feature::StaticAlpha => flk!("recovery_opacity"),
        Feature::HighBitDepth => flk!("recovery_depth"),
        Feature::SpecialColor => flk!("recovery_other"),
        Feature::MultiImage => flk!("recovery_multi"),
        Feature::MultiVideo => flk!("recovery_tracks"),
        Feature::SpecialVideo => flk!("recovery_video"),
        Feature::SpecialAudio => flk!("recovery_audio"),
        Feature::Attachments => flk!("recovery_attachments"),
    }
}

fn model_row(index: usize, item: &Item) -> RecoveryRow {
    let detail = match &item.finished {
        Some(Err(e)) => e.to_string(),
        Some(Ok(())) => flk!("recovery_ok"),
        None => match &item.kind {
            Kind::Error(e) => e.clone(),
            Kind::Media(features) => features
                .iter()
                .copied()
                .map(feature_text)
                .collect::<Vec<_>>()
                .join("  ·  "),
            Kind::PixelOnly => flk!("recovery_unavailable"),
            Kind::Reversible(_) => flk!("recovery_reversible"),
            Kind::Sidecar => flk!("recovery_sidecar"),
        },
    };
    RecoveryRow {
        id: i32::try_from(index).unwrap_or(-1),
        relative: item.path.to_string_lossy().as_ref().into(),
        detail: detail.into(),
        selectable: item.selectable(),
        marked: item.selected,
        problem: item.needs_review(),
        completed: matches!(item.finished, Some(Ok(()))),
    }
}

fn set_count(state: &MediaRecoveryState, count: i32) {
    state.set_selected_count(count);
    state.set_selection(flk!("recovery_picked", count = count).into());
}

fn render(app: &MainWindow, preview: &Preview, category: i32) {
    let state = app.global::<MediaRecoveryState>();
    let rows = preview
        .items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.visible(category))
        .map(|(index, item)| model_row(index, item))
        .collect::<Vec<_>>();
    let count = rows.iter().filter(|r| r.marked).count();
    state.set_rows(ModelRc::new(VecModel::from(rows)));
    set_count(&state, i32::try_from(count).unwrap_or(i32::MAX));
}

fn available(app: &MainWindow) -> bool {
    let state = app.global::<MediaRecoveryState>();
    state.get_opened()
        && !state.get_busy()
        && !app.get_scanning()
        && !app.get_processing()
        && !app.global::<GuiState>().get_file_dialog_open()
}

fn reset(app: &MainWindow, session: &Session) {
    let state = app.global::<MediaRecoveryState>();
    state.set_category(0);
    state.set_rows(ModelRc::default());
    state.set_status("".into());
    state.set_moving(false);
    set_count(&state, 0);
    *session.preview.lock().expect("Recovery preview lock poisoned") = None;
}

fn finish(app: &MainWindow) {
    app.global::<GuiState>().set_file_dialog_open(false);
    app.global::<MediaRecoveryState>().set_busy(false);
}

fn worker<T: Send + 'static>(
    app: &MainWindow,
    task: impl FnOnce() -> io::Result<T> + Send + 'static,
    complete: impl FnOnce(&MainWindow, T) + Send + 'static,
) {
    let weak = app.as_weak();
    app.global::<MediaRecoveryState>().set_busy(true);
    let result = std::thread::Builder::new()
        .name("media-recovery".into())
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task))
                .unwrap_or_else(|_| Err(io::Error::other(flk!("recovery_interrupted"))));
            if let Err(error) = weak.upgrade_in_event_loop(move |app| {
                finish(&app);
                match outcome {
                    Ok(value) => complete(&app, value),
                    Err(error) => app
                        .global::<MediaRecoveryState>()
                        .set_status(flk!("recovery_failed", error = error.to_string()).into()),
                }
            }) {
                log::warn!("Could not deliver recovery results: {error}");
            }
        });
    if let Err(error) = result {
        finish(app);
        app.global::<MediaRecoveryState>()
            .set_status(flk!("recovery_failed", error = error.to_string()).into());
    }
}

fn progress(app: &MainWindow, label: String) -> impl Fn(usize) + Sync + Send + 'static {
    app.global::<MediaRecoveryState>().set_status(label.as_str().into());
    let weak = app.as_weak();
    let start = Instant::now();
    let previous = AtomicU64::new(0);
    move |count| {
        let interval = start.elapsed().as_millis() as u64 / 250;
        if previous.fetch_max(interval, Ordering::Relaxed) < interval {
            let text = format!("{label}   {count}");
            if let Err(error) = weak.upgrade_in_event_loop(move |app| {
                app.global::<MediaRecoveryState>().set_status(text.into());
            }) {
                log::warn!("Could not display recovery progress: {error}");
            }
        }
    }
}

fn start_scan(app: &MainWindow, session: &Session) {
    let state = app.global::<MediaRecoveryState>();
    if state.get_source().is_empty() {
        return;
    }
    reset(app, session);
    let source = PathBuf::from(state.get_source().as_str());
    let jpeg_mode = state.get_jpeg();
    let session = session.clone();
    session.stop.store(false, Ordering::Relaxed);
    let stop = Arc::clone(&session.stop);
    let report = progress(app, flk!("recovery_busy"));
    worker(
        app,
        move || scan::run(&source, jpeg_mode, &stop, report),
        move |app, preview| {
            let state = app.global::<MediaRecoveryState>();
            let review = preview.items.iter().filter(|item| item.needs_review()).count();
            let found = preview
                .items
                .iter()
                .filter(|item| matches!(item.kind, Kind::Media(_) | Kind::Reversible(_)))
                .count();
            let summary = flk!(
                "recovery_scan_summary",
                count = preview.checked,
                found = found,
                review = review
            );
            state.set_status(if session.stop.load(Ordering::Relaxed) {
                format!("{}  {summary}", flk!("recovery_cancelled")).into()
            } else {
                summary.into()
            });
            render(app, &preview, 0);
            *session.preview.lock().expect("Recovery preview lock poisoned") = Some(preview);
        },
    );
}

fn start_apply(app: &MainWindow, session: &Session) {
    let state = app.global::<MediaRecoveryState>();
    if state.get_selected_count() == 0 || state.get_destination().is_empty() {
        return;
    }
    let output = PathBuf::from(state.get_destination().as_str());
    let moving = !state.get_jpeg() && state.get_moving();
    let references = collect_settings(app).included_paths_referenced;
    let session = session.clone();
    session.stop.store(false, Ordering::Relaxed);
    let stop = Arc::clone(&session.stop);
    let shared = Arc::clone(&session.preview);
    let report = progress(app, flk!("recovery_writing"));
    worker(
        app,
        move || {
            let output = Root::new(&output)?;
            let mut guard = shared
                .lock()
                .map_err(|_| io::Error::other(flk!("recovery_interrupted")))?;
            let preview = guard
                .as_mut()
                .ok_or_else(|| io::Error::other(flk!("recovery_changed")))?;
            preview.apply(&output, moving, &references, &stop, report);
            Ok(())
        },
        move |app, ()| {
            let state = app.global::<MediaRecoveryState>();
            let guard = session.preview.lock().expect("Recovery preview lock poisoned");
            if let Some(preview) = guard.as_ref() {
                let done = preview
                    .items
                    .iter()
                    .filter(|item| matches!(item.finished, Some(Ok(()))))
                    .count();
                let failed = preview
                    .items
                    .iter()
                    .filter(|item| matches!(item.finished, Some(Err(_))))
                    .count();
                let pending = preview.items.iter().filter(|item| item.selected).count();
                let summary = flk!("recovery_done_summary", done = done, failed = failed, pending = pending);
                state.set_status(if session.stop.load(Ordering::Relaxed) {
                    format!("{}  {summary}", flk!("recovery_cancelled")).into()
                } else {
                    summary.into()
                });
                state.set_moving(false);
                render(app, preview, state.get_category());
            }
        },
    );
}

fn connect_selection(app: &MainWindow, session: &Session) {
    let state = app.global::<MediaRecoveryState>();
    let weak = app.as_weak();
    let shared = Arc::clone(&session.preview);
    state.on_mark(move |row_index, selected| {
        let Some(app) = weak.upgrade().filter(available) else {
            return;
        };
        let state = app.global::<MediaRecoveryState>();
        let rows = state.get_rows();
        let Ok(index) = usize::try_from(row_index) else { return };
        let Some(mut row) = rows.row_data(index) else { return };
        let Ok(id) = usize::try_from(row.id) else { return };
        let mut guard = shared.lock().expect("Recovery preview lock poisoned");
        let Some(item) = guard.as_mut().and_then(|p| p.items.get_mut(id)) else {
            return;
        };
        if item.selectable() && item.selected != selected {
            item.selected = selected;
            row.marked = selected;
            rows.set_row_data(index, row);
            let count = state.get_selected_count() + if selected { 1 } else { -1 };
            set_count(&state, count);
        }
    });
    let weak = app.as_weak();
    let shared = Arc::clone(&session.preview);
    state.on_mark_all(move |selected| {
        let Some(app) = weak.upgrade().filter(available) else {
            return;
        };
        let category = app.global::<MediaRecoveryState>().get_category();
        if let Some(preview) = shared.lock().expect("Recovery preview lock poisoned").as_mut() {
            for item in &mut preview.items {
                item.selected = selected && item.selectable() && item.visible(category);
            }
            render(&app, preview, category);
        }
    });
    let weak = app.as_weak();
    let shared = Arc::clone(&session.preview);
    state.on_filter(move |category| {
        let Some(app) = weak.upgrade().filter(available) else {
            return;
        };
        if let Some(preview) = shared.lock().expect("Recovery preview lock poisoned").as_mut() {
            for item in &mut preview.items {
                item.selected = false;
            }
            render(&app, preview, category);
        }
    });
}

pub(crate) fn connect(app: &MainWindow) {
    app.global::<MediaRecoveryState>()
        .set_supported(cfg!(any(target_os = "macos", target_os = "linux")));
    let session = Session::default();
    connect_selection(app, &session);
    let state = app.global::<MediaRecoveryState>();
    let weak = app.as_weak();
    let current = session.clone();
    state.on_clear(move || {
        if let Some(app) = weak.upgrade().filter(available) {
            reset(&app, &current);
            let state = app.global::<MediaRecoveryState>();
            state.set_source("".into());
            state.set_destination("".into());
        }
    });
    let weak = app.as_weak();
    let current = session.clone();
    state.on_choose(move |destination, single| {
        let Some(app) = weak.upgrade().filter(available) else {
            return;
        };
        let translations = app.global::<Translations>();
        let title = if destination {
            translations.get_recovery_dest_text()
        } else {
            translations.get_recovery_source_text()
        };
        app.global::<GuiState>().set_file_dialog_open(true);
        let current = current.clone();
        worker(
            &app,
            move || {
                let dialog = FileDialog::new().set_title(title.as_str());
                let path = if single {
                    dialog.pick_file()
                } else {
                    dialog.pick_folder()
                };
                path.map(|p| {
                    p.into_os_string()
                        .into_string()
                        .map_err(|_| io::Error::other(flk!("recovery_path_error")))
                })
                .transpose()
            },
            move |app, path| {
                let Some(path) = path else { return };
                let state = app.global::<MediaRecoveryState>();
                if destination {
                    state.set_destination(path.into());
                } else {
                    state.set_source(path.into());
                    state.set_destination("".into());
                    start_scan(app, &current);
                }
            },
        );
    });
    let weak = app.as_weak();
    let current = session.clone();
    state.on_scan(move || {
        if let Some(app) = weak.upgrade().filter(available) {
            start_scan(&app, &current);
        }
    });
    let weak = app.as_weak();
    let current = session.clone();
    state.on_apply(move || {
        if let Some(app) = weak.upgrade().filter(available) {
            start_apply(&app, &current);
        }
    });
    let weak = app.as_weak();
    state.on_stop(move || {
        session.stop.store(true, Ordering::Relaxed);
        if let Some(app) = weak.upgrade() {
            app.global::<MediaRecoveryState>()
                .set_status(flk!("recovery_stopping").into());
        }
    });
}
