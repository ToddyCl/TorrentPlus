use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Margin, Rect, RichText, Sense, Stroke};

use crate::engine::{
    CreateTorrentOptions, DesktopStateSnapshot, EngineCommand, EngineHandle, SpeedtestPhase,
    TorrentStatus,
};
use crate::license::{LicenseTier, detect_license};
use crate::paths;

use super::constants::{APP_NAME, APP_VERSION, VERSION_HISTORY};
use super::format;
use super::icons::IconKind;
use super::opener;
use super::state::{Section, UiState};
use super::theme::{BackdropTextures, Theme};
use super::widgets::{
    badge_pill, dual_speed_sparkline, glass_action_button, green_cta_button, icon_text_button,
    piece_visual_bars, show_glass_pane, speedtest_gauge, status_badge,
};

pub fn render_tool_view(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    show_glass_pane(ui, viewport, textures, theme, 16, Margin::same(0), |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(ui.available_height());

        egui::ScrollArea::vertical()
            .id_salt(("tool-view-scroll", state.section as usize))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(Margin::symmetric(20, 18))
                    .show(ui, |ui| match state.section {
                        Section::Torrents => {}
                        Section::Process => render_process_view(ui, theme, engine, snapshot, state),
                        Section::Create => render_create_view(ui, theme, engine, snapshot, state),
                        Section::Speedtest => {
                            render_speedtest_view(ui, theme, engine, snapshot, state)
                        }
                        Section::Trackers => {
                            render_trackers_view(ui, theme, engine, snapshot, state)
                        }
                        Section::Speed => render_speed_view(ui, theme, engine, snapshot, state),
                        Section::Readme => render_readme_view(ui, theme),
                        Section::Version => render_version_view(ui, theme, state),
                    });
            });
    });
}

fn section_header(ui: &mut egui::Ui, theme: Theme, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).size(20.0).strong().color(theme.text()));
    ui.add_space(3.0);
    ui.label(RichText::new(subtitle).size(12.5).color(theme.secondary()));
    ui.add_space(14.0);
}

fn card_frame(ui: &mut egui::Ui, theme: Theme, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme.pane_subtle())
        .stroke(Stroke::new(1.0, theme.border()))
        .corner_radius(12)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn metric_card(ui: &mut egui::Ui, theme: Theme, label: &str, value: &str, color: Color32) {
    egui::Frame::NONE
        .fill(theme.pane_subtle())
        .stroke(Stroke::new(1.0, theme.border()))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).size(11.0).color(theme.muted()));
            ui.add_space(3.0);
            ui.label(
                RichText::new(value)
                    .monospace()
                    .size(18.0)
                    .strong()
                    .color(color),
            );
        });
}

