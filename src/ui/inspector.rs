use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, CornerRadius, Margin, Rect, RichText, Sense, Stroke, Vec2};

use crate::engine::{
    DesktopStateSnapshot, EngineCommand, EngineHandle, TorrentItem, TorrentStatus,
    is_previewable_image, is_risky_executable,
};

use super::format;
use super::icons::IconKind;
use super::opener;
use super::state::{DetailTab, Section, UiState};
use super::theme::{BackdropTextures, Theme};
use super::widgets::{
    badge_pill, dual_speed_sparkline, glass_action_button, icon_text_button, piece_visual_bars,
    show_glass_pane, status_badge,
};

pub fn render_inspector(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
    selected: Option<&TorrentItem>,
) {
    show_glass_pane(ui, viewport, textures, theme, 16, Margin::same(0), |ui| {
        let total_h = ui.available_height();
        ui.set_width(ui.available_width());
        ui.set_height(total_h);
        ui.spacing_mut().item_spacing.y = 0.0;

        let is_collapsed = state.inspector_collapsed || selected.is_none();
        let header_radius = CornerRadius {
            nw: 16,
            ne: 16,
            sw: if is_collapsed { 16 } else { 0 },
            se: if is_collapsed { 16 } else { 0 },
        };

        // Persistent Header Strip with matching rounded corners
        let header_resp = egui::Frame::NONE
            .fill(theme.pane_subtle())
            .corner_radius(header_radius)
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Segmented detail tabs (Archivos FIRST & default!)
                    let files_count = selected.map(|t| t.files.len()).unwrap_or(0);
                    let peers_count = selected.map(|t| t.peers.len()).unwrap_or(0);
                    let trackers_count = selected.map(|t| t.announce.len()).unwrap_or(0);

                    egui::Frame::NONE
                        .fill(theme.input_bg())
                        .stroke(Stroke::new(1.0, theme.border()))
                        .corner_radius(10)
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                tab_pill(
                                    ui,
                                    theme,
                                    state.detail_tab == DetailTab::Files,
                                    IconKind::Folder,
                                    "Archivos",
                                    (files_count > 0).then_some(files_count),
                                )
                                .clicked()
                                .then(|| {
                                    state.detail_tab = DetailTab::Files;
                                    state.inspector_collapsed = false;
                                });

                                tab_pill(
                                    ui,
                                    theme,
                                    state.detail_tab == DetailTab::Info,
                                    IconKind::Info,
                                    "Info",
                                    None,
                                )
                                .clicked()
                                .then(|| {
                                    state.detail_tab = DetailTab::Info;
                                    state.inspector_collapsed = false;
                                });

                                tab_pill(
                                    ui,
                                    theme,
                                    state.detail_tab == DetailTab::Peers,
                                    IconKind::Users,
                                    "Peers",
                                    (peers_count > 0).then_some(peers_count),
                                )
                                .clicked()
                                .then(|| {
                                    state.detail_tab = DetailTab::Peers;
                                    state.inspector_collapsed = false;
                                });

                                tab_pill(
                                    ui,
                                    theme,
                                    state.detail_tab == DetailTab::Trackers,
                                    IconKind::Radio,
                                    "Trackers",
                                    (trackers_count > 0).then_some(trackers_count),
                                )
                                .clicked()
                                .then(|| {
                                    state.detail_tab = DetailTab::Trackers;
                                    state.inspector_collapsed = false;
                                });

                                tab_pill(
                                    ui,
                                    theme,
                                    state.detail_tab == DetailTab::Speed,
                                    IconKind::Activity,
                                    "Velocidad",
                                    None,
                                )
                                .clicked()
                                .then(|| {
                                    state.detail_tab = DetailTab::Speed;
                                    state.inspector_collapsed = false;
                                });
                            });
                        });

                    // Reserve right-side action width before drawing middle title
                    let right_reserve = if selected.is_some() { 256.0 } else { 36.0 };
                    let title_w = (ui.available_width() - right_reserve).max(0.0);
                    if title_w > 50.0 {
                        ui.allocate_ui_with_layout(
                            Vec2::new(title_w, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if let Some(t) = selected {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&t.name).size(12.0).strong().color(theme.text()),
                                        )
                                        .truncate(),
                                    );
                                } else {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new("Selecciona una descarga para inspeccionar archivos, piezas y peers")
                                                .size(11.5)
                                                .color(theme.muted()),
                                        )
                                        .truncate(),
                                    );
                                }
                            },
                        );
                    }

                    // Right side actions + collapse toggle
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;

                        let collapse_icon = if state.inspector_collapsed {
                            IconKind::ChevronUp
                        } else {
                            IconKind::ChevronDown
                        };
                        if glass_action_button(ui, theme, Some(collapse_icon), theme.secondary(), "", 26.0)
                            .on_hover_text(if state.inspector_collapsed {
                                "Expandir panel de detalle"
                            } else {
                                "Contraer panel de detalle"
                            })
                            .clicked()
                        {
                            state.inspector_collapsed = !state.inspector_collapsed;
                        }

                        if let Some(t) = selected {
                            let is_copied = state
                                .copied_until
                                .map(|until| Instant::now() < until)
                                .unwrap_or(false);
                            let magnet_lbl = if is_copied { "¡Copiado!" } else { "Copiar Magnet" };
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Copy),
                                if is_copied { theme.green_ink() } else { theme.accent() },
                                magnet_lbl,
                                26.0,
                            )
                            .clicked()
                            && !t.magnet_uri.is_empty()
                            {
                                ui.ctx().copy_text(t.magnet_uri.clone());
                                state.copied_until = Some(Instant::now() + Duration::from_secs(2));
                            }

                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Refresh),
                                theme.green_ink(),
                                "Re-anunciar",
                                26.0,
                            )
                            .on_hover_text("Forzar re-anuncio DHT / trackers")
                            .clicked()
                            {
                                engine.send(EngineCommand::Reannounce(t.id.clone()));
                            }
                        }
                    });
                });
            });

        if is_collapsed {
            return;
        }

        ui.painter().hline(
            ui.max_rect().x_range(),
            header_resp.response.rect.bottom(),
            Stroke::new(1.0, theme.border()),
        );

        let Some(torrent) = selected else {
            return;
        };

        let body_h = (total_h - header_resp.response.rect.height()).max(40.0);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), body_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_height(body_h);
                ui.spacing_mut().item_spacing.y = 4.0;
                egui::Frame::NONE
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        let inner_h = (body_h - 20.0).max(20.0);
                        ui.set_height(inner_h);
                        egui::ScrollArea::vertical()
                            .id_salt("inspector-body")
                            .max_height(inner_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| match state.detail_tab {
                                DetailTab::Files => render_files_tab(
                                    ui,
                                    theme,
                                    state,
                                    torrent,
                                    &snapshot.settings.download_dir,
                                ),
                                DetailTab::Info => render_info_tab(ui, theme, state, torrent),
                                DetailTab::Peers => render_peers_tab(ui, theme, torrent),
                                DetailTab::Trackers => {
                                    render_trackers_tab(ui, theme, snapshot, state, torrent)
                                }
                                DetailTab::Speed => render_speed_tab(ui, theme, snapshot, torrent),
                            });
                    });
            },
        );
    });
}

