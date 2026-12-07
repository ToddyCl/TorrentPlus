use std::cmp::Ordering;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};

use crate::engine::{
    DesktopStateSnapshot, EngineCommand, EngineHandle, TorrentItem, TorrentStatus,
    normalize_es_text,
};

use super::constants::HIGH_SPEED_TEST_TORRENTS;
use super::format;
use super::icons::{IconKind, draw_icon};
use super::opener;
use super::sidebar::matches_filter;
use super::state::{SortKey, UiState};
use super::theme::{BackdropTextures, Theme};
use super::widgets::{
    badge_pill, glass_action_button, green_cta_button, icon_text_button, search_input,
    show_glass_pane, status_badge,
};

pub struct TorrentsPanelActions {
    pub open_add_modal: bool,
}

pub fn render_torrents_panel(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) -> TorrentsPanelActions {
    let mut actions = TorrentsPanelActions {
        open_add_modal: false,
    };

    let q = normalize_es_text(&state.queue_search);
    let mut filtered: Vec<TorrentItem> = snapshot
        .torrents
        .iter()
        .filter(|t| matches_filter(t, state.filter))
        .filter(|t| {
            q.is_empty()
                || normalize_es_text(&t.name).contains(&q)
                || t.info_hash.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    if state.sort_key != SortKey::Queue || !state.sort_asc {
        let asc = state.sort_asc;
        filtered.sort_by(|a, b| {
            let ord = match state.sort_key {
                SortKey::Queue => a.queue_order.cmp(&b.queue_order),
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::Length => a.length.cmp(&b.length),
                SortKey::Progress => a
                    .progress
                    .partial_cmp(&b.progress)
                    .unwrap_or(Ordering::Equal),
                SortKey::DownloadSpeed => a.download_speed.cmp(&b.download_speed),
                SortKey::UploadSpeed => a.upload_speed.cmp(&b.upload_speed),
                SortKey::TimeRemaining => {
                    let av = if a.time_remaining < 0 {
                        i64::MAX
                    } else {
                        a.time_remaining
                    };
                    let bv = if b.time_remaining < 0 {
                        i64::MAX
                    } else {
                        b.time_remaining
                    };
                    av.cmp(&bv)
                }
                SortKey::NumPeers => a.num_peers.cmp(&b.num_peers),
            };
            if asc { ord } else { ord.reverse() }
        });
    }

    show_glass_pane(ui, viewport, textures, theme, 16, Margin::same(0), |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(ui.available_height());

        // Top Bar of Queue Pane
        egui::Frame::NONE
            .fill(theme.pane_subtle())
            .corner_radius(CornerRadius {
                nw: 16,
                ne: 16,
                sw: 0,
                se: 0,
            })
            .inner_margin(Margin::symmetric(16, 10))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(state.filter.title())
                            .size(17.0)
                            .strong()
                            .color(theme.text()),
                    );
                    let count_text = if filtered.len() != snapshot.torrents.len() {
                        format!("{} / {}", filtered.len(), snapshot.torrents.len())
                    } else {
                        filtered.len().to_string()
                    };
                    badge_pill(
                        ui,
                        &count_text,
                        theme.pill_bg(),
                        theme.secondary(),
                        Color32::TRANSPARENT,
                        true,
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        search_input(
                            ui,
                            theme,
                            &mut state.queue_search,
                            "Filtrar cola por nombre o hash...",
                            250.0,
                        );
                    });
                });
            });
        ui.painter().hline(
            ui.max_rect().x_range(),
            ui.cursor().top(),
            Stroke::new(1.0, theme.border()),
        );

        if !snapshot.engine_ready {
            if let Some(err) = &snapshot.engine_error {
                egui::Frame::NONE
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        egui::Frame::NONE
                            .fill(Color32::from_rgba_unmultiplied(224, 82, 99, 32))
                            .stroke(Stroke::new(1.0, theme.error_red()))
                            .corner_radius(12)
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 165.0).max(200.0));
                                        ui.label(
                                            RichText::new("Motor de descargas (aria2) no disponible")
                                                .size(13.0)
                                                .strong()
                                                .color(theme.error_red()),
                                        );
                                        ui.label(
                                            RichText::new(err)
                                                .monospace()
                                                .size(11.0)
                                                .color(theme.text()),
                                        );
                                        ui.label(
                                            RichText::new("Ejecuta Torrent+.exe desde su carpeta completa con resources\\aria2c.exe (extrae release\\Torrent+-portable.zip; Torrent+-Norton-FalsoPositivo.zip solo contiene el .exe para reportar a Norton).")
                                                .size(11.5)
                                                .color(theme.secondary()),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if glass_action_button(
                                                ui,
                                                theme,
                                                Some(IconKind::Refresh),
                                                theme.error_red(),
                                                "Reintentar motor",
                                                30.0,
                                            )
                                            .clicked()
                                            {
                                                engine.send(EngineCommand::RetryEngine);
                                            }
                                        },
                                    );
                                });
                            });
                    });
            }
        }

        let total_count = snapshot.torrents.len();
        if total_count == 0 {
            let existing_hashes: Vec<String> = snapshot
                .torrents
                .iter()
                .map(|t| t.info_hash.to_lowercase())
                .collect();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let avail_h = ui.available_height();
                    let top_pad = ((avail_h - 245.0) * 0.45).max(20.0);
                    ui.add_space(top_pad);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("No hay descargas en la cola")
                                .size(18.0)
                                .strong()
                                .color(theme.text()),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Arrastra un archivo .torrent sobre la ventana o añade una descarga con los botones superiores.",
                            )
                            .size(13.0)
                            .color(theme.secondary()),
                        );
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            let row_w = 290.0;
                            ui.add_space(((ui.available_width() - row_w) * 0.5).max(0.0));
                            if green_cta_button(ui, theme, IconKind::Plus, "Abrir .torrent", 34.0)
                                .clicked()
                            {
                                if let Some(paths) = super::opener::file_dialog()
                                    .add_filter("Archivos Torrent", &["torrent"])
                                    .pick_files()
                                {
                                    for path in paths {
                                        engine.send(EngineCommand::AddTorrentFile(path));
                                    }
                                }
                            }
                            if glass_action_button(
                                ui,
                                theme,
                                Some(IconKind::Link),
                                theme.accent(),
                                "Pegar Magnet o URL",
                                34.0,
                            )
                            .clicked()
                            {
                                actions.open_add_modal = true;
                            }
                        });

                        ui.add_space(22.0);
                        let box_w = ui.available_width().min(560.0);
                        ui.allocate_ui(Vec2::new(box_w, 120.0), |ui| {
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                ui.cursor().top(),
                                Stroke::new(1.0, theme.border()),
                            );
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                let (z_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                                draw_icon(ui.painter(), z_rect.center(), 13.0, IconKind::Zap, theme.coral());
                                ui.label(
                                    RichText::new("Pruebas rápidas de velocidad (distribuciones gratuitas)")
                                        .size(12.0)
                                        .strong()
                                        .color(theme.secondary()),
                                );
                            });
                            ui.add_space(8.0);
                            ui.horizontal_wrapped(|ui| {
                                for preset in HIGH_SPEED_TEST_TORRENTS {
                                    let added = existing_hashes.iter().any(|h| h == preset.info_hash);
                                    let label = if added {
                                        format!("{} (en cola) · {}", preset.label, preset.size_label)
                                    } else {
                                        format!("{} · {}", preset.label, preset.size_label)
                                    };
                                    if glass_action_button(ui, theme, None, theme.text(), &label, 28.0)
                                        .clicked()
                                        && !added
                                    {
                                        engine.send(EngineCommand::Add(preset.magnet_uri.to_string()));
                                    }
                                }
                            });
                        });
                    });
                });
            return;
        }

        if filtered.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.35).max(24.0));
                ui.label(
                    RichText::new("Ninguna descarga coincide con este filtro")
                        .size(14.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.add_space(10.0);
                if glass_action_button(
                    ui,
                    theme,
                    None,
                    theme.text(),
                    "Mostrar todas las descargas",
                    30.0,
                )
                .clicked()
                {
                    state.queue_search.clear();
                    state.filter = super::state::Filter::All;
                }
            });
            return;
        }

        // Sort bar + aligned right columns header
        egui::Frame::NONE
            .inner_margin(Margin::symmetric(14, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new("Ordenar:").size(11.0).color(theme.muted()));
                    let sort_items = [
                        (SortKey::Queue, "Cola"),
                        (SortKey::Name, "Nombre"),
                        (SortKey::Length, "Tamaño"),
                        (SortKey::Progress, "Progreso"),
                        (SortKey::DownloadSpeed, "Bajada"),
                        (SortKey::UploadSpeed, "Subida"),
                        (SortKey::TimeRemaining, "ETA"),
                        (SortKey::NumPeers, "Peers"),
                    ];
                    for (key, label) in sort_items {
                        let is_sorted = state.sort_key == key;
                        let text = if is_sorted {
                            format!("{label} {}", if state.sort_asc { "▲" } else { "▼" })
                        } else {
                            label.to_string()
                        };
                        let resp = icon_text_button(
                            ui,
                            theme,
                            None,
                            Color32::WHITE,
                            &text,
                            if is_sorted {
                                theme.nav_active()
                            } else {
                                Color32::TRANSPARENT
                            },
                            if is_sorted {
                                theme.nav_active()
                            } else {
                                theme.row_hover()
                            },
                            if is_sorted {
                                Color32::WHITE
                            } else {
                                theme.secondary()
                            },
                            Color32::TRANSPARENT,
                            22.0,
                        );
                        if resp.clicked() {
                            if is_sorted {
                                state.sort_asc = !state.sort_asc;
                            } else {
                                state.sort_key = key;
                                state.sort_asc = matches!(key, SortKey::Queue | SortKey::Name);
                            }
                        }
                    }
                });
            });
        ui.painter().hline(
            ui.max_rect().x_range(),
            ui.cursor().top(),
            Stroke::new(1.0, theme.border()),
        );

        // Scrollable Queue Row Cards
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Frame::NONE
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for item in &filtered {
                            render_torrent_row(
                                ui,
                                theme,
                                engine,
                                state,
                                item,
                                &snapshot.settings.download_dir,
                            );
                        }
                    });
            });
    });

    actions
}