// ---------------------------------------------------------------------------
// 1. Proceso en tiempo real
// ---------------------------------------------------------------------------
fn render_process_view(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Proceso en tiempo real").size(20.0).strong().color(theme.text()));
            ui.label(
                RichText::new("Cola activa, prioridad de descarga, verificación de piezas y disponibilidad del swarm.")
                    .size(12.5)
                    .color(theme.secondary()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glass_action_button(ui, theme, Some(IconKind::Layers), theme.accent(), "Ir a Descargas", 30.0)
                .clicked()
            {
                state.section = Section::Torrents;
            }
        });
    });
    ui.add_space(14.0);

    let queued_count = snapshot
        .torrents
        .iter()
        .filter(|t| t.status == TorrentStatus::Queued)
        .count();

    ui.columns(4, |cols| {
        metric_card(
            &mut cols[0],
            theme,
            "Descargando",
            &snapshot.metrics.downloading_count.to_string(),
            theme.green_ink(),
        );
        metric_card(
            &mut cols[1],
            theme,
            "En cola",
            &queued_count.to_string(),
            theme.amber_ink(),
        );
        metric_card(
            &mut cols[2],
            theme,
            "Peers conectados",
            &snapshot.metrics.total_peers.to_string(),
            theme.accent(),
        );
        metric_card(
            &mut cols[3],
            theme,
            "Pico de bajada",
            &format::speed(snapshot.metrics.peak_download_speed_bytes),
            theme.coral(),
        );
    });

    ui.add_space(14.0);

    if snapshot.torrents.is_empty() {
        card_frame(ui, theme, |ui| {
            ui.label(
                RichText::new("No hay torrents cargados actualmente. Añade una descarga para monitorear sus piezas en vivo.")
                    .size(13.0)
                    .color(theme.secondary()),
            );
        });
        return;
    }

    card_frame(ui, theme, |ui| {
        ui.label(
            RichText::new("Cola y prioridad actual")
                .size(13.5)
                .strong()
                .color(theme.text()),
        );
        ui.add_space(8.0);

        for t in &snapshot.torrents {
            let is_sel = state.selected_id.as_deref() == Some(t.id.as_str());
            let fill = if is_sel {
                theme.row_selected()
            } else {
                theme.input_bg()
            };
            let border = if is_sel {
                theme.accent()
            } else {
                theme.border_subtle()
            };

            egui::Frame::NONE
                .fill(fill)
                .stroke(Stroke::new(1.0, border))
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("#{}", t.queue_order + 1))
                                .monospace()
                                .size(11.5)
                                .strong()
                                .color(theme.muted()),
                        );
                        status_badge(ui, theme, t.status);
                        let name_resp = ui.add(
                            egui::Label::new(
                                RichText::new(&t.name)
                                    .size(12.5)
                                    .strong()
                                    .color(theme.text()),
                            )
                            .truncate()
                            .sense(Sense::click()),
                        );
                        if name_resp.clicked() {
                            state.selected_id = Some(t.id.clone());
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0;
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Refresh),
                                theme.green_ink(),
                                "",
                                24.0,
                            )
                            .on_hover_text("Re-anunciar a trackers y DHT")
                            .clicked()
                            {
                                engine.send(EngineCommand::Reannounce(t.id.clone()));
                            }
                            if t.paused {
                                if glass_action_button(
                                    ui,
                                    theme,
                                    Some(IconKind::Play),
                                    theme.green_ink(),
                                    "",
                                    24.0,
                                )
                                .on_hover_text("Reanudar")
                                .clicked()
                                {
                                    engine.send(EngineCommand::Resume(t.id.clone()));
                                }
                            } else if !t.done
                                && glass_action_button(
                                    ui,
                                    theme,
                                    Some(IconKind::Pause),
                                    theme.amber_ink(),
                                    "",
                                    24.0,
                                )
                                .on_hover_text("Pausar")
                                .clicked()
                            {
                                engine.send(EngineCommand::Pause(t.id.clone()));
                            }

                            if t.status == TorrentStatus::Queued {
                                if glass_action_button(
                                    ui,
                                    theme,
                                    Some(IconKind::ChevronDown),
                                    theme.secondary(),
                                    "",
                                    24.0,
                                )
                                .on_hover_text("Bajar en cola")
                                .clicked()
                                {
                                    engine.send(EngineCommand::MoveQueue(t.id.clone(), 1));
                                }
                                if glass_action_button(
                                    ui,
                                    theme,
                                    Some(IconKind::ChevronUp),
                                    theme.secondary(),
                                    "",
                                    24.0,
                                )
                                .on_hover_text("Subir en cola")
                                .clicked()
                                {
                                    engine.send(EngineCommand::MoveQueue(t.id.clone(), -1));
                                }
                            }

                            ui.label(
                                RichText::new(format!(
                                    "{:.1}% · ↓ {} · {} peers",
                                    t.progress * 100.0,
                                    format::speed(t.download_speed),
                                    t.num_peers
                                ))
                                .monospace()
                                .size(11.0)
                                .color(theme.secondary()),
                            );
                        });
                    });
                });

            ui.add_space(5.0);
        }
    });

    ui.add_space(12.0);

    let selected = state
        .selected_id
        .as_deref()
        .and_then(|id| snapshot.torrents.iter().find(|t| t.id == id))
        .or_else(|| snapshot.torrents.first());

    if let Some(t) = selected {
        card_frame(ui, theme, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Mapa de piezas en vivo: {}", t.name))
                        .size(14.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Folder),
                        theme.folder_gold(),
                        "Abrir carpeta",
                        26.0,
                    )
                    .clicked()
                    {
                        let folder = if t.save_path.is_empty() {
                            &snapshot.settings.download_dir
                        } else {
                            &t.save_path
                        };
                        opener::open_folder(folder);
                    }
                });
            });
            ui.add_space(10.0);
            piece_visual_bars(ui, theme, t, true);
            ui.add_space(12.0);

            ui.columns(3, |cols| {
                cols[0].label(
                    RichText::new(format!(
                        "Piezas verificadas: {} / {}",
                        t.completed_pieces, t.total_pieces
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.secondary()),
                );
                cols[1].label(
                    RichText::new(format!(
                        "Tamaño de pieza: {}",
                        format::bytes(t.piece_length)
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.secondary()),
                );
                cols[2].label(
                    RichText::new(format!(
                        "Desperdiciado: {} · Fallos Hash: {}",
                        format::bytes(t.wasted_bytes),
                        t.hash_fails
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.secondary()),
                );
            });
        });
    }
}

