use std::collections::HashSet;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProtectedFiles {
    pub files: HashSet<PathBuf>,
}

impl ProtectedFiles {
    pub fn new() -> Self {
        Self::default()
    }
    
    pub fn protect(&mut self, path: PathBuf) {
        self.files.insert(path);
    }
    
    pub fn unprotect(&mut self, path: &Path) {
        self.files.remove(path);
    }
    
    pub fn is_protected(&self, path: &Path) -> bool {
        self.files.contains(path)
    }
    
    pub fn save(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }
    
    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let json = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&json)?)
    }
}
