pub(crate) mod execute;
pub(crate) mod plan;

use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

pub(crate) use plan::{MirrorMode, Plan};
use slint::{ModelRc, SharedString, VecModel};

use crate::{SingleMainListModel, flk};

pub(crate) fn preview(
    a: &Path,
    b: &Path,
    archive: Option<&Path>,
    mode: MirrorMode,
    references: &[PathBuf],
) -> io::Result<Plan> {
    let plan = plan::build_plan_in_mode(a, b, archive, mode)?;
    with_protection(|protected| execute::check_safety(&plan, references, protected))?;
    Ok(plan)
}

pub(crate) fn apply(plan: &Plan, reference_dirs: &[PathBuf]) -> io::Result<Report> {
    with_protection(|protected| execute::apply(plan, reference_dirs, protected))
}

pub(crate) fn with_protection<T>(action: impl FnOnce(&HashSet<PathBuf>) -> io::Result<T>) -> io::Result<T> {
    let protected = crate::file_protection::PROTECTED_FILES
        .lock()
        .map_err(|_| io::Error::other("File protection is unavailable"))?;
    if let Some(error) = protected.storage_error() {
        return Err(io::Error::other(format!("File protection is unavailable: {error}")));
    }
    action(&protected.files)
}

impl Plan {
    pub(crate) fn matches_options(&self, mode: MirrorMode, grouped_trash: bool) -> bool {
        self.mode == mode && self.grouped_trash == grouped_trash
    }

    pub(crate) fn has_changes(&self) -> bool {
        !(self.move_files.is_empty()
            && self.archive_files.is_empty()
            && self.create_dirs.is_empty()
            && self.archive_dirs.is_empty()
            && self.copy_files.is_empty())
    }

    pub(crate) fn summary(&self) -> String {
        if self.mode == MirrorMode::Replica {
            let missing = self
                .b_entries
                .keys()
                .filter(|path| !self.a_entries.contains_key(*path))
                .count();
            let extras = self
                .a_entries
                .keys()
                .filter(|path| !self.b_entries.contains_key(*path))
                .count();
            let changed = self.archive_files.len() + self.archive_dirs.len() - extras;
            return flk!(
                "folder_mirror_replica_summary",
                missing = missing,
                changed = changed,
                extras = extras,
                kept = self.unchanged
            );
        }
        flk!(
            "folder_mirror_summary",
            kept = self.unchanged,
            moved = self.move_files.len(),
            files = self.archive_files.len(),
            folders = self.archive_dirs.len(),
            created = self.create_dirs.len(),
            missing = self.missing.len(),
            unresolved = self.blocked.len(),
        )
    }

