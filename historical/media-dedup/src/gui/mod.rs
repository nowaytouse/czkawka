use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box, Button, Label, Orientation};
use std::path::PathBuf;

pub fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Media Dedup")
        .default_width(600)
        .default_height(400)
        .build();

    let vbox = Box::new(Orientation::Vertical, 10);
    vbox.set_margin_top(10);
    vbox.set_margin_bottom(10);
    vbox.set_margin_start(10);
    vbox.set_margin_end(10);

    let label = Label::new(Some("Media Deduplication Tool"));
    vbox.append(&label);

    let btn_duplicates = Button::with_label("Find Duplicate Files");
    let btn_images = Button::with_label("Find Similar Images");
    let btn_videos = Button::with_label("Find Similar Videos");

    btn_duplicates.connect_clicked(|_| {
        println!("Scanning for duplicates...");
        let dirs = vec![PathBuf::from(".")];
        let results = crate::scanner::duplicate::find_duplicates(&dirs);
        println!("Found {} duplicate groups", results.len());
    });

    btn_images.connect_clicked(|_| {
        println!("Scanning for similar images...");
        let dirs = vec![PathBuf::from(".")];
        let results = crate::scanner::similar_images::find_similar_images(&dirs);
        println!("Found {} similar image groups", results.len());
    });

    btn_videos.connect_clicked(|_| {
        println!("Scanning for similar videos...");
        let dirs = vec![PathBuf::from(".")];
        let results = crate::scanner::similar_videos::find_similar_videos(&dirs);
        println!("Found {} similar video groups", results.len());
    });

    vbox.append(&btn_duplicates);
    vbox.append(&btn_images);
    vbox.append(&btn_videos);

    window.set_child(Some(&vbox));
    window.present();
}
