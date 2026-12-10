mod app;
mod i18n;
mod types;
mod scanner;
mod duplicate;
mod protection;
mod safety;
mod logger;
mod settings;

fn main() -> eframe::Result<()> {
    logger::init();

    let settings = settings::Settings::load();
    rayon::ThreadPoolBuilder::new()
        .num_threads(settings.get_thread_count())
        .build_global()
        .ok();

    log::info!(target: "startup", "Thread pool: {} threads", settings.get_thread_count());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native("Media Dedup", options, Box::new(|_| Ok(Box::new(app::MediaDedupApp::default()))))
}