    pub(crate) fn preview_rows(&self) -> Vec<[SharedString; 6]> {
        let mut rows = Vec::new();
        let copy = flk!("folder_mirror_replica_copy");
        let replace = flk!("folder_mirror_replica_replace");
        rows.extend(self.copy_files.iter().map(|path| {
            self.preview_row(
                if self.a_entries.contains_key(path) {
                    &replace
                } else {
                    &copy
                },
                Some(&self.b.join(path)),
                Some(&self.a.join(path)),
                self.template_hashes.get(path),
            )
        }));
        let move_file = flk!("folder_mirror_move_file");
        let move_content = flk!("organize_move_content");
        rows.extend(self.move_files.iter().map(|item| {
            let digest = self.source_hashes.get(&item.source);
            self.preview_row(
                if digest.is_some() { &move_content } else { &move_file },
                Some(&self.a.join(&item.source)),
                Some(&self.a.join(&item.destination)),
                digest,
            )
        }));
        let create_folder = flk!("folder_mirror_create_folder");
        rows.extend(
            self.create_dirs
                .iter()
                .map(|path| self.preview_row(&create_folder, None, Some(&self.a.join(path)), None)),
        );
        let (file_action, folder_action) = if self.grouped_trash {
            (flk!("organize_trash_file"), flk!("organize_trash_folder"))
        } else {
            (flk!("folder_mirror_archive_file"), flk!("folder_mirror_archive_folder"))
        };
        let preserve_replaced = flk!("folder_mirror_replica_preserve");
        for (action, paths) in [(file_action, &self.archive_files), (folder_action, &self.archive_dirs)] {
            rows.extend(paths.iter().map(|path| {
                let label = if self.mode == MirrorMode::Replica && self.b_entries.contains_key(path) {
                    &preserve_replaced
                } else {
                    &action
                };
                let mut row = self.preview_row(label, Some(&self.a.join(path)), None, self.source_hashes.get(path));
                if self.grouped_trash {
                    let label = flk!("organize_trash_destination", path = path.display().to_string());
                    row[2] = label.as_str().into();
                    row[5] = label.into();
                } else {
                    (row[2], row[5]) = self.preview_path(Some(&self.c.join("...").join("files").join(path)));
                }
                row
            }));
        }
        for (action, paths) in [
            (flk!("folder_mirror_missing_file"), &self.missing),
            (flk!("folder_mirror_unresolved"), &self.blocked),
        ] {
            rows.extend(
                paths.iter().map(|path| {
                    self.preview_row(&action, None, Some(&self.b.join(path)), self.template_hashes.get(path))
                }),
            );
        }
        for item in &self.suggestions {
            let label = match item.kind {
                plan::MediaKind::Image => flk!("organize_review_image"),
                plan::MediaKind::Video => flk!("organize_review_video"),
            };
            rows.push(self.preview_row(
                &label,
                Some(&self.a.join(&item.source)),
                Some(&self.b.join(&item.destination)),
                None,
            ));
        }
        let retained = flk!("folder_mirror_retained");
        rows.extend(
            self.ambiguous
                .iter()
                .map(|path| self.preview_row(&retained, Some(&self.a.join(path)), None, self.source_hashes.get(path))),
        );
        rows
    }

    fn preview_row(
        &self,
        action: &str,
        source: Option<&Path>,
        destination: Option<&Path>,
        hash: Option<&String>,
    ) -> [SharedString; 6] {
        let (source_label, source_path) = self.preview_path(source);
        let (destination_label, destination_path) = self.preview_path(destination);
        [
            action.into(),
            source_label,
            destination_label,
            hash.map_or_default(|text| text.as_str().into()),
            source_path,
            destination_path,
        ]
    }

    fn preview_path(&self, path: Option<&Path>) -> (SharedString, SharedString) {
        let Some(path) = path else { return Default::default() };
        let full: SharedString = path.to_string_lossy().as_ref().into();
        for (label, root) in [("A", &self.a), ("B", &self.b), ("C", &self.c)] {
            if let Ok(relative) = path.strip_prefix(root) {
                return (format!("{label}/{}", relative.display()).into(), full);
            }
        }
        (full.clone(), full)
    }
}

pub(crate) fn preview_model(rows: Vec<[SharedString; 6]>) -> ModelRc<SingleMainListModel> {
    ModelRc::new(VecModel::from(
        rows.into_iter()
            .map(|columns| SingleMainListModel {
                val_str: ModelRc::new(VecModel::from(Vec::from(columns))),
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    ))
}

pub(crate) struct Report {
    replica_verified: bool,
    archive: PathBuf,
    trash_batch: Option<String>,
    completed: usize,
    missing: usize,
    unresolved: usize,
}

impl Report {
    pub(crate) fn summary(&self) -> String {
        let report = if self.replica_verified {
            flk!(
                "folder_mirror_replica_report",
                completed = self.completed,
                archive = self.archive.display().to_string()
            )
        } else {
            flk!(
                "folder_mirror_report",
                completed = self.completed,
                archive = self.archive.display().to_string(),
                missing = self.missing,
                unresolved = self.unresolved,
            )
        };
        match &self.trash_batch {
            Some(batch) => format!("{} {report}", flk!("organize_trashed_batch", batch = batch.clone())),
            None => report,
        }
    }
}
