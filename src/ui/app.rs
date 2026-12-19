use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, Margin, Rect, RichText, Stroke, Vec2,
};

use crate::config::{AppSettings, migrate_legacy_data};
use crate::engine::{EngineCommand, EngineConfig, EngineHandle, SpeedtestPhase};
use crate::paths;

use super::icons::{IconKind, draw_icon};
use super::inspector::render_inspector;
use super::modals::render_modals;
use super::sidebar::render_sidebar;
use super::state::{DetailTab, Filter, Section, SortKey, UiState};
use super::theme::{self, BackdropTextures, Theme};
use super::topbar::render_topbar;
use super::torrents_panel::render_torrents_panel;
use super::tray::{self, TrayController};
use super::views::render_tool_view;
use super::widgets::{glass_action_button, show_glass_pane};

const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../../resources/icon.png");

pub fn run() -> eframe::Result {
    let bin_path = crate::engine::prepare_binary(
        resolve_resource("aria2c.exe"),
        &paths::exe_dir(),
        &paths::app_data_dir(),
    );
    crate::engine::firewall::allow_inbound(&bin_path, &paths::app_data_dir());
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1240.0, 750.0])
        .with_min_inner_size([940.0, 580.0])
        .with_title("Torrent+");
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Torrent+",
        options,
        Box::new(|cc| Ok(Box::new(TorrentApp::new(cc, bin_path)))),
    )
}

pub struct TorrentApp {
    engine: EngineHandle,
    theme: Theme,
    textures: BackdropTextures,
    state: UiState,
    allow_exit: Arc<AtomicBool>,
    tray: Option<TrayController>,
    #[cfg(debug_assertions)]
    verify_dir: Option<PathBuf>,
    #[cfg(debug_assertions)]
    verify_step: u32,
}

