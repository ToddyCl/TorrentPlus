#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use torrent_plus::license::detect_license;
use torrent_plus::paths;

fn main() -> eframe::Result {
    if std::env::args().any(|arg| arg == "--license-check") {
        let detection = detect_license(&paths::license_dir());
        println!("license_dir={}", paths::license_dir().display());
        println!("tier={:?}", detection.tier);
        if let Some(license) = &detection.license {
            println!("id={} name={}", license.id, license.name);
        }
        for warning in &detection.warnings {
            eprintln!("warning={warning}");
        }
        return Ok(());
    }

    let instance = single_instance::SingleInstance::new("TorrentPlus-7A4D-2C91").ok();
    if instance.as_ref().is_some_and(|value| !value.is_single()) {
        torrent_plus::ui::tray::signal_existing_instance(&paths::app_data_dir());
        return Ok(());
    }
    torrent_plus::ui::run()
}
