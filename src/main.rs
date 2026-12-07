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

    torrent_plus::updater::cleanup_old_binary();

    // Tras actualizar, el proceso viejo tarda unos ms en soltar el lock de
    // instancia única; el nuevo reintenta hasta que pueda.
    let after_update = std::env::args().any(|arg| arg == "--after-update");
    let attempts = if after_update { 100 } else { 1 };
    let mut instance = None;
    for attempt in 0..attempts {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let Ok(candidate) = single_instance::SingleInstance::new("TorrentPlus-7A4D-2C91") else {
            break;
        };
        let single = candidate.is_single();
        instance = Some(candidate);
        if single {
            break;
        }
    }
    if instance.as_ref().is_some_and(|value| !value.is_single()) {
        if !after_update && torrent_plus::ui::tray::signal_existing_instance(&paths::app_data_dir())
        {
            return Ok(());
        }
        // No se pudo despertar a la otra instancia (o venía de una actualización):
        // si el lock quedó libre es que la otra murió, así que reintentar.
        drop(instance);
        if let Ok(retry) = single_instance::SingleInstance::new("TorrentPlus-7A4D-2C91") {
            if retry.is_single() {
                return torrent_plus::ui::run();
            }
        }
        // Nunca salir en silencio: el usuario pensaría que la app no abre.
        rfd::MessageDialog::new()
            .set_title("Torrent+")
            .set_level(rfd::MessageLevel::Info)
            .set_description(
                "Torrent+ ya está abierto. Si no ves la ventana, buscalo en el icono de la \
                 bandeja del sistema (junto al reloj) o cerralo desde el Administrador de tareas.",
            )
            .show();
        return Ok(());
    }
    torrent_plus::ui::run()
}
