#[cfg(any(target_os = "linux", target_os = "macos"))]
mod supported {
    use std::{
        io,
        path::PathBuf,
        sync::{Arc, Mutex, MutexGuard},
    };

    use rfd::FileDialog;
    use slint::ComponentHandle;

    use crate::{
        ActiveTab, Callabler, FolderMirrorState, GuiState, MainWindow,
        file_protection::{PROTECTED_FILES, ProtectedFiles},
        filename_privacy::{Plan, Target},
        flk,
        model_operations::replace_results_after_removal,
        settings::collect_settings,
        shared_models::SharedModels,
    };

    struct Prepared {
        target: Target,
        plan: Plan,
        restore: bool,
        references: Vec<PathBuf>,
        prompt: String,
    }

    pub(crate) fn connect(app: &MainWindow, shared: Arc<Mutex<SharedModels>>) {
        app.global::<GuiState>().set_privacy_available(true);
        let pending = Arc::new(Mutex::new(None::<Prepared>));
        let weak = app.as_weak();
        let prepared = Arc::clone(&pending);
        app.global::<Callabler>().on_filename_privacy(move |restore| {
            let Some(app) = weak.upgrade() else { return };
            if app.get_scanning()
                || app.get_processing()
                || app.global::<GuiState>().get_file_dialog_open()
                || app.global::<GuiState>().get_active_tab() != ActiveTab::ExactFilenames
            {
                return;
            }
            let references = collect_settings(&app).included_paths_referenced;
            let prepared = Arc::clone(&prepared);
            background(
                &app,
                move || prepare(restore, references),
                move |app, result| match result {
                    Ok(Some(next)) if next.plan.len() != 0 => {
                        let prompt = next.prompt.clone();
                        *prepared.lock().expect("Filename privacy pending plan mutex poisoned") = Some(next);
                        present(app, prompt, true);
                    }
                    Ok(Some(_)) => present(app, flk!("privacy_empty"), false),
                    Ok(None) => finish(app),
                    Err(error) => present(app, message_for_error(&error, false), false),
                },
            );
        });

        let weak = app.as_weak();
        app.global::<Callabler>().on_filename_privacy_answer(move |accepted| {
            let Some(app) = weak.upgrade() else { return };
            let state = app.global::<GuiState>();
            if state.get_privacy_busy() || state.get_privacy_message().is_empty() {
                return;
            }
            let selected = pending
                .lock()
                .expect("Filename privacy pending plan mutex poisoned")
                .take();
            let Some(selected) = selected.filter(|_| accepted && state.get_privacy_confirming()) else {
                finish(&app);
                return;
            };
            let shared = Arc::clone(&shared);
            background(
                &app,
                move || apply(selected),
                move |app, (result, attempted)| {
                    if attempted {
                        app.global::<FolderMirrorState>().invoke_invalidate_preview();
                        shared
                            .lock()
                            .expect("Shared scan models mutex poisoned")
                            .shared_exact_filenames_state = None;
                        replace_results_after_removal(app, ActiveTab::ExactFilenames, Vec::new());
                    }
                    let message = match result {
                        Ok(changed) => flk!("privacy_done", count = changed),
                        Err(error) => message_for_error(&error, attempted),
                    };
                    present(app, message, false);
                },
            );
        });
    }

    fn background<T: Send + 'static>(
        app: &MainWindow,
        work: impl FnOnce() -> T + Send + 'static,
        complete: impl FnOnce(&MainWindow, T) + Send + 'static,
    ) {
        let state = app.global::<GuiState>();
        state.set_privacy_message("".into());
        state.set_privacy_confirming(false);
        state.set_privacy_busy(true);
        state.set_file_dialog_open(true);
        let weak = app.as_weak();
        if let Err(error) = std::thread::Builder::new()
            .name("filename-privacy".into())
            .spawn(move || {
                let result = work();
                if let Err(error) = weak.upgrade_in_event_loop(move |app| complete(&app, result)) {
                    log::debug!("Filename privacy window closed before completion: {error}");
                }
            })
        {
            present(app, message_for_error(&error, false), false);
        }
    }

    fn present(app: &MainWindow, message: String, confirming: bool) {
        let state = app.global::<GuiState>();
        state.set_privacy_busy(false);
        state.set_privacy_confirming(confirming);
        if !confirming {
            app.set_text_summary_text(message.clone().into());
        }
        state.set_privacy_message(message.into());
    }

    fn finish(app: &MainWindow) {
        let state = app.global::<GuiState>();
        state.set_privacy_message("".into());
        state.set_privacy_confirming(false);
        state.set_privacy_busy(false);
        state.set_file_dialog_open(false);
    }

    fn message_for_error(error: &io::Error, attempted: bool) -> String {
        let mut message = flk!("privacy_error", reason = error.to_string());
        if attempted {
            message.push('\n');
            message.push_str(&flk!("privacy_recover"));
        }
        message
    }

    fn verify(target: &Target, references: &[PathBuf]) -> io::Result<MutexGuard<'static, ProtectedFiles>> {
        let protected = PROTECTED_FILES
            .lock()
            .map_err(|_| io::Error::other(crate::flk!("privacy_err_unavailable")))?;
        if let Some(error) = protected.storage_error() {
            return Err(io::Error::other(error.to_owned()));
        }
        target.guard(references.iter().chain(&protected.files).cloned())?;
        Ok(protected)
    }

    fn prepare(restore: bool, references: Vec<PathBuf>) -> io::Result<Option<Prepared>> {
        let Some(folder) = FileDialog::new().set_title(flk!("privacy_pick_target")).pick_folder() else {
            return Ok(None);
        };
        let backup = if restore {
            FileDialog::new().set_title(flk!("privacy_open_backup")).pick_file()
        } else {
            FileDialog::new()
                .set_title(flk!("privacy_pick_backup"))
                .set_file_name("private-filenames.json")
                .save_file()
        };
        let Some(backup) = backup else { return Ok(None) };
        let target = Target::open(&folder, &backup)?;
        drop(verify(&target, &references)?);
        let plan = if restore { target.load()? } else { target.plan()? };
        let prompt = if restore {
            flk!(
                "privacy_confirm_restore",
                count = plan.len(),
                folder = folder.display().to_string(),
                backup = backup.display().to_string()
            )
        } else {
            flk!(
                "privacy_confirm_hide",
                count = plan.len(),
                folder = folder.display().to_string(),
                backup = backup.display().to_string()
            )
        };
        Ok(Some(Prepared {
            target,
            plan,
            restore,
            references,
            prompt,
        }))
    }

    fn apply(prepared: Prepared) -> (io::Result<usize>, bool) {
        let mut attempted = false;
        let result = (|| {
            let _guard = verify(&prepared.target, &prepared.references)?;
            let plan = if prepared.restore {
                prepared.plan
            } else {
                prepared.target.save(prepared.plan)?
            };
            attempted = true;
            prepared.target.run(&plan, prepared.restore)
        })();
        (result, attempted)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) use supported::connect;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn connect(_: &crate::MainWindow, _: std::sync::Arc<std::sync::Mutex<crate::shared_models::SharedModels>>) {}
