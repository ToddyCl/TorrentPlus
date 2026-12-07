use std::path::{Path, PathBuf};

pub fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TorrentPlus")
}

pub fn legacy_app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Torrent+PLUS")
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn license_dir() -> PathBuf {
    std::env::var("TORRENTPLUS_LICENSE_DIR")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(exe_dir)
}

pub fn portable_download_dir(root: &Path) -> PathBuf {
    root.join("Torrent+PLUS-Descargas")
}

pub fn default_download_dir(portable_root: Option<&Path>) -> PathBuf {
    if let Some(root) = portable_root {
        return portable_download_dir(root);
    }

    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads")
        .join("TorrenPlus+")
        .join("Torrent+PLUS-Descargas")
}

pub fn detect_portable_root_from(exe_dir: &Path) -> Option<PathBuf> {
    if portable_download_dir(exe_dir).exists() {
        return Some(exe_dir.to_path_buf());
    }
    if let Some(two_up) = exe_dir.parent().and_then(Path::parent) {
        if portable_download_dir(two_up).exists() {
            return Some(two_up.to_path_buf());
        }
    }
    None
}

pub fn detect_portable_root() -> Option<PathBuf> {
    if let Ok(root) = std::env::var("TORRENPLUS_ROOT") {
        if !root.trim().is_empty() {
            return Some(PathBuf::from(root));
        }
    }

    let exe_dir = exe_dir();
    detect_portable_root_from(&exe_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn portable_download_keeps_legacy_folder_name() {
        let path = portable_download_dir(Path::new("C:\\TorrentPlus"));
        assert!(path.ends_with("Torrent+PLUS-Descargas"));
    }

    #[test]
    fn app_data_folder_is_torrent_plus() {
        assert!(app_data_dir().ends_with("TorrentPlus"));
        assert!(legacy_app_data_dir().ends_with("Torrent+PLUS"));
    }

    #[test]
    fn detects_portable_root_inside_self_contained_folder() {
        let root = TempDir::new().expect("temp");
        let app_dir = root.path().join("Torrent+");
        let dl_dir = portable_download_dir(&app_dir);
        std::fs::create_dir_all(&dl_dir).expect("create portable download dir");
        assert_eq!(detect_portable_root_from(&app_dir), Some(app_dir));
    }

    #[test]
    fn detects_portable_root_for_shallow_drive_path() {
        // Simulates a single-level folder like D:\Torrent+\ without panicking on missing grandparent.
        assert_eq!(detect_portable_root_from(Path::new("Z:\\Torrent+")), None);
    }
}
