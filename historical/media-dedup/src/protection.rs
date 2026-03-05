use std::collections::HashSet;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
pub struct ProtectedFiles {
    files: HashSet<PathBuf>,
}

impl ProtectedFiles {
    pub fn load() -> Self {
        let path = Self::get_path();
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    
    pub fn save(&self) {
        let path = Self::get_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(&path, json);
        }
    }
    
    pub fn protect(&mut self, path: PathBuf) {
        self.files.insert(path);
        self.save();
    }
    
    pub fn unprotect(&mut self, path: &Path) {
        self.files.remove(path);
        self.save();
    }
    
    pub fn is_protected(&self, path: &Path) -> bool {
        self.files.contains(path)
    }
    
    pub fn get_all(&self) -> &HashSet<PathBuf> {
        &self.files
    }
    
    fn get_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("media_dedup")
            .join("protected.json")
    }
}
