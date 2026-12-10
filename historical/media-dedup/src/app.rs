use egui::{Color32, RichText, ScrollArea, TextureHandle};
use std::path::PathBuf;
use crate::i18n::{I18n, Lang};
use crate::scanner;
use crate::duplicate;
use crate::protection::ProtectedFiles;
use crate::safety;
use crate::settings::{Settings, ThreadCount};

#[derive(PartialEq, Clone, Copy)]
enum ScanMode {
    SimilarImages,
    ExactDuplicates,
}

pub struct MediaDedupApp {
    scan_mode: ScanMode,
    hash_type: usize,
    hash_size: u32,
    max_distance: u32,
    size_ratio: f32,
    scan_paths: Vec<String>,
    reference_paths: Vec<String>,
    current_scan_path: String,
    current_ref_path: String,
    move_to_path: String,
    ignore_same_size: bool,
    results: Vec<FileEntry>,
    selected: Option<usize>,
    protected: ProtectedFiles,
    i18n: I18n,
    current_lang: Lang,
    preview_texture: Option<TextureHandle>,
    error_message: String,
    settings: Settings,
    show_settings: bool,
}

struct FileEntry {
    path: PathBuf,
    size: u64,
    is_protected: bool,
    is_selected: bool,
}

// Hash size to max hamming distance mapping (from czkawka)
const HASH_SIZES: [u32; 10] = [8, 16, 32, 64, 128, 256, 512, 1024, 2048, 4096];
const MAX_DISTANCES: [[u32; 6]; 10] = [
    [1, 2, 5, 7, 14, 40],
    [2, 5, 15, 30, 40, 40],
    [4, 10, 20, 40, 40, 40],
    [6, 20, 40, 40, 40, 40],
    [10, 30, 60, 100, 150, 200],
    [20, 60, 120, 200, 300, 400],
    [40, 120, 240, 400, 600, 800],
    [80, 240, 480, 800, 1200, 1600],
    [160, 480, 960, 1600, 2400, 3200],
    [320, 960, 1920, 3200, 4800, 6400],
];

fn get_max_distance_for_size(hash_size: u32) -> u32 {
    HASH_SIZES.iter()
        .position(|&s| s == hash_size)
        .and_then(|i| MAX_DISTANCES.get(i))
        .map(|arr| *arr.last().unwrap())
        .unwrap_or(40)
}

