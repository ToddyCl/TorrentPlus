use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke, Vec2,
};

use crate::engine::{DesktopStateSnapshot, TorrentItem, TorrentStatus, normalize_es_text};

use super::constants::APP_VERSION;
use super::icons::{IconKind, draw_icon};
use super::state::{Filter, Section, UiState};
use super::theme::{BackdropTextures, Theme};
use super::widgets::{glass_action_button, search_input, show_glass_pane};

pub fn matches_filter(item: &TorrentItem, filter: Filter) -> bool {
    match filter {
        Filter::All => true,
        Filter::Downloading => matches!(
            item.status,
            TorrentStatus::Downloading | TorrentStatus::Metadata
        ),
        Filter::Queued => item.status == TorrentStatus::Queued,
        Filter::Completed => item.done || item.status == TorrentStatus::Completed,
        Filter::Seeding => item.status == TorrentStatus::Seeding,
        Filter::Active => {
            item.download_speed > 0
                || item.upload_speed > 0
                || matches!(
                    item.status,
                    TorrentStatus::Downloading | TorrentStatus::Metadata
                )
        }
        Filter::Paused => item.status == TorrentStatus::Paused,
    }
}

pub fn render_sidebar(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    snapshot: &DesktopStateSnapshot,
    state: &mut UiState,
) {
    show_glass_pane(ui, viewport, textures, theme, 16, Margin::same(0), |ui| {
        ui.set_width(ui.available_width());
        ui.set_height(ui.available_height());
        let pane = ui.max_rect();
        ui.set_clip_rect(pane.intersect(ui.clip_rect()));

        // Search box header + nav + footer with zero accidental double item_spacing
        let total_h = ui.available_height();
        ui.spacing_mut().item_spacing.y = 0.0;

        let search_resp = egui::Frame::NONE
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                search_input(
                    ui,
                    theme,
                    &mut state.sidebar_search,
                    "Buscar sección o función...",
                    ui.available_width(),
                );
            });
        ui.painter().hline(
            ui.max_rect().x_range(),
            search_resp.response.rect.bottom(),
            Stroke::new(1.0, theme.border()),
        );

        let query = normalize_es_text(&state.sidebar_search);
        let matches = |label: &str, keywords: &str| -> bool {
            query.is_empty()
                || normalize_es_text(label).contains(&query)
                || normalize_es_text(keywords).contains(&query)
        };

        let filter_specs = [
            (
                Filter::All,
                "Todos",
                "lista cola descargas",
                IconKind::Layers,
            ),
            (
                Filter::Downloading,
                "Descargando",
                "bajando activos",
                IconKind::Download,
            ),
            (
                Filter::Queued,
                "En cola",
                "espera pendientes orden",
                IconKind::Clock,
            ),
            (
                Filter::Completed,
                "Completados",
                "terminados listos",
                IconKind::CheckCircle,
            ),
            (
                Filter::Seeding,
                "Sembrando",
                "compartiendo subida seed",
                IconKind::UploadCloud,
            ),
            (
                Filter::Active,
                "Activos",
                "trafico peers",
                IconKind::Activity,
            ),
            (
                Filter::Paused,
                "Pausados",
                "detenidos",
                IconKind::PauseCircle,
            ),
        ];

        let enabled_trackers = snapshot.trackers.iter().filter(|t| t.enabled).count();
        let tool_specs = [
            (
                Section::Process,
                "Proceso en tiempo real",
                "piezas sha1 bitfield transferencia",
                IconKind::Cpu,
                None,
            ),
            (
                Section::Create,
                "Crear .torrent",
                "empaquetar magnet compartir",
                IconKind::FilePlus,
                None,
            ),
            (
                Section::Speedtest,
                "Test de Velocidad",
                "speedtest ping mbps internet",
                IconKind::Gauge,
                None,
            ),
            (
                Section::Trackers,
                "Trackers",
                "anuncios dht pex nodos",
                IconKind::Radio,
                Some(enabled_trackers.to_string()),
            ),
            (
                Section::Speed,
                "Velocidad Máxima",
                "limites puerto secuencial turbo conexiones",
                IconKind::Sliders,
                None,
            ),
            (
                Section::Readme,
                "Guía (Léeme)",
                "ayuda instrucciones atajos",
                IconKind::Book,
                None,
            ),
            (
                Section::Version,
                "Versión",
                "historial cambios novedades",
                IconKind::Tag,
                Some(APP_VERSION.to_string()),
            ),
        ];

        let visible_filters: Vec<_> = filter_specs
            .iter()
            .filter(|(_, label, kw, _)| matches(label, kw))
            .collect();
        let visible_tools: Vec<_> = tool_specs
            .iter()
            .filter(|(_, label, kw, _, _)| matches(label, kw))
            .collect();

        // Reserve exact 58px for footer so nav + footer always equal total_h cleanly
        let footer_h = 58.0;
        let nav_height = (total_h - search_resp.response.rect.height() - footer_h).max(100.0);
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), nav_height),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_height(nav_height);
                ui.spacing_mut().item_spacing.y = 4.0;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        egui::Frame::NONE
                            .inner_margin(Margin {
                                left: 10,
                                right: 12,
                                top: 10,
                                bottom: 10,
                            })
                            .show(ui, |ui| {
                                if visible_filters.is_empty() && visible_tools.is_empty() {
                                    egui::Frame::NONE
                                        .fill(theme.pane_subtle())
                                        .stroke(Stroke::new(1.0, theme.border()))
                                        .corner_radius(12)
                                        .inner_margin(Margin::same(14))
                                        .show(ui, |ui| {
                                            ui.vertical_centered(|ui| {
                                                ui.label(
                                                    RichText::new("Sin secciones coincidentes")
                                                        .size(11.5)
                                                        .color(theme.secondary()),
                                                );
                                                ui.add_space(6.0);
                                                if glass_action_button(
                                                    ui,
                                                    theme,
                                                    None,
                                                    theme.text(),
                                                    "Limpiar filtro",
                                                    26.0,
                                                )
                                                .clicked()
                                                {
                                                    state.sidebar_search.clear();
                                                }
                                            });
                                        });
                                    return;
                                }

                                if !visible_filters.is_empty() {
                                    ui.add_space(2.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Descargas")
                                                .size(12.0)
                                                .strong()
                                                .color(theme.text()),
                                        );
                                    });
                                    ui.add_space(4.0);
                                    for &&(filter, label, _, icon) in &visible_filters {
                                        let count = snapshot
                                            .torrents
                                            .iter()
                                            .filter(|item| matches_filter(item, filter))
                                            .count();
                                        let active = state.section == Section::Torrents
                                            && state.filter == filter;
                                        if sidebar_nav_pill(
                                            ui,
                                            theme,
                                            icon,
                                            if active {
                                                Color32::WHITE
                                            } else {
                                                theme.accent()
                                            },
                                            label,
                                            Some(&count.to_string()),
                                            active,
                                        )
                                        .clicked()
                                        {
                                            state.section = Section::Torrents;
                                            state.filter = filter;
                                        }
                                    }
                                }

                                if !visible_tools.is_empty() {
                                    ui.add_space(8.0);
                                    ui.painter().hline(
                                        ui.available_rect_before_wrap().x_range(),
                                        ui.cursor().top(),
                                        Stroke::new(1.0, theme.border()),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new("Herramientas")
                                                .size(12.0)
                                                .strong()
                                                .color(theme.text()),
                                        );
                                    });
                                    ui.add_space(4.0);

                                    for (sec, label, _, icon, badge) in &visible_tools {
                                        let active = state.section == *sec;
                                        let icon_col = if active {
                                            Color32::WHITE
                                        } else {
                                            theme.coral()
                                        };
                                        if sidebar_nav_pill(
                                            ui,
                                            theme,
                                            *icon,
                                            icon_col,
                                            label,
                                            badge.as_deref(),
                                            active,
                                        )
                                        .clicked()
                                        {
                                            state.section = *sec;
                                        }
                                    }
                                }
                            });
                    });
            },
        );

        // Compact Fixed-Height Footer aligned flush with window bottom padding
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), footer_h),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                ui.set_max_height(footer_h);
                let footer_rect = ui.max_rect();
                ui.painter().rect_filled(
                    footer_rect,
                    CornerRadius {
                        nw: 0,
                        ne: 0,
                        sw: 16,
                        se: 16,
                    },
                    theme.pane_subtle(),
                );
                ui.painter().hline(
                    footer_rect.x_range(),
                    footer_rect.top(),
                    Stroke::new(1.0, theme.border()),
                );
                egui::Frame::NONE
                    .inner_margin(Margin {
                        left: 14,
                        right: 16,
                        top: 9,
                        bottom: 9,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.horizontal(|ui| {
                            let has_err = !snapshot.engine_ready && snapshot.engine_error.is_some();
                            let dot_color = if snapshot.engine_ready {
                                theme.green_live()
                            } else if has_err {
                                theme.error_red()
                            } else {
                                theme.amber_ink()
                            };
                            let (dot_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                            ui.painter()
                                .circle_filled(dot_rect.center(), 4.0, dot_color);
                            if has_err {
                                ui.label(
                                    RichText::new("Motor sin conexión")
                                        .size(11.0)
                                        .strong()
                                        .color(theme.error_red()),
                                );
                            } else {
                                ui.label(
                                    RichText::new("Motor aria2 C++")
                                        .size(11.0)
                                        .strong()
                                        .color(theme.text()),
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} peers",
                                            snapshot.metrics.total_peers
                                        ))
                                        .monospace()
                                        .size(10.5)
                                        .color(theme.secondary()),
                                    );
                                },
                            );
                        });
                        ui.horizontal(|ui| {
                            let port_label = if snapshot.metrics.listening_port > 0 {
                                format!("Puerto {}", snapshot.metrics.listening_port)
                            } else {
                                "Puerto auto".to_string()
                            };
                            ui.label(RichText::new(port_label).size(10.5).color(theme.muted()));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new("Con amor de toddycl")
                                            .size(10.5)
                                            .color(theme.muted()),
                                    );
                                },
                            );
                        });
                    });
            },
        );
    });
}