// ---------------------------------------------------------------------------
// 2. Crear .torrent
// ---------------------------------------------------------------------------
fn render_create_view(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    section_header(
        ui,
        theme,
        "Crear archivo .torrent",
        "Empaqueta archivos o carpetas locales con cálculo SHA-1 de piezas y enlace Magnet instantáneo.",
    );

    if state.create_trackers.is_empty() && !snapshot.trackers.is_empty() {
        let defaults: Vec<&str> = snapshot
            .trackers
            .iter()
            .filter(|t| t.enabled)
            .take(6)
            .map(|t| t.url.as_str())
            .collect();
        state.create_trackers = defaults.join("\n");
    }

    card_frame(ui, theme, |ui| {
        ui.label(
            RichText::new("1. Origen de archivos o carpeta")
                .size(13.0)
                .strong()
                .color(theme.text()),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if green_cta_button(ui, theme, IconKind::FilePlus, "Seleccionar archivos", 30.0)
                .clicked()
            {
                if let Some(files) = rfd::FileDialog::new().pick_files() {
                    for f in files {
                        if !state.create_sources.contains(&f) {
                            state.create_sources.push(f);
                        }
                    }
                    if state.create_name.is_empty() {
                        if let Some(first) = state
                            .create_sources
                            .first()
                            .and_then(|p| p.file_stem())
                            .and_then(|s| s.to_str())
                        {
                            state.create_name = first.to_string();
                        }
                    }
                }
            }
            if glass_action_button(
                ui,
                theme,
                Some(IconKind::Folder),
                theme.folder_gold(),
                "Seleccionar carpeta",
                30.0,
            )
            .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    state.create_sources = vec![dir.clone()];
                    if let Some(name) = dir.file_name().and_then(|s| s.to_str()) {
                        state.create_name = name.to_string();
                    }
                }
            }
            if !state.create_sources.is_empty()
                && glass_action_button(
                    ui,
                    theme,
                    Some(IconKind::Trash),
                    theme.coral(),
                    "Limpiar lista",
                    30.0,
                )
                .clicked()
            {
                state.create_sources.clear();
            }
        });

        ui.add_space(8.0);
        if state.create_sources.is_empty() {
            ui.label(
                RichText::new("Aún no has seleccionado ningún archivo o carpeta.")
                    .size(12.0)
                    .color(theme.muted()),
            );
        } else {
            let mut remove_idx = None;
            for (idx, p) in state.create_sources.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(p.to_string_lossy())
                            .monospace()
                            .size(11.5)
                            .color(theme.secondary()),
                    );
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Close),
                        theme.muted(),
                        "",
                        20.0,
                    )
                    .clicked()
                    {
                        remove_idx = Some(idx);
                    }
                });
            }
            if let Some(idx) = remove_idx {
                state.create_sources.remove(idx);
            }
        }
    });

    ui.add_space(12.0);

    card_frame(ui, theme, |ui| {
        ui.label(
            RichText::new("2. Parámetros del torrent")
                .size(13.0)
                .strong()
                .color(theme.text()),
        );
        ui.add_space(8.0);

        ui.columns(2, |cols| {
            cols[0].label(
                RichText::new("Nombre (opcional):")
                    .size(11.5)
                    .color(theme.secondary()),
            );
            cols[0].add_space(3.0);
            cols[0].add(
                egui::TextEdit::singleline(&mut state.create_name)
                    .hint_text("Nombre automático desde carpeta/archivo")
                    .desired_width(f32::INFINITY),
            );

            cols[1].label(
                RichText::new("Tamaño de pieza:")
                    .size(11.5)
                    .color(theme.secondary()),
            );
            cols[1].add_space(3.0);
            cols[1].horizontal_wrapped(|ui| {
                let piece_opts = [
                    (0u64, "Auto"),
                    (262_144, "256 KB"),
                    (524_288, "512 KB"),
                    (1_048_576, "1 MB"),
                    (4_194_304, "4 MB"),
                    (8_388_608, "8 MB"),
                ];
                for (val, lbl) in piece_opts {
                    let active = state.create_piece_length == val;
                    let (bg, fg) = if active {
                        (theme.nav_active(), Color32::WHITE)
                    } else {
                        (theme.btn_bg(), theme.secondary())
                    };
                    if icon_text_button(
                        ui,
                        theme,
                        None,
                        fg,
                        lbl,
                        bg,
                        theme.btn_hover(),
                        fg,
                        theme.border(),
                        24.0,
                    )
                    .clicked()
                    {
                        state.create_piece_length = val;
                    }
                }
            });
        });

        ui.add_space(10.0);
        ui.label(
            RichText::new("Guardar archivo .torrent en (opcional):")
                .size(11.5)
                .color(theme.secondary()),
        );
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.create_output)
                    .hint_text("Por defecto se guarda junto al origen o en tu carpeta de descargas")
                    .desired_width((ui.available_width() - 135.0).max(160.0)),
            );
            if glass_action_button(
                ui,
                theme,
                Some(IconKind::Folder),
                theme.folder_gold(),
                "Elegir ruta",
                26.0,
            )
            .clicked()
            {
                let suggested = if state.create_name.is_empty() {
                    "mi-torrent.torrent".to_string()
                } else {
                    format!("{}.torrent", state.create_name.trim())
                };
                if let Some(save) = rfd::FileDialog::new()
                    .set_file_name(&suggested)
                    .add_filter("Torrent", &["torrent"])
                    .save_file()
                {
                    state.create_output = save.to_string_lossy().to_string();
                }
            }
        });

        ui.add_space(10.0);
        ui.label(
            RichText::new("Trackers announce (uno por línea):")
                .size(11.5)
                .color(theme.secondary()),
        );
        ui.add_space(3.0);
        ui.add(
            egui::TextEdit::multiline(&mut state.create_trackers)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .font(egui::FontId::monospace(11.5)),
        );

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut state.create_seed,
                "Sembrar inmediatamente tras crearlo",
            );
            ui.add_space(16.0);
            ui.checkbox(
                &mut state.create_private,
                "Torrent privado (desactiva DHT/PEX en clientes)",
            );
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let can_create = !state.create_sources.is_empty();
            ui.add_enabled_ui(can_create, |ui| {
                if green_cta_button(ui, theme, IconKind::Zap, "Crear archivo .torrent", 34.0)
                    .clicked()
                {
                    engine.clear_create_torrent_result();
                    let out = if state.create_output.trim().is_empty() {
                        let base_name = if !state.create_name.trim().is_empty() {
                            state.create_name.trim().to_string()
                        } else {
                            state
                                .create_sources
                                .first()
                                .and_then(|p| p.file_stem())
                                .and_then(|s| s.to_str())
                                .unwrap_or("nuevo-torrent")
                                .to_string()
                        };
                        PathBuf::from(&snapshot.settings.download_dir)
                            .join(format!("{base_name}.torrent"))
                    } else {
                        PathBuf::from(state.create_output.trim())
                    };
                    let trackers: Vec<String> = state
                        .create_trackers
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect();
                    let piece_length = if state.create_piece_length >= 16 * 1024 {
                        state.create_piece_length
                    } else {
                        1_048_576
                    };
                    engine.send(EngineCommand::CreateTorrent(
                        CreateTorrentOptions {
                            sources: state.create_sources.clone(),
                            output_path: out,
                            piece_length,
                            trackers,
                        },
                        state.create_seed,
                    ));
                }
            });
            if !can_create {
                ui.label(
                    RichText::new("Selecciona al menos un archivo o carpeta primero.")
                        .size(11.5)
                        .color(theme.muted()),
                );
            }
        });
    });

    if let Some(res) = engine.create_torrent_result() {
        ui.add_space(12.0);
        match res {
            Ok(info) => {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(16, 185, 129, 28))
                    .stroke(Stroke::new(1.0, theme.green_live()))
                    .corner_radius(12)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Torrent creado: {}", info.name))
                                    .size(14.0)
                                    .strong()
                                    .color(theme.green_ink()),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if glass_action_button(
                                        ui,
                                        theme,
                                        Some(IconKind::Close),
                                        theme.muted(),
                                        "",
                                        22.0,
                                    )
                                    .clicked()
                                    {
                                        engine.clear_create_torrent_result();
                                    }
                                },
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "InfoHash: {} · {} · {} piezas ({})",
                                info.info_hash,
                                format::bytes(info.total_size),
                                info.total_pieces,
                                format::bytes(info.piece_length)
                            ))
                            .monospace()
                            .size(11.5)
                            .color(theme.text()),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Archivo: {}",
                                info.output_path.to_string_lossy()
                            ))
                            .monospace()
                            .size(11.0)
                            .color(theme.secondary()),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Copy),
                                theme.accent(),
                                "Copiar Magnet",
                                28.0,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(info.magnet_uri.clone());
                                state.notice = Some((
                                    false,
                                    "Magnet URI copiado al portapapeles.".to_string(),
                                    Instant::now() + Duration::from_secs(3),
                                ));
                            }
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Copy),
                                theme.secondary(),
                                "Copiar Hash",
                                28.0,
                            )
                            .clicked()
                            {
                                ui.ctx().copy_text(info.info_hash.clone());
                            }
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Folder),
                                theme.folder_gold(),
                                "Abrir carpeta",
                                28.0,
                            )
                            .clicked()
                            {
                                if let Some(parent) = info.output_path.parent() {
                                    opener::open_folder(parent);
                                }
                            }
                        });
                    });
            }
            Err(err) => {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(244, 63, 94, 30))
                    .stroke(Stroke::new(1.0, theme.error_red()))
                    .corner_radius(12)
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Error al crear .torrent: {err}"))
                                .size(12.5)
                                .color(theme.error_red()),
                        );
                    });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Test de Velocidad
