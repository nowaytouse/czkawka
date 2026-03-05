mod scanner;
mod gui;

use gtk4::prelude::*;
use gtk4::Application;

fn main() {
    env_logger::init();
    
    let app = Application::builder()
        .application_id("com.github.media_dedup")
        .build();

    app.connect_activate(gui::build_ui);
    app.run();
}