fn tab_pill(
    ui: &mut egui::Ui,
    theme: Theme,
    active: bool,
    icon: IconKind,
    label: &str,
    count: Option<usize>,
) -> egui::Response {
    let text = match count {
        Some(n) => format!("{label} ({n})"),
        None => label.to_string(),
    };
    let (bg, hover, fg, icon_col, border) = if active {
        (
            theme.nav_active(),
            theme.nav_active(),
            Color32::WHITE,
            Color32::WHITE,
            theme.accent(),
        )
    } else {
        (
            Color32::TRANSPARENT,
            theme.row_hover(),
            theme.secondary(),
            theme.muted(),
            Color32::TRANSPARENT,
        )
    };
    icon_text_button(
        ui,
        theme,
        Some(icon),
        icon_col,
        &text,
        bg,
        hover,
        fg,
        border,
        24.0,
    )
}

fn render_files_tab(
    ui: &mut egui::Ui,
    theme: Theme,
    state: &mut UiState,
    torrent: &TorrentItem,
    download_dir: &str,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} archivos en carpeta de destino · {} total",
                torrent.files.len(),
                format::bytes(torrent.length)
            ))
            .size(12.0)
            .color(theme.secondary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glass_action_button(
                ui,
                theme,
                Some(IconKind::Folder),
                theme.folder_gold(),
                "Abrir carpeta raíz",
                25.0,
            )
            .clicked()
            {
                let folder = if torrent.save_path.is_empty() {
                    download_dir
                } else {
                    &torrent.save_path
                };
                opener::open_folder(folder);
            }
        });
    });
    ui.add_space(6.0);

    if torrent.files.is_empty() {
        let msg = if torrent.status == TorrentStatus::Metadata {
            "Descargando metadatos del torrent para listar sus archivos..."
        } else {
            "Sin archivos listados todavía en este torrent."
        };
        ui.label(RichText::new(msg).size(12.5).color(theme.muted()));
        return;
    }

    for (idx, file) in torrent.files.iter().enumerate() {
        let row_bg = if idx % 2 == 0 {
            theme.pane_subtle()
        } else {
            Color32::from_rgba_unmultiplied(
                theme.pane_subtle().r(),
                theme.pane_subtle().g(),
                theme.pane_subtle().b(),
                110,
            )
        };
        egui::Frame::NONE
            .fill(row_bg)
            .stroke(Stroke::new(1.0, theme.border_subtle()))
            .corner_radius(9)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    ui.label(
                        RichText::new(format!("#{:02}", idx + 1))
                            .monospace()
                            .size(11.0)
                            .color(theme.muted()),
                    );

                    // Filename + progress
                    let name_w = (ui.available_width() - 368.0).max(110.0);
                    ui.allocate_ui(Vec2::new(name_w, 20.0), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(if file.path.is_empty() { &file.name } else { &file.path })
                                    .size(12.0)
                                    .color(theme.text()),
                            )
                            .truncate(),
                        );
                    });

                    // Compact bar + %
                    let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(72.0, 6.0), Sense::hover());
                    ui.painter().rect_filled(bar_rect, 3.0, theme.bar_bg());
                    let fw = bar_rect.width() * (file.progress as f32).clamp(0.0, 1.0);
                    if fw > 0.5 {
                        ui.painter().rect_filled(
                            Rect::from_min_size(bar_rect.min, Vec2::new(fw, bar_rect.height())),
                            3.0,
                            if file.verified_ready { theme.green_live() } else { theme.accent() },
                        );
                    }
                    ui.label(
                        RichText::new(format!("{:>5.1}%", file.progress * 100.0))
                            .monospace()
                            .size(11.0)
                            .color(if file.verified_ready { theme.green_ink() } else { theme.secondary() }),
                    );
                    ui.label(
                        RichText::new(format::bytes(file.length))
                            .monospace()
                            .size(11.0)
                            .color(theme.muted()),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let base_save = if torrent.save_path.is_empty() {
                            download_dir
                        } else {
                            &torrent.save_path
                        };
                        let target_path = if file.full_path.is_empty() {
                            Path::new(base_save).join(&file.name)
                        } else {
                            Path::new(&file.full_path).to_path_buf()
                        };
                        let full_str = target_path.to_string_lossy().to_string();

                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Folder),
                            theme.folder_gold(),
                            "",
                            24.0,
                        )
                        .on_hover_text("Mostrar en carpeta")
                        .clicked()
                        {
                            let folder = target_path
                                .parent()
                                .filter(|p| p.exists())
                                .map(|p| p.to_path_buf())
                                .unwrap_or_else(|| Path::new(base_save).to_path_buf());
                            opener::open_folder(folder);
                        }

                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Play),
                            theme.green_ink(),
                            "Abrir",
                            24.0,
                        )
                        .clicked()
                        {
                            if !target_path.exists() {
                                state.notice = Some((
                                    true,
                                    "Archivo aún no descargado completamente en disco.".to_string(),
                                    Instant::now() + Duration::from_secs(4),
                                ));
                            } else if is_risky_executable(&full_str) {
                                state.notice = Some((
                                    true,
                                    "Por seguridad, Torrent+ no ejecuta archivos descargados. Usá 'Mostrar en carpeta'.".to_string(),
                                    Instant::now() + Duration::from_secs(5),
                                ));
                            } else {
                                opener::open_path(&target_path);
                            }
                        }

                        if is_previewable_image(&full_str)
                            && glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Eye),
                                theme.accent(),
                                "Ver",
                                24.0,
                            )
                            .clicked()
                        {
                            if target_path.exists() {
                                state.image_preview = Some((full_str, None, None));
                            } else {
                                state.notice = Some((
                                    true,
                                    "La imagen aún no está disponible en disco.".to_string(),
                                    Instant::now() + Duration::from_secs(4),
                                ));
                            }
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }
}