// ---------------------------------------------------------------------------
fn render_speedtest_view(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    section_header(
        ui,
        theme,
        "Test de Velocidad Real",
        "Mide latencia, jitter, descarga y subida reales con Cloudflare y calibra automáticamente la capacidad óptima del cliente.",
    );

    let prog = engine.speedtest_progress();
    let is_running = matches!(
        prog.phase,
        SpeedtestPhase::Connecting
            | SpeedtestPhase::Ping
            | SpeedtestPhase::Download
            | SpeedtestPhase::Upload
    );

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.vertical_centered(|ui| {
                speedtest_gauge(ui, theme, &prog);
                ui.add_space(10.0);
                if is_running {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Close),
                        theme.coral(),
                        "Cancelar prueba",
                        34.0,
                    )
                    .clicked()
                    {
                        engine.send(EngineCommand::CancelSpeedtest);
                    }
                } else if green_cta_button(
                    ui,
                    theme,
                    IconKind::Gauge,
                    "Iniciar medición completa",
                    36.0,
                )
                .clicked()
                {
                    engine.send(EngineCommand::Speedtest);
                }
            });
            if let Some(err) = &prog.error {
                ui.add_space(8.0);
                ui.label(RichText::new(err).size(11.5).color(theme.error_red()));
            }
        });

        cols[1].vertical(|ui| {
            ui.columns(2, |c| {
                metric_card(
                    &mut c[0],
                    theme,
                    "PING",
                    &if prog.ping_ms > 0.0 {
                        format!("{:.1} ms", prog.ping_ms)
                    } else {
                        "— ms".to_string()
                    },
                    theme.text(),
                );
                metric_card(
                    &mut c[1],
                    theme,
                    "JITTER",
                    &if prog.jitter_ms > 0.0 {
                        format!("{:.1} ms", prog.jitter_ms)
                    } else {
                        "— ms".to_string()
                    },
                    theme.secondary(),
                );
            });
            ui.add_space(8.0);
            ui.columns(2, |c| {
                metric_card(
                    &mut c[0],
                    theme,
                    "BAJADA ↓",
                    &if prog.download_mbps > 0.0 {
                        format::mbps(prog.download_mbps)
                    } else {
                        "— Mbps".to_string()
                    },
                    theme.green_ink(),
                );
                metric_card(
                    &mut c[1],
                    theme,
                    "SUBIDA ↑",
                    &if prog.upload_mbps > 0.0 {
                        format::mbps(prog.upload_mbps)
                    } else {
                        "— Mbps".to_string()
                    },
                    theme.accent(),
                );
            });
            ui.add_space(8.0);
            card_frame(ui, theme, |ui| {
                ui.label(
                    RichText::new("Red detectada")
                        .size(12.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "ISP: {}",
                        if prog.isp.is_empty() {
                            "—"
                        } else {
                            &prog.isp
                        }
                    ))
                    .size(11.5)
                    .color(theme.secondary()),
                );
                ui.label(
                    RichText::new(format!(
                        "IP pública: {}",
                        if prog.ip.is_empty() { "—" } else { &prog.ip }
                    ))
                    .monospace()
                    .size(11.5)
                    .color(theme.secondary()),
                );
                ui.label(
                    RichText::new(format!(
                        "Nodo: {}",
                        if prog.server.is_empty() {
                            "Cloudflare Edge"
                        } else {
                            &prog.server
                        }
                    ))
                    .size(11.5)
                    .color(theme.muted()),
                );
            });
        });
    });

    if let Some(Ok(result)) = engine.speedtest_result() {
        ui.add_space(12.0);
        let rec_conns = if result.download_mbps >= 300.0 {
            400
        } else if result.download_mbps >= 80.0 {
            250
        } else {
            150
        };
        let rec_ul_bps = if result.upload_mbps > 4.0 {
            ((result.upload_mbps * 0.70) * 125_000.0) as i64
        } else {
            0
        };

        card_frame(ui, theme, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Ajuste recomendado según tu conexión").size(13.5).strong().color(theme.green_ink()));
                    ui.label(
                        RichText::new(format!(
                            "Sugerencia: {rec_conns} peers globales y tope de subida {} (70% de {:.1} Mbps para proteger ACKs de bajada).",
                            format::speed_limit(rec_ul_bps),
                            result.upload_mbps
                        ))
                        .size(12.0)
                        .color(theme.secondary()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if green_cta_button(ui, theme, IconKind::Zap, "Aplicar óptimo", 32.0).clicked() {
                        let mut next = snapshot.settings.clone();
                        next.max_conns = rec_conns;
                        next.upload_limit_bps = rec_ul_bps;
                        engine.send(EngineCommand::UpdateSettings(next));
                        state.settings_dirty = false;
                        state.notice = Some((
                            false,
                            "Configuración óptima aplicada desde el test de velocidad.".to_string(),
                            Instant::now() + Duration::from_secs(4),
                        ));
                    }
                });
            });
        });
    }
}