impl eframe::App for MediaDedupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let max_dist = get_max_distance_for_size(self.hash_size);
        if self.max_distance > max_dist {
            self.max_distance = max_dist;
        }

        egui::TopBottomPanel::top("top_panel").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("English").clicked() {
                    self.current_lang = Lang::En;
                    self.i18n = I18n::new(Lang::En);
                }
                if ui.button("简体中文").clicked() {
                    self.current_lang = Lang::Zh;
                    self.i18n = I18n::new(Lang::Zh);
                }
                ui.separator();
                if ui.button("⚙️ Settings").clicked() {
                    self.show_settings = !self.show_settings;
                }
            });
        });

        egui::SidePanel::left("controls").min_width(300.0).show(ctx, |ui| {
            ui.heading(self.i18n.t("similar_images"));
            ui.separator();

            if self.show_settings {
                ui.heading("Settings");
                ui.separator();

                ui.label("Thread Count:");
                let is_auto = matches!(self.settings.thread_count, ThreadCount::Auto);
                let mut thread_value = match self.settings.thread_count {
                    ThreadCount::Auto => Settings::max_threads(),
                    ThreadCount::Manual(n) => n,
                };

                ui.horizontal(|ui| {
                    if ui.radio(is_auto, "Auto").clicked() {
                        self.settings.thread_count = ThreadCount::Auto;
                        self.settings.save();
                    }
                    if ui.radio(!is_auto, "Manual").clicked() {
                        self.settings.thread_count = ThreadCount::Manual(num_cpus::get());
                        self.settings.save();
                    }
                });

                if !is_auto {
                    if ui.add(egui::Slider::new(&mut thread_value, 1..=Settings::max_threads()).text("Threads")).changed() {
                        self.settings.thread_count = ThreadCount::Manual(thread_value);
                        self.settings.save();
                    }
                }

                ui.label(format!("Current: {} threads", self.settings.get_thread_count()));
                ui.separator();

                if ui.button("Close Settings").clicked() {
                    self.show_settings = false;
                }
                return;
            }

            ui.label(self.i18n.t("scan_mode"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut self.scan_mode, ScanMode::SimilarImages, self.i18n.t("similar_images"));
                ui.radio_value(&mut self.scan_mode, ScanMode::ExactDuplicates, self.i18n.t("exact_duplicates"));
            });
            ui.separator();

            if self.scan_mode == ScanMode::SimilarImages {
                ui.label(self.i18n.t("hash_algorithm"));
                egui::ComboBox::from_id_salt("hash_type")
                    .selected_text(["Mean", "Gradient", "Blockhash", "VertGradient", "DoubleGradient"][self.hash_type])
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.hash_type, 0, "Mean");
                        ui.selectable_value(&mut self.hash_type, 1, "Gradient");
                        ui.selectable_value(&mut self.hash_type, 2, "Blockhash");
                        ui.selectable_value(&mut self.hash_type, 3, "VertGradient");
                        ui.selectable_value(&mut self.hash_type, 4, "DoubleGradient");
                    });

                egui::ComboBox::from_id_salt("hash_size")
                    .selected_text(format!("{}", self.hash_size))
                    .show_ui(ui, |ui| {
                        for &size in &HASH_SIZES {
                            ui.selectable_value(&mut self.hash_size, size, format!("{}", size));
                        }
                    });

                ui.add(egui::Slider::new(&mut self.max_distance, 0..=max_dist)
                    .text(format!("{} (max: {})", self.i18n.t("max_distance"), max_dist)));
                ui.add(egui::Slider::new(&mut self.size_ratio, 0.0..=1.0).text(self.i18n.t("size_ratio")));
                ui.checkbox(&mut self.ignore_same_size, self.i18n.t("ignore_same_size"));
            }

            ui.separator();
            ui.label(self.i18n.t("scan_paths"));
            for path in &self.scan_paths {
                ui.label(format!("• {}", path));
            }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.current_scan_path);
                if ui.button(self.i18n.t("add_path")).clicked() && !self.current_scan_path.is_empty() {
                    self.scan_paths.push(self.current_scan_path.clone());
                    self.current_scan_path.clear();
                }
                if ui.button(self.i18n.t("clear_paths")).clicked() {
                    self.scan_paths.clear();
                }
            });

            ui.label(self.i18n.t("reference_paths"));
            for path in &self.reference_paths {
                ui.label(format!("• {}", path));
            }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.current_ref_path);
                if ui.button(self.i18n.t("add_ref_path")).clicked() && !self.current_ref_path.is_empty() {
                    self.reference_paths.push(self.current_ref_path.clone());
                    self.current_ref_path.clear();
                }
            });

            if ui.button(self.i18n.t("scan")).clicked() {
                self.error_message.clear();
                if !self.scan_paths.is_empty() {
                    let paths: Vec<PathBuf> = self.scan_paths.iter().map(PathBuf::from).collect();

                    // Safety check
                    if let Err(e) = safety::validate_scan_paths(&paths) {
                        self.error_message = e;
                        log::warn!(target: "scan", "Scan blocked: {}", self.error_message);
                    } else {
                        log::info!(target: "scan", "Starting {} scan of {} paths",
                            if self.scan_mode == ScanMode::SimilarImages { "similar images" } else { "exact duplicates" },
                            paths.len());

                        let groups = match self.scan_mode {
                            ScanMode::SimilarImages => scanner::scan_similar_images(paths, self.hash_size, self.max_distance).groups,
                            ScanMode::ExactDuplicates => duplicate::scan_duplicates(paths).groups,
                        };

                        self.results.clear();
                        for group in groups {
                            for file in group {
                                let is_protected = self.protected.is_protected(&file.path);
                                self.results.push(FileEntry {
                                    path: file.path,
                                    size: file.size,
                                    is_protected,
                                    is_selected: false,
                                });
                            }
                        }
                        log::info!(target: "scan", "Scan complete: {} files found", self.results.len());
                    }
                }
            }

            if !self.error_message.is_empty() {
                ui.colored_label(Color32::RED, &self.error_message);
            }
            
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(self.i18n.t("file_list"));
                let selected_count = self.results.iter().filter(|e| e.is_selected).count();
                ui.label(format!("{} {} | {} {}",
                    self.i18n.t("total_files"), self.results.len(),
                    self.i18n.t("selected_files"), selected_count));
            });
            ui.horizontal(|ui| {
                if ui.button(self.i18n.t("select_all")).clicked() {
                    for entry in &mut self.results {
                        entry.is_selected = true;
                    }
                }
                if ui.button(self.i18n.t("deselect_all")).clicked() {
                    for entry in &mut self.results {
                        entry.is_selected = false;
                    }
                }
            });
            let mut load_preview_path = None;
            ScrollArea::vertical().show(ui, |ui| {
                for (i, entry) in self.results.iter_mut().enumerate() {
                    let color = if entry.is_protected {
                        Color32::from_rgb(100, 200, 100)
                    } else {
                        Color32::WHITE
                    };

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut entry.is_selected, "");
                        if ui.selectable_label(
                            self.selected == Some(i),
                            RichText::new(format!("{} ({} bytes)", entry.path.display(), entry.size)).color(color)
                        ).clicked() {
                            self.selected = Some(i);
                            load_preview_path = Some(entry.path.clone());
                        }
                    });
                }
            });

            if let Some(path) = load_preview_path {
                self.load_preview(ctx, &path);
            }
            
            ui.separator();
            ui.label(self.i18n.t("move_to_path"));
            ui.text_edit_singleline(&mut self.move_to_path);

            if ui.button(self.i18n.t("protect_file")).clicked() {
                let mut count = 0;
                for entry in &mut self.results {
                    if entry.is_selected {
                        self.protected.protect(entry.path.clone());
                        entry.is_protected = true;
                        count += 1;
                    }
                }
                if count > 0 {
                    log::info!(target: "protect", "Protected {} file(s)", count);
                }
            }
            if ui.button(self.i18n.t("unprotect_file")).clicked() {
                let mut count = 0;
                for entry in &mut self.results {
                    if entry.is_selected {
                        self.protected.unprotect(&entry.path);
                        entry.is_protected = false;
                        count += 1;
                    }
                }
                if count > 0 {
                    log::info!(target: "protect", "Unprotected {} file(s)", count);
                }
            }
            if ui.button(self.i18n.t("delete_file")).clicked() {
                let mut count = 0;
                self.results.retain(|entry| {
                    if entry.is_selected && !entry.is_protected {
                        if let Err(e) = trash::delete(&entry.path) {
                            log::error!("Failed to delete {}: {}", entry.path.display(), e);
                            true
                        } else {
                            count += 1;
                            false
                        }
                    } else {
                        true
                    }
                });
                if count > 0 {
                    log::info!(target: "delete", "Deleted {} file(s)", count);
                }
                self.selected = None;
                self.preview_texture = None;
            }
            if ui.button(self.i18n.t("move_file")).clicked() {
                if !self.move_to_path.is_empty() {
                    let dest = PathBuf::from(&self.move_to_path);
                    if !dest.is_dir() {
                        log::warn!("Move destination is not a directory: {}", dest.display());
                    } else if let Err(e) = safety::validate_scan_paths(&[dest.clone()]) {
                        log::warn!("Unsafe move destination: {}", e);
                    } else {
                        let mut count = 0;
                        self.results.retain(|entry| {
                            if entry.is_selected && !entry.is_protected {
                                if let Some(filename) = entry.path.file_name() {
                                    let dest_file = dest.join(filename);
                                    if let Err(e) = std::fs::rename(&entry.path, &dest_file) {
                                        log::error!("Failed to move {}: {}", entry.path.display(), e);
                                        return true;
                                    }
                                    count += 1;
                                    return false;
                                }
                            }
                            true
                        });
                        if count > 0 {
                            log::info!(target: "move", "Moved {} file(s) to {}", count, dest.display());
                        }
                        self.selected = None;
                        self.preview_texture = None;
                    }
                }
            }
        });
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(self.i18n.t("preview"));
            if let Some(i) = self.selected {
                ui.label(format!("{} {}", self.i18n.t("file"), self.results[i].path.display()));
                if let Some(texture) = &self.preview_texture {
                    ui.image(texture);
                } else {
                    ui.label(self.i18n.t("no_preview"));
                }
            }
        });
    }
}

impl MediaDedupApp {
    fn load_preview(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        if let Ok(img) = image::open(path) {
            let size = [img.width() as usize, img.height() as usize];
            let img_buf = img.to_rgba8();
            let pixels = img_buf.as_flat_samples();
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, pixels.as_slice());
            self.preview_texture = Some(ctx.load_texture("preview", color_image, Default::default()));
        } else {
            self.preview_texture = None;
        }
    }
}

impl Default for MediaDedupApp {
    fn default() -> Self {
        Self {
            scan_mode: ScanMode::SimilarImages,
            hash_type: 0,
            hash_size: 8,
            max_distance: 5,
            size_ratio: 0.9,
            scan_paths: Vec::new(),
            reference_paths: Vec::new(),
            current_scan_path: String::new(),
            current_ref_path: String::new(),
            move_to_path: String::new(),
            ignore_same_size: false,
            results: Vec::new(),
            selected: None,
            protected: ProtectedFiles::load(),
            current_lang: Lang::En,
            i18n: I18n::new(Lang::En),
            preview_texture: None,
            error_message: String::new(),
            settings: Settings::load(),
            show_settings: false,
        }
    }
}
