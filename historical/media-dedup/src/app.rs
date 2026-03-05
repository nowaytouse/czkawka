use egui::{Color32, RichText, ScrollArea, TextureHandle};
use std::path::PathBuf;
use crate::i18n::{I18n, Lang};
use crate::scanner;
use crate::protection::ProtectedFiles;

pub struct MediaDedupApp {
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
}

struct FileEntry {
    path: PathBuf,
    size: u64,
    is_protected: bool,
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
            });
        });

        egui::SidePanel::left("controls").min_width(300.0).show(ctx, |ui| {
            ui.heading(self.i18n.t("similar_images"));
            ui.separator();
            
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
                if !self.scan_paths.is_empty() {
                    let paths: Vec<PathBuf> = self.scan_paths.iter().map(PathBuf::from).collect();
                    let result = scanner::scan_similar_images(paths, self.hash_size, self.max_distance);
                    self.results.clear();
                    for group in result.groups {
                        for file in group {
                            let is_protected = self.protected.is_protected(&file.path);
                            self.results.push(FileEntry {
                                path: file.path,
                                size: file.size,
                                is_protected,
                            });
                        }
                    }
                }
            }
            
            ui.separator();
            ui.label(self.i18n.t("file_list"));
            let mut load_preview_path = None;
            ScrollArea::vertical().show(ui, |ui| {
                for (i, entry) in self.results.iter().enumerate() {
                    let color = if entry.is_protected {
                        Color32::from_rgb(100, 200, 100)
                    } else {
                        Color32::WHITE
                    };

                    if ui.selectable_label(
                        self.selected == Some(i),
                        RichText::new(entry.path.display().to_string()).color(color)
                    ).clicked() {
                        self.selected = Some(i);
                        load_preview_path = Some(entry.path.clone());
                    }
                }
            });

            if let Some(path) = load_preview_path {
                self.load_preview(ctx, &path);
            }
            
            ui.separator();
            ui.label(self.i18n.t("move_to_path"));
            ui.text_edit_singleline(&mut self.move_to_path);

            if ui.button(self.i18n.t("protect_file")).clicked() {
                if let Some(i) = self.selected {
                    self.protected.protect(self.results[i].path.clone());
                    self.results[i].is_protected = true;
                }
            }
            if ui.button(self.i18n.t("unprotect_file")).clicked() {
                if let Some(i) = self.selected {
                    self.protected.unprotect(&self.results[i].path);
                    self.results[i].is_protected = false;
                }
            }
            if ui.button(self.i18n.t("delete_file")).clicked() {
                if let Some(i) = self.selected {
                    if !self.results[i].is_protected {
                        if trash::delete(&self.results[i].path).is_ok() {
                            self.results.remove(i);
                            self.selected = None;
                            self.preview_texture = None;
                        }
                    }
                }
            }
            if ui.button(self.i18n.t("move_file")).clicked() {
                if let Some(i) = self.selected {
                    if !self.results[i].is_protected && !self.move_to_path.is_empty() {
                        let dest = PathBuf::from(&self.move_to_path);
                        if dest.is_dir() {
                            if let Some(filename) = self.results[i].path.file_name() {
                                let dest_file = dest.join(filename);
                                if std::fs::rename(&self.results[i].path, &dest_file).is_ok() {
                                    self.results.remove(i);
                                    self.selected = None;
                                    self.preview_texture = None;
                                }
                            }
                        }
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
        }
    }
}