fn render_info_tab(ui: &mut egui::Ui, theme: Theme, state: &mut UiState, torrent: &TorrentItem) {
    piece_visual_bars(ui, theme, torrent, false);
    ui.add_space(7.0);

    ui.columns(3, |cols| {
        info_card(&mut cols[0], theme, "Transferencia", |ui| {
            kv_row(
                ui,
                theme,
                "Descargado",
                &format!(
                    "{} / {}",
                    format::bytes(torrent.downloaded),
                    format::bytes(torrent.length)
                ),
            );
            kv_row(ui, theme, "Subido", &format::bytes(torrent.uploaded));
            kv_row(
                ui,
                theme,
                "Velocidad ↓ / ↑",
                &format!(
                    "{} / {}",
                    format::speed(torrent.download_speed),
                    format::speed(torrent.upload_speed)
                ),
            );
            kv_row(
                ui,
                theme,
                "Desperdiciado",
                &format::bytes(torrent.wasted_bytes),
            );
            kv_row(
                ui,
                theme,
                "Tiempo activo",
                &format::duration(torrent.elapsed_ms),
            );
        });

        info_card(&mut cols[1], theme, "Enjambre y Piezas", |ui| {
            kv_row(
                ui,
                theme,
                "Piezas",
                &format!(
                    "{} / {} ({})",
                    torrent.completed_pieces,
                    torrent.total_pieces,
                    format::bytes(torrent.piece_length)
                ),
            );
            kv_row(ui, theme, "Ratio", &format!("{:.2}", torrent.ratio));
            kv_row(
                ui,
                theme,
                "Peers / Seeds",
                &format!("{} peers · {} seeds", torrent.num_peers, torrent.num_seeds),
            );
            kv_row(
                ui,
                theme,
                "Disponibilidad",
                &format!("{:.3}", torrent.availability),
            );
            kv_row(ui, theme, "Fallos Hash", &torrent.hash_fails.to_string());
        });

        info_card(&mut cols[2], theme, "Identidad", |ui| {
            kv_row(ui, theme, "Cola", &format!("#{}", torrent.queue_order + 1));
            kv_row(
                ui,
                theme,
                "Estado",
                if torrent.done {
                    "Listo en disco"
                } else {
                    "En proceso"
                },
            );
            ui.horizontal(|ui| {
                ui.label(RichText::new("Hash:").size(11.0).color(theme.muted()));
                let short_hash = if torrent.info_hash.len() > 14 {
                    format!("{}...", &torrent.info_hash[..14])
                } else {
                    torrent.info_hash.clone()
                };
                ui.label(
                    RichText::new(short_hash)
                        .monospace()
                        .size(11.0)
                        .color(theme.accent()),
                );
                if glass_action_button(ui, theme, Some(IconKind::Copy), theme.accent(), "", 20.0)
                    .on_hover_text("Copiar InfoHash completo")
                    .clicked()
                {
                    ui.ctx().copy_text(torrent.info_hash.clone());
                    state.notice = Some((
                        false,
                        "InfoHash copiado al portapapeles.".to_string(),
                        Instant::now() + Duration::from_secs(3),
                    ));
                }
            });
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Ruta: {}", torrent.save_path))
                        .size(11.0)
                        .color(theme.secondary()),
                )
                .truncate(),
            );
            if let Some(err) = &torrent.error_message {
                ui.label(RichText::new(err).size(11.0).color(theme.error_red()));
            }
        });
    });
}

