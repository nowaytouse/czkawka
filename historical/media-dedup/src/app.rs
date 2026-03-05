use egui::{Color32, RichText, ScrollArea};
use std::path::PathBuf;

pub struct MediaDedupApp {
    hash_type: usize,
    hash_size: u32,
    max_distance: u32,
    size_ratio: f32,
    scan_path: String,
    results: Vec<FileEntry>,
    selected: Option<usize>,
    protected: std::collections::HashSet<PathBuf>,
}

struct FileEntry {
    path: PathBuf,
    size: u64,
    is_protected: bool,
}

impl eframe::App for MediaDedupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("controls").min_width(300.0).show(ctx, |ui| {
            ui.heading("相似图片扫描");
            ui.separator();
            
            ui.label("哈希算法:");
            egui::ComboBox::from_id_salt("hash_type")
                .selected_text(["Mean", "Gradient", "Blockhash", "VertGradient", "DoubleGradient"][self.hash_type])
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.hash_type, 0, "Mean");
                    ui.selectable_value(&mut self.hash_type, 1, "Gradient");
                    ui.selectable_value(&mut self.hash_type, 2, "Blockhash");
                    ui.selectable_value(&mut self.hash_type, 3, "VertGradient");
                    ui.selectable_value(&mut self.hash_type, 4, "DoubleGradient");
                });
            
            ui.add(egui::Slider::new(&mut self.hash_size, 8..=8062).text("哈希大小"));
            ui.add(egui::Slider::new(&mut self.max_distance, 0..=64).text("汉明距离"));
            ui.add(egui::Slider::new(&mut self.size_ratio, 0.0..=1.0).text("文件比率"));
            
            ui.separator();
            ui.text_edit_singleline(&mut self.scan_path);
            if ui.button("扫描").clicked() {
                // TODO: 调用czkawka_core扫描
            }
            
            ui.separator();
            ui.label("文件列表:");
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
                    }
                }
            });
            
            ui.separator();
            if ui.button("保护选中文件").clicked() {
                if let Some(i) = self.selected {
                    self.protected.insert(self.results[i].path.clone());
                    self.results[i].is_protected = true;
                }
            }
        });
        
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("预览");
            if let Some(i) = self.selected {
                ui.label(format!("文件: {}", self.results[i].path.display()));
                // TODO: 显示图片预览
            }
        });
    }
}

impl Default for MediaDedupApp {
    fn default() -> Self {
        Self {
            hash_type: 0,
            hash_size: 8,
            max_distance: 5,
            size_ratio: 0.9,
            scan_path: String::new(),
            results: Vec::new(),
            selected: None,
            protected: std::collections::HashSet::new(),
        }
    }
}