fn render_torrent_row(
    ui: &mut egui::Ui,
    theme: Theme,
    engine: &EngineHandle,
    state: &mut UiState,
    item: &TorrentItem,
    download_dir: &str,
) {
    let selected = state.selected_id.as_deref() == Some(item.id.as_str());
    let bg = if selected {
        theme.row_selected()
    } else {
        theme.pane_subtle()
    };
    let border = if selected {
        theme.coral_border()
    } else {
        theme.border()
    };

    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                // Right action buttons width budget
                let can_pause = matches!(
                    item.status,
                    TorrentStatus::Downloading
                        | TorrentStatus::Metadata
                        | TorrentStatus::Seeding
                        | TorrentStatus::Queued
                );
                let can_resume_or_retry =
                    matches!(item.status, TorrentStatus::Paused | TorrentStatus::Error);
                let metrics_w = 374.0;
                let actions_w = if item.status == TorrentStatus::Queued {
                    212.0
                } else {
                    154.0
                };
                let left_w = (ui.available_width() - metrics_w - actions_w - 20.0).max(160.0);

                // Left Info + Progress Bar (clickable selection area)
                let left_resp = ui
                    .allocate_ui_with_layout(
                        Vec2::new(left_w, 38.0),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.set_max_width(left_w);
                                let name_limit = left_w - 110.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&item.name)
                                            .size(12.5)
                                            .strong()
                                            .color(theme.text()),
                                    )
                                    .truncate(),
                                );
                                let _ = name_limit;
                                status_badge(ui, theme, item.status);
                            });

                            if item.status == TorrentStatus::Error {
                                if let Some(err) = &item.error_message {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(err).size(11.0).color(theme.coral()),
                                        )
                                        .truncate(),
                                    );
                                }
                            }

                            ui.horizontal(|ui| {
                                let pct = (item.progress * 100.0).clamp(0.0, 100.0);
                                let bar_w = (left_w - 52.0).max(60.0);
                                let (bar_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(bar_w, 6.0), Sense::hover());
                                ui.painter().rect_filled(bar_rect, 3.0, theme.bar_bg());
                                let fill_w = bar_rect.width() * (pct as f32 / 100.0);
                                if fill_w > 0.5 {
                                    let bar_col = if item.status == TorrentStatus::Error {
                                        theme.error_red()
                                    } else if item.done
                                        || matches!(
                                            item.status,
                                            TorrentStatus::Seeding | TorrentStatus::Completed
                                        )
                                    {
                                        theme.bar_seeding()
                                    } else if matches!(
                                        item.status,
                                        TorrentStatus::Paused | TorrentStatus::Queued
                                    ) {
                                        theme.amber_ink()
                                    } else {
                                        theme.bar_downloading()
                                    };
                                    ui.painter().rect_filled(
                                        Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, 6.0)),
                                        3.0,
                                        bar_col,
                                    );
                                }
                                ui.label(
                                    RichText::new(format!("{pct:.1}%"))
                                        .monospace()
                                        .size(11.0)
                                        .strong()
                                        .color(theme.text()),
                                );
                            });
                        },
                    )
                    .response
                    .interact(Sense::click());

                if left_resp.clicked() {
                    state.selected_id = Some(item.id.clone());
                }

                // Right-aligned fixed tabular metrics
                let metrics_resp = ui
                    .allocate_ui_with_layout(
                        Vec2::new(metrics_w, 34.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let size_str = if item.length > 0 {
                                format::bytes(item.length)
                            } else {
                                "--".to_string()
                            };
                            let dl_str = if item.download_speed > 0 {
                                format!("↓ {}", format::speed(item.download_speed))
                            } else {
                                "↓ 0 KB/s".to_string()
                            };
                            let ul_str = if item.upload_speed > 0 {
                                format!("↑ {}", format::speed(item.upload_speed))
                            } else {
                                "↑ 0 KB/s".to_string()
                            };
                            let eta_str = if item.done {
                                "Listo".to_string()
                            } else if item.status == TorrentStatus::Queued {
                                "En cola".to_string()
                            } else {
                                format::eta(item.time_remaining)
                            };
                            let peers_str = format!("{} peers", item.num_peers);

                            draw_right_metric(ui, 62.0, &size_str, theme.secondary());
                            draw_right_metric(ui, 82.0, &dl_str, theme.green_ink());
                            draw_right_metric(ui, 76.0, &ul_str, theme.accent());
                            draw_right_metric(ui, 56.0, &eta_str, theme.secondary());
                            draw_right_metric(ui, 56.0, &peers_str, theme.muted());
                        },
                    )
                    .response
                    .interact(Sense::click());
                if metrics_resp.clicked() {
                    state.selected_id = Some(item.id.clone());
                }

                // Inline Per-Row Actions
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Trash),
                        theme.secondary(),
                        "",
                        26.0,
                    )
                    .on_hover_text("Eliminar de la lista o disco")
                    .clicked()
                    {
                        state.remove_target = Some((item.id.clone(), item.name.clone()));
                    }

                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Folder),
                        theme.folder_gold(),
                        "",
                        26.0,
                    )
                    .on_hover_text("Abrir carpeta en el Explorador")
                    .clicked()
                    {
                        let folder = if item.save_path.is_empty() {
                            download_dir
                        } else {
                            &item.save_path
                        };
                        opener::open_folder(folder);
                    }

                    if can_pause {
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Pause),
                            theme.amber_ink(),
                            "Pausar",
                            26.0,
                        )
                        .clicked()
                        {
                            engine.send(EngineCommand::Pause(item.id.clone()));
                        }
                    } else if can_resume_or_retry {
                        let is_err = item.status == TorrentStatus::Error;
                        if glass_action_button(
                            ui,
                            theme,
                            Some(if is_err {
                                IconKind::Retry
                            } else {
                                IconKind::Play
                            }),
                            if is_err {
                                theme.coral()
                            } else {
                                theme.green_ink()
                            },
                            if is_err { "Reintentar" } else { "Reanudar" },
                            26.0,
                        )
                        .clicked()
                        {
                            engine.send(EngineCommand::Resume(item.id.clone()));
                        }
                    }

                    if item.status == TorrentStatus::Queued {
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::ChevronDown),
                            theme.secondary(),
                            "",
                            26.0,
                        )
                        .on_hover_text("Bajar en cola")
                        .clicked()
                        {
                            engine.send(EngineCommand::MoveQueue(item.id.clone(), 1));
                        }
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::ChevronUp),
                            theme.secondary(),
                            "",
                            26.0,
                        )
                        .on_hover_text("Subir en cola")
                        .clicked()
                        {
                            engine.send(EngineCommand::MoveQueue(item.id.clone(), -1));
                        }
                    }
                });
            });
        });
}

fn draw_right_metric(ui: &mut egui::Ui, width: f32, text: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.right(), rect.center().y),
        Align2::RIGHT_CENTER,
        text,
        egui::FontId::monospace(11.0),
        color,
    );
}