// ---------------------------------------------------------------------------
// 4. Trackers
// ---------------------------------------------------------------------------
fn render_trackers_view(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Trackers de Alto Rendimiento").size(20.0).strong().color(theme.text()));
            ui.label(
                RichText::new("Inyecta automáticamente los mejores trackers en tus torrents y mide su latencia real UDP/HTTPS.")
                    .size(12.5)
                    .color(theme.secondary()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if glass_action_button(ui, theme, Some(IconKind::Refresh), theme.secondary(), "Restaurar", 29.0)
                .clicked()
            {
                engine.send(EngineCommand::ResetTrackers);
            }
            if glass_action_button(ui, theme, Some(IconKind::Activity), theme.accent(), "Probar todos", 29.0)
                .clicked()
            {
                engine.send(EngineCommand::TestAllTrackers);
            }
            if green_cta_button(ui, theme, IconKind::Zap, "Importar Top Trackers", 29.0).clicked() {
                engine.send(EngineCommand::RefreshBestTrackers);
            }
        });
    });
    ui.add_space(14.0);

    card_frame(ui, theme, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Límite de peers globales:")
                    .size(12.5)
                    .strong()
                    .color(theme.text()),
            );
            for (val, lbl) in [(150, "150"), (250, "250"), (400, "400"), (0, "Sin límite")] {
                let active = snapshot.settings.max_conns == val;
                let (bg, fg) = if active {
                    (theme.nav_active(), Color32::WHITE)
                } else {
                    (theme.btn_bg(), theme.secondary())
                };
                if icon_text_button(
                    ui,
                    theme,
                    None,
                    fg,
                    lbl,
                    bg,
                    theme.btn_hover(),
                    fg,
                    theme.border(),
                    26.0,
                )
                .clicked()
                {
                    let mut next = snapshot.settings.clone();
                    next.max_conns = val;
                    engine.send(EngineCommand::UpdateSettings(next));
                }
            }
            ui.add_space(12.0);
            let mut auto_boost = snapshot.settings.auto_boost_trackers;
            if ui
                .checkbox(&mut auto_boost, "Inyección automática en nuevos magnets")
                .changed()
            {
                let mut next = snapshot.settings.clone();
                next.auto_boost_trackers = auto_boost;
                engine.send(EngineCommand::UpdateSettings(next));
            }
        });
    });

    ui.add_space(10.0);

    card_frame(ui, theme, |ui| {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.tracker_input)
                    .hint_text("Añadir tracker (udp://..., http://... o https://...)")
                    .desired_width((ui.available_width() - 105.0).max(180.0)),
            );
            if green_cta_button(ui, theme, IconKind::Plus, "Añadir", 28.0).clicked() {
                let url = state.tracker_input.trim().to_string();
                if !url.is_empty() {
                    engine.send(EngineCommand::AddTracker(url));
                    state.tracker_input.clear();
                }
            }
        });
    });

    ui.add_space(10.0);

    for tracker in &snapshot.trackers {
        egui::Frame::NONE
            .fill(theme.pane_subtle())
            .stroke(Stroke::new(1.0, theme.border_subtle()))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let toggle_lbl = if tracker.enabled {
                        "Activo"
                    } else {
                        "Inactivo"
                    };
                    let (bg, fg) = if tracker.enabled {
                        (
                            Color32::from_rgba_unmultiplied(16, 185, 129, 36),
                            theme.green_ink(),
                        )
                    } else {
                        (theme.pill_bg(), theme.muted())
                    };
                    if icon_text_button(
                        ui,
                        theme,
                        None,
                        fg,
                        toggle_lbl,
                        bg,
                        theme.btn_hover(),
                        fg,
                        theme.border(),
                        24.0,
                    )
                    .clicked()
                    {
                        engine.send(EngineCommand::ToggleTracker(tracker.url.clone()));
                    }

                    ui.add(
                        egui::Label::new(
                            RichText::new(&tracker.url)
                                .monospace()
                                .size(11.5)
                                .color(theme.text()),
                        )
                        .truncate(),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Trash),
                            theme.coral(),
                            "",
                            24.0,
                        )
                        .on_hover_text("Quitar tracker")
                        .clicked()
                        {
                            engine.send(EngineCommand::RemoveTracker(tracker.url.clone()));
                        }
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Refresh),
                            theme.accent(),
                            "Probar",
                            24.0,
                        )
                        .clicked()
                        {
                            engine.send(EngineCommand::TestTracker(tracker.url.clone()));
                        }
                        let st_text = match tracker.latency_ms {
                            Some(ms) => format!("{} · {ms} ms", tracker.status),
                            None => tracker.status.clone(),
                        };
                        let st_col = if tracker.status.contains("línea") {
                            theme.green_ink()
                        } else if tracker.status == "Error" {
                            theme.error_red()
                        } else {
                            theme.muted()
                        };
                        badge_pill(ui, &st_text, theme.pill_bg(), st_col, theme.border(), true);
                    });
                });
            });
        ui.add_space(5.0);
    }
}

