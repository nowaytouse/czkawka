use std::path::{Path, PathBuf};

static SYSTEM_PATHS: &[&str] = &[
    "/System",
    "/Library",
    "/bin",
    "/sbin",
    "/usr",
    "/var",
    "/private",
    "/etc",
    "/dev",
    "/Applications",
    "C:\\Windows",
    "C:\\Program Files",
    "C:\\Program Files (x86)",
];

pub fn is_safe_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy();
    
    for sys_path in SYSTEM_PATHS {
        if path_str.starts_with(sys_path) {
            return false;
        }
    }
    
    if path_str.contains("..") {
        return false;
    }
    
    if !path.is_absolute() {
        return false;
    }
    
    true
}

pub fn validate_scan_paths(paths: &[PathBuf]) -> Result<(), String> {
    for path in paths {
        if !is_safe_path(path) {
            return Err(format!("Unsafe path: {}", path.display()));
        }
        if !path.exists() {
            return Err(format!("Path does not exist: {}", path.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_paths_blocked() {
        assert!(!is_safe_path(Path::new("/System/test")));
        assert!(!is_safe_path(Path::new("/usr/bin")));
        assert!(!is_safe_path(Path::new("C:\\Windows\\System32")));
    }

    #[test]
    fn test_path_traversal_blocked() {
        assert!(!is_safe_path(Path::new("/home/../etc")));
        assert!(!is_safe_path(Path::new("/tmp/../../../etc")));
    }

    #[test]
    fn test_relative_paths_blocked() {
        assert!(!is_safe_path(Path::new("relative/path")));
        assert!(!is_safe_path(Path::new("./test")));
    }

    #[test]
    fn test_safe_paths_allowed() {
        assert!(is_safe_path(Path::new("/home/user/documents")));
        assert!(is_safe_path(Path::new("/Users/test/Pictures")));
    }
}