impl TorrentApp {
    fn new(cc: &eframe::CreationContext<'_>, bin_path: PathBuf) -> Self {
        super::opener::remember_parent(cc);
        let portable_root = paths::detect_portable_root().or_else(|| Some(paths::exe_dir()));
        let data_dir = paths::app_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        if !data_dir.join("settings.json").exists() {
            let _ = migrate_legacy_data(&data_dir, &paths::legacy_app_data_dir());
        }

        let settings_path = data_dir.join("settings.json");
        let previous_raw = std::fs::read_to_string(&settings_path).ok();
        let settings = AppSettings::load(&settings_path, portable_root.as_deref(), None);
        // La carpeta la crea el hilo del motor: hacerlo acá bloquea el arranque
        // si la ruta está en una unidad de red desconectada.
        let needs_save = previous_raw
            .as_deref()
            .and_then(|raw| serde_json::from_str::<AppSettings>(raw).ok())
            .is_none_or(|prev| prev.download_dir != settings.download_dir);
        if needs_save {
            let _ = settings.save(&settings_path);
        }
        let theme = Theme::from_str(&settings.theme);
        theme::apply_theme(&cc.egui_ctx, theme);

        let engine = EngineHandle::start(EngineConfig {
            bin_path,
            user_data_dir: data_dir.clone(),
            settings: settings.clone(),
        });
        let textures = BackdropTextures::load(&cc.egui_ctx);
        let allow_exit = Arc::new(AtomicBool::new(false));
        let is_verify_mode =
            cfg!(debug_assertions) && std::env::var_os("TORRENT_VERIFY_UI_DIR").is_some();
        let tray = (!is_verify_mode).then(|| {
            TrayController::start(
                cc.egui_ctx.clone(),
                data_dir,
                EMBEDDED_ICON_PNG,
                engine.command_sender(),
                Arc::clone(&allow_exit),
            )
        });
        let auto_update_rx = if !is_verify_mode {
            let repo = crate::updater::configured_github_repo();
            if repo.is_empty() {
                None
            } else {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let result = crate::updater::check_github_release(
                        &repo,
                        crate::updater::current_app_version(),
                    )
                    .ok()
                    .flatten();
                    let _ = tx.send(result);
                });
                Some(rx)
            }
        } else {
            None
        };

        let state = UiState {
            section: Section::Torrents,
            filter: Filter::All,
            detail_tab: DetailTab::Files,
            inspector_collapsed: false,
            sort_key: SortKey::Queue,
            sort_asc: true,
            selected_id: None,
            last_sent_selected_id: None,
            queue_search: String::new(),
            sidebar_search: String::new(),
            show_add_modal: false,
            show_updater_modal: false,
            magnet_input: String::new(),
            remove_target: None,
            image_preview: None,
            image_preview_rx: None,
            copied_until: None,
            notice: None,
            create_sources: Vec::new(),
            create_name: String::new(),
            create_output: String::new(),
            create_piece_length: 4 * 1024 * 1024,
            create_trackers: String::new(),
            create_seed: false,
            create_private: false,
            settings_dirty: false,
            max_conns: settings.max_conns,
            max_concurrent: settings.max_concurrent_downloads,
            download_limit: settings.download_limit_bps.max(0),
            upload_limit: settings.upload_limit_bps.max(0),
            listen_port_input: settings.listen_port.to_string(),
            sequential: settings.sequential_mode,
            tracker_input: String::new(),
            update_url: String::new(),
            available_update: None,
            update_manifest: None,
            update_downloaded_path: None,
            update_status: String::new(),
            update_error: None,
            auto_update_rx,
            update_rx: None,
            download_rx: None,
        };

        Self {
            engine,
            theme,
            textures,
            state,
            allow_exit,
            tray,
            #[cfg(debug_assertions)]
            verify_dir: std::env::var_os("TORRENT_VERIFY_UI_DIR").map(PathBuf::from),
            #[cfg(debug_assertions)]
            verify_step: 0,
        }
    }

    fn render_frame(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        // Sin icono de bandeja no se puede recuperar la ventana: no interceptar el cierre.
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_exit.load(Ordering::SeqCst)
            && self.tray.is_some()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            // Con la ventana oculta no corre el bucle de eventos: sin este
            // repintado periódico, "Mostrar" y "Salir" de la bandeja no llegan.
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            return;
        }
        let viewport = root.max_rect();
        #[allow(unused_mut)]
        let mut snapshot = self.engine.shared_snapshot();

        #[cfg(debug_assertions)]
        if self.verify_dir.is_some() {
            self.prepare_verify_step(&ctx, Arc::make_mut(&mut snapshot));
        }

        self.process_notices();
        self.handle_shortcuts(&ctx);
        let dragging_files = self.handle_dropped_files(&ctx);

        // Keep selected torrent valid and synced with backend peer polling
        if let Some(sel) = &self.state.selected_id {
            if !snapshot.torrents.iter().any(|t| &t.id == sel) {
                self.state.selected_id = None;
            }
        }
        if self.state.selected_id.is_none() {
            self.state.selected_id = snapshot.torrents.first().map(|t| t.id.clone());
        }
        if self.state.selected_id != self.state.last_sent_selected_id {
            self.state.last_sent_selected_id = self.state.selected_id.clone();
            self.engine
                .send(EngineCommand::SetSelected(self.state.selected_id.clone()));
        }

        let selected = self
            .state
            .selected_id
            .as_deref()
            .and_then(|id| snapshot.torrents.iter().find(|t| t.id == id));

        // Full-window palms sunset background + subtle contrast veil
        theme::paint_root_background(root.painter(), viewport, &self.textures, self.theme);

        // Floating Top Header Glass Pane
        egui::Panel::top("beta-topbar")
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 10,
                right: 10,
                top: 10,
                bottom: 5,
            }))
            .show(root, |ui| {
                let top_actions = render_topbar(
                    ui,
                    viewport,
                    &self.textures,
                    self.theme,
                    &self.engine,
                    &snapshot,
                    self.state.available_update.as_ref(),
                );
                if top_actions.open_add_modal {
                    self.state.show_add_modal = true;
                }
                if top_actions.open_updater_modal {
                    self.state.show_updater_modal = true;
                    if let Some(upd) = self.state.available_update.clone() {
                        if self.state.update_manifest.is_none() {
                            self.state.update_manifest = Some(upd.clone());
                        }
                        // Un clic = descargar y, al terminar, instalar y reiniciar.
                        if self.state.download_rx.is_none()
                            && self.state.update_downloaded_path.is_none()
                        {
                            self.state.update_error = None;
                            self.state.update_status = "Descargando actualización...".to_string();
                            self.state.download_rx = Some(crate::updater::spawn_download(upd));
                        }
                    }
                }
                if top_actions.toggle_theme {
                    self.theme = self.theme.toggle();
                    theme::apply_theme(&ctx, self.theme);
                    let mut next = snapshot.settings.clone();
                    next.theme = self.theme.as_str().to_string();
                    self.engine.send(EngineCommand::UpdateSettings(next));
                }
            });

        // Floating Full-Height Left Sidebar Glass Pane
        egui::Panel::left("beta-sidebar")
            .resizable(false)
            .exact_size(266.0)
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 10,
                right: 5,
                top: 5,
                bottom: 10,
            }))
            .show(root, |ui| {
                render_sidebar(
                    ui,
                    viewport,
                    &self.textures,
                    self.theme,
                    &snapshot,
                    &mut self.state,
                );
            });

        // Main Workspace Column (Queue + Bottom Inspector OR Active Tool View)
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(Margin {
                left: 5,
                right: 10,
                top: 5,
                bottom: 10,
            }))
            .show(root, |ui| {
                if self.state.section == Section::Torrents {
                    let avail_h = ui.available_height();
                    let gap = 10.0;
                    let inspector_h = if selected.is_none() || self.state.inspector_collapsed {
                        48.0
                    } else {
                        let min_queue = 130.0;
                        let max_insp = (avail_h - gap - min_queue).max(48.0);
                        (avail_h * 0.40).clamp(215.0, 272.0).min(max_insp)
                    };
                    let queue_h = (avail_h - inspector_h - gap).max(90.0);

                    ui.spacing_mut().item_spacing.y = 0.0;

                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), queue_h),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_max_height(queue_h);
                            let panel_actions = render_torrents_panel(
                                ui,
                                viewport,
                                &self.textures,
                                self.theme,
                                &self.engine,
                                &snapshot,
                                &mut self.state,
                            );
                            if panel_actions.open_add_modal {
                                self.state.show_add_modal = true;
                            }
                        },
                    );

                    ui.add_space(gap);

                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), inspector_h),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_max_height(inspector_h);
                            render_inspector(
                                ui,
                                viewport,
                                &self.textures,
                                self.theme,
                                &self.engine,
                                &snapshot,
                                &mut self.state,
                                selected,
                            );
                        },
                    );
                } else {
                    render_tool_view(
                        ui,
                        viewport,
                        &self.textures,
                        self.theme,
                        &self.engine,
                        &snapshot,
                        &mut self.state,
                    );
                }
            });

        // Floating Notice Toast (Bottom Right)
        self.render_notice_toast(&ctx, viewport);

        // Full-Window Drag-and-Drop Overlay for .torrent files
        if dragging_files {
            self.render_drag_overlay(&ctx, viewport);
        }

        // Centered Modal Overlays
        render_modals(
            &ctx,
            viewport,
            &self.textures,
            self.theme,
            &self.engine,
            &mut self.state,
            &self.allow_exit,
        );

        // Smooth animation refresh while speedtest gauge runs, 250ms idle polling otherwise
        let prog = self.engine.speedtest_progress();
        let interval = if matches!(
            prog.phase,
            SpeedtestPhase::Connecting
                | SpeedtestPhase::Ping
                | SpeedtestPhase::Download
                | SpeedtestPhase::Upload
        ) {
            80
        } else {
            250
        };
        ctx.request_repaint_after(Duration::from_millis(interval));

        #[cfg(debug_assertions)]
        self.capture_verify_step(&ctx);
    }

    fn process_notices(&mut self) {
        for notice in self.engine.take_notices() {
            self.state.notice = Some((
                notice.error,
                notice.message,
                Instant::now() + Duration::from_secs(6),
            ));
        }
        if self
            .state
            .notice
            .as_ref()
            .is_some_and(|(_, _, expires_at)| Instant::now() >= *expires_at)
        {
            self.state.notice = None;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let open_torrent = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::O));
        if open_torrent {
            if let Some(paths) = super::opener::file_dialog()
                .add_filter("Archivos Torrent", &["torrent"])
                .pick_files()
            {
                for path in paths {
                    self.engine.send(EngineCommand::AddTorrentFile(path));
                }
            }
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::U)) {
            self.state.show_add_modal = true;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::N)) {
            self.state.section = Section::Create;
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            tray::request_exit(ctx, &self.allow_exit);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.state.image_preview.is_some() {
                self.state.image_preview = None;
            } else if self.state.remove_target.is_some() {
                self.state.remove_target = None;
            } else if self.state.show_updater_modal {
                self.state.show_updater_modal = false;
            } else if self.state.show_add_modal {
                self.state.show_add_modal = false;
            }
        }
    }

    fn handle_dropped_files(&self, ctx: &Context) -> bool {
        let (hovered, dropped) =
            ctx.input(|i| (!i.raw.hovered_files.is_empty(), i.raw.dropped_files.clone()));
        for file in dropped {
            let path = file.path().to_path_buf();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("torrent"))
            {
                self.engine.send(EngineCommand::AddTorrentFile(path));
            }
        }
        hovered
    }

    fn render_notice_toast(&mut self, ctx: &Context, viewport: Rect) {
        let Some((is_error, msg, _)) = &self.state.notice else {
            return;
        };
        let msg = msg.clone();
        let is_error = *is_error;
        let mut dismiss = false;

        egui::Area::new(egui::Id::unique("toast-notice"))
            .order(egui::Order::Foreground)
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -56.0))
            .show(ctx, |ui| {
                let border = if is_error {
                    self.theme.error_red()
                } else {
                    self.theme.green_live()
                };
                egui::Frame::NONE
                    .fill(self.theme.panel_solid())
                    .stroke(Stroke::new(1.2, border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (ireq, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            draw_icon(
                                ui.painter(),
                                ireq.center(),
                                15.0,
                                if is_error {
                                    IconKind::Info
                                } else {
                                    IconKind::CheckCircle
                                },
                                if is_error {
                                    self.theme.error_red()
                                } else {
                                    self.theme.green_ink()
                                },
                            );
                            ui.label(RichText::new(msg).size(12.5).color(self.theme.text()));
                            if glass_action_button(
                                ui,
                                self.theme,
                                Some(IconKind::Close),
                                self.theme.muted(),
                                "",
                                22.0,
                            )
                            .clicked()
                            {
                                dismiss = true;
                            }
                        });
                    });
            });

        if dismiss {
            self.state.notice = None;
        }
        let _ = viewport;
    }

    fn render_drag_overlay(&self, ctx: &Context, viewport: Rect) {
        egui::Area::new(egui::Id::unique("drag-drop-scrim"))
            .order(egui::Order::Tooltip)
            .fixed_pos(viewport.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(viewport.size(), egui::Sense::hover());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    Color32::from_rgba_unmultiplied(12, 13, 28, 175),
                );
            });

        egui::Area::new(egui::Id::unique("drag-drop-overlay"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                show_glass_pane(
                    ui,
                    viewport,
                    &self.textures,
                    self.theme,
                    18,
                    Margin::same(28),
                    |ui| {
                        ui.set_min_size(Vec2::new(380.0, 110.0));
                        ui.vertical_centered(|ui| {
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new("Suelta tu archivo .torrent aquí")
                                    .size(18.0)
                                    .strong()
                                    .color(self.theme.text()),
                            );
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("Se añadirá automáticamente a tu cola de descargas.")
                                    .size(13.0)
                                    .color(self.theme.secondary()),
                            );
                        });
                    },
                );
            });
    }
}

