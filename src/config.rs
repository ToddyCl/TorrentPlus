use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::paths;

/// Piso de descargas simultáneas; hacia arriba el único tope es la PC.
pub const MIN_CONCURRENT_DOWNLOADS: i32 = 30;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrackerSetting {
    pub url: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub max_conns: i32,
    pub max_concurrent_downloads: i32,
    pub listen_port: u16,
    pub download_limit_bps: i64,
    pub upload_limit_bps: i64,
    pub auto_boost_trackers: bool,
    pub sequential_mode: bool,
    pub last_tracker_refresh_at: i64,
    pub perf_profile_version: u32,
    pub theme: String,
    pub custom_trackers: Vec<TrackerSetting>,
    pub disabled_default_trackers: Vec<String>,
    pub ui_mode: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self::default_for(None, None)
    }
}

impl AppSettings {
    pub fn default_for(portable_root: Option<&Path>, initial_theme: Option<&str>) -> Self {
        Self {
            download_dir: paths::default_download_dir(portable_root)
                .to_string_lossy()
                .into_owned(),
            max_conns: 400,
            max_concurrent_downloads: MIN_CONCURRENT_DOWNLOADS,
            listen_port: 0,
            download_limit_bps: -1,
            upload_limit_bps: -1,
            auto_boost_trackers: true,
            sequential_mode: false,
            last_tracker_refresh_at: 0,
            perf_profile_version: 10,
            theme: if initial_theme == Some("light") {
                "light".to_string()
            } else {
                "dark".to_string()
            },
            custom_trackers: Vec::new(),
            disabled_default_trackers: Vec::new(),
            ui_mode: "auto".to_string(),
        }
    }

    pub fn load(path: &Path, portable_root: Option<&Path>, initial_theme: Option<&str>) -> Self {
        let defaults = Self::default_for(portable_root, initial_theme);
        let Ok(text) = fs::read_to_string(path) else {
            return defaults;
        };
        // Notepad y PowerShell guardan UTF-8 con BOM: sin esto el JSON "válido"
        // se descarta y el usuario pierde todos sus ajustes.
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text) else {
            // Guardar el original roto: el próximo save lo reemplazaría por defaults.
            let _ = fs::rename(path, path.with_extension("json.bad"));
            return defaults;
        };
        if value.get("downloadDir").is_none() && value.get("download_dir").is_none() {
            value["downloadDir"] = json!(defaults.download_dir);
        }
        let mut settings: Self = match serde_json::from_value(value) {
            Ok(settings) => settings,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("json.bad"));
                defaults
            }
        };
        settings.normalize(portable_root, initial_theme);
        settings
    }

    pub fn normalize(&mut self, portable_root: Option<&Path>, initial_theme: Option<&str>) {
        let defaults = Self::default_for(portable_root, initial_theme);

        // Respetar la carpeta elegida. No sondear el disco acá: un `exists()`
        // sobre una unidad de red/USB desconectada congela el arranque.
        // Si la ruta no sirve, el motor lo reporta al crear la carpeta.
        if self.download_dir.trim().is_empty() {
            self.download_dir = defaults.download_dir;
        }

        self.max_conns = if self.max_conns == 0 {
            0
        } else {
            self.max_conns.clamp(50, 400)
        };
        self.max_concurrent_downloads = self
            .max_concurrent_downloads
            .max(MIN_CONCURRENT_DOWNLOADS);
        if !(1024..=65535).contains(&self.listen_port) || (6881..=6999).contains(&self.listen_port)
        {
            self.listen_port = 0;
        }
        if self.download_limit_bps < -1 {
            self.download_limit_bps = -1;
        }
        if self.upload_limit_bps < -1 {
            self.upload_limit_bps = -1;
        }
        self.perf_profile_version = 10;
        self.theme = match initial_theme {
            Some("light") => "light".to_string(),
            Some("dark") => "dark".to_string(),
            _ => match self.theme.as_str() {
                "light" => "light".to_string(),
                _ => "dark".to_string(),
            },
        };
        if !matches!(self.ui_mode.as_str(), "auto" | "beta" | "classic") {
            self.ui_mode = "auto".to_string();
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Escritura atómica: un corte a mitad no deja el JSON truncado.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }
}