// ---------------------------------------------------------------------------
// 5. Velocidad Máxima & Configuración
// ---------------------------------------------------------------------------
fn render_speed_view(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    if !state.settings_dirty {
        state.max_conns = snapshot.settings.max_conns;
        state.max_concurrent = snapshot.settings.max_concurrent_downloads;
        state.download_limit = snapshot.settings.download_limit_bps;
        state.upload_limit = snapshot.settings.upload_limit_bps;
        state.listen_port_input = snapshot.settings.listen_port.to_string();
        state.sequential = snapshot.settings.sequential_mode;
    }

    section_header(
        ui,
        theme,
        "Velocidad Máxima y Motor BitTorrent",
        "Controla límites de ancho de banda, conexiones simultáneas, puerto de escucha y descarga secuencial.",
    );

    card_frame(ui, theme, |ui| {
        ui.label(
            RichText::new("Historial global (últimos 60 segundos)")
                .size(13.0)
                .strong()
                .color(theme.text()),
        );
        ui.add_space(6.0);
        dual_speed_sparkline(ui, theme, &snapshot.speed_history, 150.0);
    });

    ui.add_space(12.0);

    ui.columns(2, |cols| {
        card_frame(&mut cols[0], theme, |ui| {
            ui.label(
                RichText::new("Tope de Bajada Global")
                    .size(13.0)
                    .strong()
                    .color(theme.text()),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (bps, lbl) in [
                    (0i64, "Sin límite"),
                    (10_485_760, "10 MB/s"),
                    (26_214_400, "25 MB/s"),
                    (52_428_800, "50 MB/s"),
                    (104_857_600, "100 MB/s"),
                ] {
                    let active = state.download_limit == bps;
                    let (bg, fg) = if active {
                        (theme.nav_active(), Color32::WHITE)
                    } else {
                        (theme.btn_bg(), theme.secondary())
                    };
                    if icon_text_button(
                        ui,
                        theme,
                        None,
                        fg,
                        lbl,
                        bg,
                        theme.btn_hover(),
                        fg,
                        theme.border(),
                        26.0,
                    )
                    .clicked()
                    {
                        state.download_limit = bps;
                        state.settings_dirty = true;
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Actual: {}",
                    format::speed_limit(state.download_limit)
                ))
                .monospace()
                .size(11.5)
                .color(theme.green_ink()),
            );
        });

        card_frame(&mut cols[1], theme, |ui| {
            ui.label(
                RichText::new("Tope de Subida Global")
                    .size(13.0)
                    .strong()
                    .color(theme.text()),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for (bps, lbl) in [
                    (0i64, "Sin límite"),
                    (2_097_152, "2 MB/s"),
                    (5_242_880, "5 MB/s"),
                    (10_485_760, "10 MB/s"),
                    (26_214_400, "25 MB/s"),
                ] {
                    let active = state.upload_limit == bps;
                    let (bg, fg) = if active {
                        (theme.nav_active(), Color32::WHITE)
                    } else {
                        (theme.btn_bg(), theme.secondary())
                    };
                    if icon_text_button(
                        ui,
                        theme,
                        None,
                        fg,
                        lbl,
                        bg,
                        theme.btn_hover(),
                        fg,
                        theme.border(),
                        26.0,
                    )
                    .clicked()
                    {
                        state.upload_limit = bps;
                        state.settings_dirty = true;
                    }
                }
            });
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "Actual: {}",
                    format::speed_limit(state.upload_limit)
                ))
                .monospace()
                .size(11.5)
                .color(theme.accent()),
            );
        });
    });

    ui.add_space(12.0);

    card_frame(ui, theme, |ui| {
        ui.label(
            RichText::new("Parámetros del motor aria2 y almacenamiento")
                .size(13.0)
                .strong()
                .color(theme.text()),
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Conexiones máximas por torrent:")
                    .size(12.0)
                    .color(theme.secondary()),
            );
            for (val, lbl) in [(150, "150"), (250, "250"), (400, "400"), (0, "Sin límite")] {
                let active = state.max_conns == val;
                let (bg, fg) = if active {
                    (theme.nav_active(), Color32::WHITE)
                } else {
                    (theme.btn_bg(), theme.secondary())
                };
                if icon_text_button(
                    ui,
                    theme,
                    None,
                    fg,
                    lbl,
                    bg,
                    theme.btn_hover(),
                    fg,
                    theme.border(),
                    26.0,
                )
                .clicked()
                {
                    state.max_conns = val;
                    state.settings_dirty = true;
                }
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Descargas simultáneas máximas:")
                    .size(12.0)
                    .color(theme.secondary()),
            );
            if ui
                .add(egui::Slider::new(&mut state.max_concurrent, 1..=12))
                .changed()
            {
                state.settings_dirty = true;
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Puerto BitTorrent / DHT (0 = aleatorio):")
                    .size(12.0)
                    .color(theme.secondary()),
            );
            if ui
                .add(egui::TextEdit::singleline(&mut state.listen_port_input).desired_width(86.0))
                .changed()
            {
                state.settings_dirty = true;
            }
            ui.add_space(16.0);
            if ui
                .checkbox(
                    &mut state.sequential,
                    "Modo secuencial (prioriza piezas en orden para streaming)",
                )
                .changed()
            {
                state.settings_dirty = true;
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Carpeta por defecto: {}",
                    snapshot.settings.download_dir
                ))
                .monospace()
                .size(11.5)
                .color(theme.secondary()),
            );
            if glass_action_button(
                ui,
                theme,
                Some(IconKind::FolderCog),
                theme.folder_gold(),
                "Cambiar carpeta",
                26.0,
            )
            .clicked()
            {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    let mut next = snapshot.settings.clone();
                    next.download_dir = folder.to_string_lossy().to_string();
                    engine.send(EngineCommand::UpdateSettings(next));
                }
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if green_cta_button(ui, theme, IconKind::CheckCircle, "Guardar cambios", 32.0).clicked()
            {
                let mut next = snapshot.settings.clone();
                next.max_conns = state.max_conns;
                next.max_concurrent_downloads = state.max_concurrent;
                next.download_limit_bps = state.download_limit;
                next.upload_limit_bps = state.upload_limit;
                next.sequential_mode = state.sequential;
                if let Ok(port) = state.listen_port_input.trim().parse::<u16>() {
                    next.listen_port = port;
                }
                engine.send(EngineCommand::UpdateSettings(next));
                state.settings_dirty = false;
                state.notice = Some((
                    false,
                    "Ajustes guardados y sincronizados con el motor.".to_string(),
                    Instant::now() + Duration::from_secs(4),
                ));
            }
            if state.settings_dirty
                && glass_action_button(
                    ui,
                    theme,
                    Some(IconKind::Retry),
                    theme.muted(),
                    "Descartar",
                    32.0,
                )
                .clicked()
            {
                state.settings_dirty = false;
            }
        });
    });
}

