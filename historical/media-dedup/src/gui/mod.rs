use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box, Button, Label, Orientation, Scale, ComboBoxText, ScrolledWindow, ListBox, Picture};
use std::path::PathBuf;
use crate::scanner::image_hash::HashType;
use crate::scanner::similar_images::ScanConfig;

pub fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Media Dedup - Advanced")
        .default_width(1000)
        .default_height(600)
        .build();

    let main_box = Box::new(Orientation::Horizontal, 10);
    main_box.set_margin_top(10);
    main_box.set_margin_bottom(10);
    main_box.set_margin_start(10);
    main_box.set_margin_end(10);

    // Left panel - controls
    let left_panel = Box::new(Orientation::Vertical, 10);
    left_panel.set_width_request(300);

    let title = Label::new(Some("Similar Images Scanner"));
    left_panel.append(&title);

    // Hash type selector
    let hash_label = Label::new(Some("Hash Algorithm:"));
    let hash_combo = ComboBoxText::new();
    hash_combo.append_text("Mean Hash");
    hash_combo.append_text("Gradient Hash");
    hash_combo.append_text("Blockhash");
    hash_combo.append_text("Vertical Gradient");
    hash_combo.append_text("Double Gradient");
    hash_combo.set_active(Some(0));
    left_panel.append(&hash_label);
    left_panel.append(&hash_combo);

    // Hash size slider
    let size_label = Label::new(Some("Hash Size: 8"));
    let size_scale = Scale::with_range(Orientation::Horizontal, 8.0, 64.0, 8.0);
    size_scale.set_value(8.0);
    let size_label_clone = size_label.clone();
    size_scale.connect_value_changed(move |scale| {
        size_label_clone.set_text(&format!("Hash Size: {}", scale.value() as u32));
    });
    left_panel.append(&size_label);
    left_panel.append(&size_scale);

    // Hamming distance slider
    let dist_label = Label::new(Some("Max Distance: 5"));
    let dist_scale = Scale::with_range(Orientation::Horizontal, 0.0, 20.0, 1.0);
    dist_scale.set_value(5.0);
    let dist_label_clone = dist_label.clone();
    dist_scale.connect_value_changed(move |scale| {
        dist_label_clone.set_text(&format!("Max Distance: {}", scale.value() as u32));
    });
    left_panel.append(&dist_label);
    left_panel.append(&dist_scale);

    // Scan button
    let btn_scan = Button::with_label("Scan for Similar Images");
    left_panel.append(&btn_scan);

    // Results list
    let results_scroll = ScrolledWindow::new();
    results_scroll.set_vexpand(true);
    let results_list = ListBox::new();
    results_scroll.set_child(Some(&results_list));
    left_panel.append(&results_scroll);

    // Right panel - preview
    let right_panel = Box::new(Orientation::Vertical, 10);
    right_panel.set_hexpand(true);
    
    let preview_label = Label::new(Some("Preview"));
    let preview_image = Picture::new();

    right_panel.append(&preview_label);
    right_panel.append(&preview_image);

    main_box.append(&left_panel);
    main_box.append(&right_panel);

    // Connect scan button
    let hash_combo_clone = hash_combo.clone();
    let size_scale_clone = size_scale.clone();
    let dist_scale_clone = dist_scale.clone();
    
    btn_scan.connect_clicked(move |_| {
        let hash_type = match hash_combo_clone.active() {
            Some(0) => HashType::Mean,
            Some(1) => HashType::Gradient,
            Some(2) => HashType::Blockhash,
            Some(3) => HashType::VertGradient,
            Some(4) => HashType::DoubleGradient,
            _ => HashType::Mean,
        };
        
        let config = ScanConfig {
            hash_type,
            hash_size: size_scale_clone.value() as u32,
            max_distance: dist_scale_clone.value() as u32,
        };
        
        println!("Scanning with config: {:?}", config);
        let dirs = vec![PathBuf::from(".")];
        let results = crate::scanner::similar_images::find_similar_images(&dirs, &config);
        println!("Found {} similar image groups", results.len());
    });

    window.set_child(Some(&main_box));
    window.present();
}