pub fn migrate_legacy_data(new_dir: &Path, legacy_dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut copied = Vec::new();
    if !legacy_dir.exists() {
        return Ok(copied);
    }
    fs::create_dir_all(new_dir)?;

    let files = [
        "settings.json",
        "aria2.session",
        "aria2-meta.json",
        "aria2-completed.json",
        "dht.dat",
        "torrents-session.json",
    ];
    for file in files {
        let src = legacy_dir.join(file);
        let dst = new_dir.join(file);
        if src.is_file() && !dst.exists() {
            fs::copy(&src, &dst)?;
            copied.push(dst);
        }
    }

    let src_cache = legacy_dir.join("torrents-cache");
    let dst_cache = new_dir.join("torrents-cache");
    if src_cache.is_dir() && !dst_cache.exists() {
        copy_dir_all(&src_cache, &dst_cache)?;
        copied.push(dst_cache);
    }

    Ok(copied)
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_all(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn tolerates_utf8_bom_in_settings() {
        let root = TempDir::new().expect("temp");
        let path = root.path().join("settings.json");
        let chosen = root.path().join("Descargas");
        fs::create_dir_all(&chosen).expect("dir");
        let body = serde_json::json!({
            "downloadDir": chosen.to_string_lossy(),
            "maxConcurrentDownloads": 7
        })
        .to_string();
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(body.as_bytes());
        fs::write(&path, bytes).expect("write bom settings");

        let loaded = AppSettings::load(&path, None, None);
        assert_eq!(loaded.download_dir, chosen.to_string_lossy());
        assert_eq!(loaded.max_concurrent_downloads, MIN_CONCURRENT_DOWNLOADS);
    }

    #[test]
    fn defaults_are_dark_and_classic() {
        let settings = AppSettings::default();
        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.ui_mode, "auto");
        assert_eq!(settings.perf_profile_version, 10);
    }

    #[test]
    fn roundtrip_save_and_load() {
        let dir = TempDir::new().expect("temp");
        let path = dir.path().join("settings.json");
        let mut settings = AppSettings::default_for(Some(dir.path()), None);
        settings.max_conns = 100;
        settings.sequential_mode = true;
        settings.save(&path).expect("save");

        let loaded = AppSettings::load(&path, Some(dir.path()), None);
        assert_eq!(loaded.max_conns, 100);
        assert!(loaded.sequential_mode);
    }

    #[test]
    fn invalid_values_are_normalized() {
        let dir = TempDir::new().expect("temp");
        let path = dir.path().join("settings.json");
        let mut settings = AppSettings::default_for(Some(dir.path()), None);
        settings.max_conns = 9999;
        settings.max_concurrent_downloads = 0;
        settings.listen_port = 6900;
        settings.theme = "neon".to_string();
        settings.save(&path).expect("save");

        let loaded = AppSettings::load(&path, Some(dir.path()), None);
        assert_eq!(loaded.max_conns, 400);
        assert_eq!(loaded.max_concurrent_downloads, MIN_CONCURRENT_DOWNLOADS);
        assert_eq!(loaded.listen_port, 0);
        assert_eq!(loaded.theme, "dark");
        settings.max_concurrent_downloads = 29;
        settings.normalize(None, None);
        assert_eq!(settings.max_concurrent_downloads, MIN_CONCURRENT_DOWNLOADS);
        settings.max_concurrent_downloads = 500;
        settings.normalize(None, None);
        assert_eq!(settings.max_concurrent_downloads, 500);
    }

    #[test]
    fn migration_copies_session_files() {
        let legacy = TempDir::new().expect("legacy");
        let new = TempDir::new().expect("new");
        fs::write(legacy.path().join("settings.json"), "{}").expect("write");
        fs::write(legacy.path().join("aria2.session"), "session").expect("write");
        fs::create_dir(legacy.path().join("torrents-cache")).expect("cache");
        fs::write(
            legacy.path().join("torrents-cache").join("x.torrent"),
            "torrent",
        )
        .expect("write");

        let copied = migrate_legacy_data(new.path(), legacy.path()).expect("migrate");
        assert!(new.path().join("settings.json").exists());
        assert!(new.path().join("aria2.session").exists());
        assert!(new.path().join("torrents-cache").join("x.torrent").exists());
        assert_eq!(copied.len(), 3);
    }

    #[test]
    fn keeps_saved_download_dir_without_touching_the_disk() {
        let root = TempDir::new().expect("temp");
        let app_dir = root.path().join("Torrent+");
        let chosen = root.path().join("OldElectronDownloads");
        fs::create_dir_all(&app_dir).expect("app");

        let settings_path = root.path().join("settings.json");
        fs::write(
            &settings_path,
            serde_json::json!({
                "downloadDir": chosen.to_string_lossy(),
                "theme": "dark"
            })
            .to_string(),
        )
        .expect("write settings");

        // La carpeta que eligió el usuario manda sobre el default portable,
        // aunque la app todavía no haya comprobado si existe.
        let loaded = AppSettings::load(&settings_path, Some(&app_dir), None);
        assert_eq!(loaded.download_dir, chosen.to_string_lossy());
    }
}