// ---------------------------------------------------------------------------
// 6. Léeme
// ---------------------------------------------------------------------------
fn render_readme_view(ui: &mut egui::Ui, theme: Theme) {
    section_header(
        ui,
        theme,
        "Guía rápida (Léeme)",
        "Todo lo que necesitas saber para aprovechar Torrent+ nativo sin Chromium ni consumo excesivo de RAM.",
    );

    let sections = [
        (
            "1. Cliente nativo en Rust + aria2",
            "Esta versión funciona directamente sobre binarios nativos de Windows sin Electron ni Chromium (~95 MB frente a >400 MB), manteniendo DHT, PEX, LSD, uTP y trackers UDP/HTTPS a velocidad Gigabit.",
        ),
        (
            "2. Organización limpia en carpetas dedicadas",
            "Cada descarga nueva se guarda en Torrent+PLUS-Descargas. Los torrents de un solo archivo crean automáticamente su propia subcarpeta para evitar archivos sueltos mezclados.",
        ),
        (
            "3. Inspector de Archivos, Piezas y Peers",
            "Selecciona cualquier descarga en la lista superior y usa la pestaña Archivos (abierta por defecto) para previsualizar imágenes en la app, abrir videos en tu reproductor o abrir la carpeta con un clic. En Info puedes ver el mapa real de 180 segmentos de piezas.",
        ),
        (
            "4. Atajos de teclado",
            "Ctrl + O abre un archivo .torrent, Ctrl + U abre la ventana para pegar enlace Magnet o InfoHash, y Ctrl + N te lleva directo al creador de .torrent. También puedes arrastrar y soltar varios archivos .torrent sobre toda la ventana.",
        ),
        (
            "5. Protección contra ejecutables y antivirus",
            "Por seguridad, Torrent+ bloquea la ejecución directa de archivos .exe, .msi, .bat, .ps1 y scripts desde la pestaña Archivos (usa 'Mostrar en carpeta'). Consulta LEEME-NORTON.txt si tu antivirus solicita exclusión para la carpeta de Torrent+.",
        ),
    ];

    for (title, body) in sections {
        card_frame(ui, theme, |ui| {
            ui.label(
                RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(theme.accent()),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(body).size(12.5).color(theme.secondary()));
        });
        ui.add_space(8.0);
    }
}