fn sidebar_nav_pill(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: IconKind,
    icon_color: Color32,
    label: &str,
    badge: Option<&str>,
    active: bool,
) -> egui::Response {
    let w = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if active {
            theme.nav_active()
        } else if response.hovered() {
            theme.row_hover()
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, 11.0, fill);

        draw_icon(
            ui.painter(),
            Pos2::new(rect.left() + 16.0, rect.center().y),
            13.5,
            icon,
            icon_color,
        );

        let text_col = if active {
            Color32::WHITE
        } else if response.hovered() {
            theme.text()
        } else {
            theme.secondary()
        };
        ui.painter().text(
            Pos2::new(rect.left() + 31.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(12.0),
            text_col,
        );

        if let Some(badge_text) = badge {
            let font = egui::FontId::monospace(11.0);
            let galley =
                ui.painter()
                    .layout_no_wrap(badge_text.to_string(), font.clone(), Color32::WHITE);
            let pill_w = (galley.size().x + 12.0).max(22.0);
            let pill_rect = Rect::from_center_size(
                Pos2::new(rect.right() - 8.0 - pill_w * 0.5, rect.center().y),
                Vec2::new(pill_w, 20.0),
            );
            let pill_fill = if active {
                Color32::from_rgba_unmultiplied(0, 0, 0, 64)
            } else {
                theme.pill_bg()
            };
            let pill_fg = if active {
                Color32::WHITE
            } else {
                theme.secondary()
            };
            ui.painter().rect_filled(pill_rect, 6.0, pill_fill);
            ui.painter().text(
                pill_rect.center(),
                egui::Align2::CENTER_CENTER,
                badge_text,
                font,
                pill_fg,
            );
        }
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
