use log::{Level, LevelFilter, Metadata, Record};
use std::io::Write;

pub struct EmojiLogger;

static LOGGER: EmojiLogger = EmojiLogger;

impl log::Log for EmojiLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            let emoji = match record.level() {
                Level::Error => "❌",
                Level::Warn => "⚠️",
                Level::Info => match record.target() {
                    "scan" => "🔍",
                    "protect" => "🔒",
                    "delete" => "🗑️",
                    "move" => "📁",
                    "startup" => "🚀",
                    _ => "ℹ️",
                },
                Level::Debug => "🐛",
                Level::Trace => "📝",
            };

            let _ = writeln!(
                std::io::stderr(),
                "{} [{}] {}",
                emoji,
                record.level(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

pub fn init() {
    log::set_logger(&LOGGER)
        .map(|()| log::set_max_level(LevelFilter::Info))
        .expect("Failed to initialize logger");
    log::info!(target: "startup", "Media Dedup started");
}
