mod app;
mod i18n;
mod scanner;
mod protection;

fn main() -> eframe::Result<()> {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("Media Dedup", options, Box::new(|_| Ok(Box::new(app::MediaDedupApp::default()))))
}