// ---------------------------------------------------------------------------
// 7. Versión
// ---------------------------------------------------------------------------
fn render_version_view(ui: &mut egui::Ui, theme: Theme, state: &mut UiState) {
    let license = detect_license(&paths::license_dir());
    let channel_label = match license.tier {
        LicenseTier::Dev => "Modo Desarrollador / Canal Beta",
        LicenseTier::Beta => "Canal Beta",
        LicenseTier::Stable => "Edición Nativa Estándar",
    };

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(format!("{APP_NAME} · {APP_VERSION}"))
                    .size(20.0)
                    .strong()
                    .color(theme.text()),
            );
            ui.label(
                RichText::new(format!(
                    "Motor: aria2 nativo · Interfaz: egui/eframe Rust · Canal activo: {channel_label}"
                ))
                .size(12.5)
                .color(theme.secondary()),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if green_cta_button(ui, theme, IconKind::Update, "Buscar actualizaciones", 32.0).clicked() {
                state.show_updater_modal = true;
            }
        });
    });

    ui.add_space(14.0);

    for rel in VERSION_HISTORY {
        card_frame(ui, theme, |ui| {
            ui.horizontal(|ui| {
                badge_pill(
                    ui,
                    rel.version,
                    theme.pill_bg(),
                    theme.accent(),
                    theme.border(),
                    true,
                );
                ui.label(
                    RichText::new(rel.title)
                        .size(13.5)
                        .strong()
                        .color(theme.text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(rel.date).size(11.0).color(theme.muted()));
                });
            });
            ui.add_space(6.0);
            for bullet in rel.changes {
                ui.label(
                    RichText::new(format!("• {bullet}"))
                        .size(12.0)
                        .color(theme.secondary()),
                );
            }
        });
        ui.add_space(8.0);
    }
}
