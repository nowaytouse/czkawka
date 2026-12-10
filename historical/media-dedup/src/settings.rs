use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub thread_count: ThreadCount,
    pub memory_limit_mb: Option<usize>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub enum ThreadCount {
    Auto,
    Manual(usize),
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            thread_count: ThreadCount::Auto,
            memory_limit_mb: None,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        if let Some(config_dir) = dirs::config_dir() {
            let path = config_dir.join("media_dedup").join("settings.json");
            if let Ok(data) = std::fs::read_to_string(&path) {
                if let Ok(settings) = serde_json::from_str(&data) {
                    return settings;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Some(config_dir) = dirs::config_dir() {
            let dir = config_dir.join("media_dedup");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("settings.json");
            if let Ok(data) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(path, data);
            }
        }
    }

    pub fn get_thread_count(&self) -> usize {
        match self.thread_count {
            ThreadCount::Auto => num_cpus::get(),
            ThreadCount::Manual(n) => n.max(1).min(num_cpus::get() * 2),
        }
    }

    pub fn max_threads() -> usize {
        num_cpus::get() * 2
    }
}
