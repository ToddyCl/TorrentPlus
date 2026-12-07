use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use eframe::egui;
use image::imageops::FilterType;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::engine::EngineCommand;

pub const WAKE_PORT_FILE: &str = "ui-wake.port";

/// Signal an already-running primary instance to unhide and focus its window.
pub fn signal_existing_instance(data_dir: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(data_dir.join(WAKE_PORT_FILE)) else {
        return false;
    };
    let Ok(port) = raw.trim().parse::<u16>() else {
        return false;
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Unhide, unminimize, and focus the Torrent+ window from any background thread.
pub fn restore_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    ctx.request_repaint();
}

/// Explicitly allow exiting (bypassing close-to-background) and close the viewport.
pub fn request_exit(ctx: &egui::Context, allow_exit: &AtomicBool) {
    allow_exit.store(true, Ordering::SeqCst);
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    ctx.request_repaint();
}

pub struct TrayController {
    _tray_icon: Option<TrayIcon>,
    wake_port_path: PathBuf,
}

impl TrayController {
    pub fn start(
        ctx: egui::Context,
        data_dir: PathBuf,
        icon_png: &[u8],
        engine_tx: Sender<EngineCommand>,
        allow_exit: Arc<AtomicBool>,
    ) -> Self {
        let wake_port_path = start_wake_listener(ctx.clone(), &data_dir);
        let tray_icon = create_tray_icon(ctx, icon_png, engine_tx, allow_exit);
        Self {
            _tray_icon: tray_icon,
            wake_port_path,
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.wake_port_path);
    }
}

fn start_wake_listener(ctx: egui::Context, data_dir: &Path) -> PathBuf {
    let wake_port_path = data_dir.join(WAKE_PORT_FILE);
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return wake_port_path;
    };
    let Ok(addr) = listener.local_addr() else {
        return wake_port_path;
    };
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(&wake_port_path, addr.port().to_string());

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            drop(stream);
            restore_window(&ctx);
        }
    });

    wake_port_path
}

fn create_tray_icon(
    ctx: egui::Context,
    icon_png: &[u8],
    engine_tx: Sender<EngineCommand>,
    allow_exit: Arc<AtomicBool>,
) -> Option<TrayIcon> {
    let img = image::load_from_memory(icon_png)
        .ok()?
        .resize_exact(32, 32, FilterType::Lanczos3)
        .to_rgba8();
    let icon = Icon::from_rgba(img.into_raw(), 32, 32).ok()?;

    let show_item = MenuItem::new("Abrir Torrent+", true, None);
    let pause_item = MenuItem::new("Pausar todo", true, None);
    let resume_item = MenuItem::new("Reanudar todo", true, None);
    let quit_item = MenuItem::new("Salir de Torrent+", true, None);

    let show_id = show_item.id().clone();
    let pause_id = pause_item.id().clone();
    let resume_id = resume_item.id().clone();
    let quit_id = quit_item.id().clone();

    let menu = Menu::new();
    let _ = menu.append(&show_item);
    let _ = menu.append(&pause_item);
    let _ = menu.append(&resume_item);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&quit_item);

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Torrent+ (en segundo plano)")
        .with_icon(icon)
        .build()
        .ok()?;

    let ctx_click = ctx.clone();
    thread::spawn(move || {
        let rx = TrayIconEvent::receiver();
        while let Ok(event) = rx.recv() {
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
                | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                } => restore_window(&ctx_click),
                _ => {}
            }
        }
    });

    thread::spawn(move || {
        let rx = MenuEvent::receiver();
        while let Ok(event) = rx.recv() {
            let id = event.id();
            if *id == show_id {
                restore_window(&ctx);
            } else if *id == pause_id {
                let _ = engine_tx.send(EngineCommand::PauseAll);
            } else if *id == resume_id {
                let _ = engine_tx.send(EngineCommand::ResumeAll);
            } else if *id == quit_id {
                request_exit(&ctx, &allow_exit);
            }
        }
    });

    Some(tray)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn wake_port_signal_connects_to_listener() {
        let dir = TempDir::new().expect("temp dir");
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind listener");
        let port = listener.local_addr().expect("local addr").port();
        std::fs::write(dir.path().join(WAKE_PORT_FILE), port.to_string()).expect("write port");

        let accept_handle = thread::spawn(move || listener.accept().is_ok());
        assert!(signal_existing_instance(dir.path()));
        assert!(accept_handle.join().expect("join listener"));
    }

    #[test]
    fn signal_existing_instance_returns_false_when_missing() {
        let dir = TempDir::new().expect("temp dir");
        assert!(!signal_existing_instance(dir.path()));
    }
}