fn resolve_resource_from(exe_dir: &std::path::Path, name: &str) -> PathBuf {
    let portable = exe_dir.join("resources").join(name);
    if portable.exists() {
        return portable;
    }
    let beside_exe = exe_dir.join(name);
    if beside_exe.exists() {
        return beside_exe;
    }
    if let Some(workspace_root) = exe_dir.parent().and_then(std::path::Path::parent) {
        let dev_candidate = workspace_root.join("resources").join(name);
        if dev_candidate.exists() {
            return dev_candidate;
        }
    }
    #[cfg(debug_assertions)]
    {
        let manifest_candidate = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join(name);
        if manifest_candidate.exists() {
            return manifest_candidate;
        }
    }
    portable
}

fn resolve_resource(name: &str) -> PathBuf {
    resolve_resource_from(&paths::exe_dir(), name)
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(EMBEDDED_ICON_PNG)
        .ok()
        .or_else(|| image::open(resolve_resource("icon.png")).ok())?
        .to_rgba8();
    Some(egui::IconData {
        rgba: img.as_raw().clone(),
        width: img.width(),
        height: img.height(),
    })
}

impl eframe::App for TorrentApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render_frame(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.tray.take();
        self.engine.shutdown();
    }
}

#[cfg(debug_assertions)]
impl TorrentApp {
    fn prepare_verify_step(
        &mut self,
        ctx: &Context,
        snapshot: &mut crate::engine::DesktopStateSnapshot,
    ) {
        use crate::engine::{SpeedSample, TorrentStatus};
        if self.verify_step == 0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        }
        snapshot.engine_ready = true;
        match self.verify_step {
            0..=5 => {
                self.theme = Theme::Dark;
                theme::apply_theme(ctx, self.theme);
                self.state.section = Section::Torrents;
                self.state.show_add_modal = false;
                self.state.inspector_collapsed = true;
            }
            6..=11 => {
                Self::inject_demo_data(snapshot);
                self.theme = Theme::Dark;
                theme::apply_theme(ctx, self.theme);
                self.state.section = Section::Torrents;
                self.state.inspector_collapsed = false;
                self.state.detail_tab = DetailTab::Files;
            }
            12..=17 => {
                Self::inject_demo_data(snapshot);
                self.state.section = Section::Torrents;
                self.state.inspector_collapsed = false;
                self.state.detail_tab = DetailTab::Info;
            }
            18..=23 => {
                Self::inject_demo_data(snapshot);
                self.state.section = Section::Torrents;
                self.state.inspector_collapsed = false;
                self.state.detail_tab = DetailTab::Peers;
            }
            24..=29 => {
                Self::inject_demo_data(snapshot);
                self.state.section = Section::Torrents;
                self.state.inspector_collapsed = false;
                self.state.detail_tab = DetailTab::Trackers;
            }
            30..=35 => {
                Self::inject_demo_data(snapshot);
                self.state.section = Section::Torrents;
                self.state.inspector_collapsed = false;
                self.state.detail_tab = DetailTab::Speed;
            }
            _ => {
                self.allow_exit.store(true, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        snapshot.metrics.download_speed_bytes =
            snapshot.torrents.iter().map(|t| t.download_speed).sum();
        snapshot.metrics.upload_speed_bytes =
            snapshot.torrents.iter().map(|t| t.upload_speed).sum();
        snapshot.metrics.peak_download_speed_bytes = 58_400_000;
        snapshot.metrics.total_peers = 48;
        snapshot.metrics.listening_port = 62122;
        snapshot.metrics.downloading_count = snapshot
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Downloading)
            .count() as u64;
        snapshot.speed_history = (0..30)
            .map(|i| SpeedSample {
                timestamp: i as u64,
                down_mbps: 140.0 + ((i * 19) % 180) as f64,
                up_mbps: 24.0 + ((i * 7) % 35) as f64,
            })
            .collect();
    }

    fn capture_verify_step(&mut self, ctx: &Context) {
        let Some(dir) = self.verify_dir.clone() else {
            return;
        };
        let filename = match self.verify_step {
            3 => Some("bot-01-collapsed.png"),
            9 => Some("bot-02-files.png"),
            15 => Some("bot-03-info.png"),
            21 => Some("bot-04-peers.png"),
            27 => Some("bot-05-trackers.png"),
            33 => Some("bot-06-speed.png"),
            _ => None,
        };
        if let Some(name) = filename {
            let out_path = dir.join(name);
            let _ = std::fs::create_dir_all(&dir);
            ctx.request_screenshot(move |img| {
                let raw: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                let _ = image::save_buffer(
                    &out_path,
                    &raw,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
            });
        }
        self.verify_step += 1;
        ctx.request_repaint();
    }

    fn inject_demo_data(snapshot: &mut crate::engine::DesktopStateSnapshot) {
        use crate::engine::{TorrentFileItem, TorrentItem, TorrentPeerItem, TorrentStatus};
        let piece_segs: Vec<f64> = (0..180)
            .map(|i| {
                if i < 110 || (i > 125 && i < 150) {
                    1.0
                } else {
                    0.0
                }
            })
            .collect();
        let avail_segs: Vec<f64> = (0..180)
            .map(|i| 0.35 + ((i * 13) % 65) as f64 / 100.0)
            .collect();

        snapshot.torrents = vec![
            TorrentItem {
                id: "demo-1".to_string(),
                info_hash: "2d8e4a91f03b7c88aa11223344556677889900ab".to_string(),
                name: "Ubuntu 24.04.4 Desktop LTS AMD64 (ISO Oficial)".to_string(),
                magnet_uri: "magnet:?xt=urn:btih:2d8e4a91f03b7c88aa11223344556677889900ab"
                    .to_string(),
                status: TorrentStatus::Downloading,
                progress: 0.684,
                downloaded: 4_310_000_000,
                uploaded: 512_000_000,
                length: 6_300_000_000,
                download_speed: 42_500_000,
                upload_speed: 3_150_000,
                time_remaining: 46_000,
                elapsed_ms: 145_000,
                num_peers: 34,
                num_seeds: 21,
                availability: 4.82,
                ratio: 0.12,
                save_path: snapshot.settings.download_dir.clone(),
                queue_order: 0,
                piece_length: 4_194_304,
                total_pieces: 1502,
                completed_pieces: 1027,
                piece_segments: piece_segs,
                availability_segments: avail_segs,
                files: vec![
                    TorrentFileItem {
                        index: 0,
                        name: "ubuntu-24.04.4-desktop-amd64.iso".to_string(),
                        path: "ubuntu-24.04.4-desktop-amd64.iso".to_string(),
                        full_path: "C:\\Descargas\\ubuntu-24.04.4-desktop-amd64.iso".to_string(),
                        length: 6_299_500_000,
                        downloaded: 4_310_000_000,
                        progress: 0.684,
                        verified_ready: false,
                    },
                    TorrentFileItem {
                        index: 1,
                        name: "SHA256SUMS.txt".to_string(),
                        path: "SHA256SUMS.txt".to_string(),
                        full_path: "C:\\Descargas\\SHA256SUMS.txt".to_string(),
                        length: 500_000,
                        downloaded: 500_000,
                        progress: 1.0,
                        verified_ready: true,
                    },
                ],
                peers: vec![TorrentPeerItem {
                    id: "p1".to_string(),
                    address: "185.125.190.59:6881".to_string(),
                    kind: "Seed BT".to_string(),
                    download_speed: 18_200_000,
                    upload_speed: 450_000,
                    progress: 1.0,
                    ..Default::default()
                }],
                announce: vec![
                    "udp://tracker.opentrackr.org:1337/announce".to_string(),
                    "https://torrent.ubuntu.com/announce".to_string(),
                ],
                ..Default::default()
            },
            TorrentItem {
                id: "demo-2".to_string(),
                info_hash: "dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c".to_string(),
                name: "Big Buck Bunny 1080p H264".to_string(),
                status: TorrentStatus::Seeding,
                progress: 1.0,
                downloaded: 289_400_000,
                uploaded: 845_000_000,
                length: 289_400_000,
                download_speed: 0,
                upload_speed: 4_800_000,
                num_peers: 14,
                num_seeds: 19,
                availability: 12.0,
                done: true,
                ready: true,
                queue_order: 1,
                ..Default::default()
            },
            TorrentItem {
                id: "demo-3".to_string(),
                info_hash: "08ada5a7a6183aae1e09d831df6748d566095a10".to_string(),
                name: "Sintel Blender Open Movie (MP4)".to_string(),
                status: TorrentStatus::Queued,
                progress: 0.0,
                length: 135_200_000,
                queue_order: 2,
                ..Default::default()
            },
        ];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn resolve_resource_prefers_bundled_resources_folder() {
        let dir = TempDir::new().expect("temp");
        let app_dir = dir.path().join("Torrent+");
        let res_dir = app_dir.join("resources");
        std::fs::create_dir_all(&res_dir).expect("create resources");
        let aria2 = res_dir.join("aria2c.exe");
        std::fs::write(&aria2, b"stub").expect("write stub");

        assert_eq!(resolve_resource_from(&app_dir, "aria2c.exe"), aria2);
    }

    #[test]
    fn resolve_resource_supports_workspace_two_levels_up() {
        let dir = TempDir::new().expect("temp");
        let workspace = dir.path().join("repo");
        let res_dir = workspace.join("resources");
        let target_release = workspace.join("target").join("release");
        std::fs::create_dir_all(&res_dir).expect("create resources");
        std::fs::create_dir_all(&target_release).expect("create target/release");
        let aria2 = res_dir.join("aria2c.exe");
        std::fs::write(&aria2, b"stub").expect("write stub");

        assert_eq!(resolve_resource_from(&target_release, "aria2c.exe"), aria2);
    }
}