fn info_card(ui: &mut egui::Ui, theme: Theme, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(theme.pane_subtle())
        .stroke(Stroke::new(1.0, theme.border_subtle()))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(title)
                    .size(11.5)
                    .strong()
                    .color(theme.accent()),
            );
            ui.add_space(2.0);
            add(ui);
        });
}

fn kv_row(ui: &mut egui::Ui, theme: Theme, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{k}:"))
                .size(11.0)
                .color(theme.muted()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(v).monospace().size(11.0).color(theme.text()));
        });
    });
}

fn render_peers_tab(ui: &mut egui::Ui, theme: Theme, torrent: &TorrentItem) {
    if torrent.peers.is_empty() {
        let msg = if matches!(
            torrent.status,
            TorrentStatus::Paused | TorrentStatus::Completed
        ) {
            "Sin conexiones peer activas para esta descarga."
        } else {
            "Buscando y negociando peers del swarm (DHT / PEX / Trackers)..."
        };
        ui.label(RichText::new(msg).size(12.5).color(theme.muted()));
        return;
    }

    egui::Frame::NONE
        .fill(theme.pane_subtle())
        .corner_radius(8)
        .inner_margin(Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.columns(6, |cols| {
                cols[0].label(
                    RichText::new("DIRECCIÓN")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
                cols[1].label(
                    RichText::new("TIPO")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
                cols[2].label(
                    RichText::new("PROGRESO")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
                cols[3].label(
                    RichText::new("BAJADA ↓")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
                cols[4].label(
                    RichText::new("SUBIDA ↑")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
                cols[5].label(
                    RichText::new("ESTADO")
                        .size(10.5)
                        .strong()
                        .color(theme.muted()),
                );
            });
        });
    ui.add_space(4.0);

    for peer in &torrent.peers {
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(
                theme.pane_subtle().r(),
                theme.pane_subtle().g(),
                theme.pane_subtle().b(),
                120,
            ))
            .stroke(Stroke::new(1.0, theme.border_subtle()))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.columns(6, |cols| {
                    cols[0].label(
                        RichText::new(&peer.address)
                            .monospace()
                            .size(11.0)
                            .color(theme.text()),
                    );
                    cols[1].label(RichText::new(&peer.kind).size(11.0).color(
                        if peer.kind.contains("Seed") {
                            theme.green_ink()
                        } else {
                            theme.secondary()
                        },
                    ));
                    cols[2].label(
                        RichText::new(format!("{:.1}%", peer.progress * 100.0))
                            .monospace()
                            .size(11.0)
                            .color(theme.secondary()),
                    );
                    cols[3].label(
                        RichText::new(format::speed(peer.download_speed))
                            .monospace()
                            .size(11.0)
                            .color(theme.green_ink()),
                    );
                    cols[4].label(
                        RichText::new(format::speed(peer.upload_speed))
                            .monospace()
                            .size(11.0)
                            .color(theme.accent()),
                    );
                    let flag = if !peer.peer_choking {
                        "Transfiriendo"
                    } else if !peer.am_choking {
                        "Enviando"
                    } else {
                        "Esperando"
                    };
                    cols[5].label(RichText::new(flag).size(11.0).color(theme.muted()));
                });
            });
        ui.add_space(3.0);
    }
}

fn render_trackers_tab(
    ui: &mut egui::Ui,
    theme: Theme,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
    torrent: &TorrentItem,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} trackers declarados en este torrent",
                torrent.announce.len()
            ))
            .size(12.0)
            .color(theme.secondary()),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if glass_action_button(
                ui,
                theme,
                Some(IconKind::Radio),
                theme.accent(),
                "Gestionar lista global de Trackers",
                25.0,
            )
            .clicked()
            {
                state.section = Section::Trackers;
            }
        });
    });
    ui.add_space(6.0);

    if torrent.announce.is_empty() {
        ui.label(
            RichText::new("Torrent manejado vía DHT / magnet sin lista announce explícita; se inyectan los trackers públicos habilitados.")
                .size(12.0)
                .color(theme.muted()),
        );
        return;
    }

    for url in &torrent.announce {
        let known = snapshot.trackers.iter().find(|t| &t.url == url);
        egui::Frame::NONE
            .fill(theme.pane_subtle())
            .stroke(Stroke::new(1.0, theme.border_subtle()))
            .corner_radius(8)
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(url)
                                .monospace()
                                .size(11.0)
                                .color(theme.text()),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(entry) = known {
                            let label = match entry.latency_ms {
                                Some(ms) => format!("{} ({ms} ms)", entry.status),
                                None => entry.status.clone(),
                            };
                            badge_pill(
                                ui,
                                &label,
                                theme.pill_bg(),
                                theme.secondary(),
                                theme.border(),
                                true,
                            );
                        } else {
                            status_badge(ui, theme, torrent.status);
                        }
                    });
                });
            });
        ui.add_space(3.0);
    }
}

fn render_speed_tab(
    ui: &mut egui::Ui,
    theme: Theme,
    snapshot: &DesktopStateSnapshot,
    torrent: &TorrentItem,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        badge_pill(
            ui,
            &format!("Bajada actual: {}", format::speed(torrent.download_speed)),
            theme.pill_bg(),
            theme.green_ink(),
            theme.border(),
            true,
        );
        badge_pill(
            ui,
            &format!(
                "Promedio ↓: {}",
                format::speed(torrent.avg_download_speed as u64)
            ),
            theme.pill_bg(),
            theme.secondary(),
            theme.border(),
            true,
        );
        badge_pill(
            ui,
            &format!("Subida actual: {}", format::speed(torrent.upload_speed)),
            theme.pill_bg(),
            theme.accent(),
            theme.border(),
            true,
        );
        badge_pill(
            ui,
            &format!(
                "Pico global: {}",
                format::speed(snapshot.metrics.peak_download_speed_bytes)
            ),
            theme.pill_bg(),
            theme.coral(),
            theme.border(),
            true,
        );
    });
    ui.add_space(8.0);
    dual_speed_sparkline(ui, theme, &snapshot.speed_history, 130.0);
}
