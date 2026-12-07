use std::f32::consts::PI;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Mesh, Pos2, Rect, Response, RichText,
    Sense, Shape, Stroke, StrokeKind, Vec2,
};

use crate::engine::{SpeedSample, SpeedtestPhase, SpeedtestProgress, TorrentItem, TorrentStatus};

use super::icons::{IconKind, draw_arc, draw_icon};
use super::theme::{BackdropTextures, Theme, cover_uv, sub_uv};

/// Renders a floating rounded smoked-glass container with real blurred palm backdrop underneath.
pub fn show_glass_pane<R>(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    radius: u8,
    margin: Margin,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let slot_blur = ui.painter().add(Shape::Noop);
    let slot_tint = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::NONE
        .inner_margin(margin)
        .corner_radius(CornerRadius::same(radius))
        .show(ui, add_contents);
    let rect = inner.response.rect;

    if rect.width() > 2.0 && rect.height() > 2.0 {
        if let Some(blur_tex) = &textures.blurred {
            let base_uv = cover_uv(blur_tex.resolution_vec2(), viewport);
            let slice_uv = sub_uv(viewport, base_uv, rect);
            let mut mesh = Mesh::with_texture(blur_tex.id());
            let r = (radius as f32)
                .min(rect.width() * 0.5)
                .min(rect.height() * 0.5);
            let center = rect.center();
            let uv_at = |p: Pos2| {
                let tx = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                let ty = ((p.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                Pos2::new(
                    slice_uv.min.x + tx * slice_uv.width(),
                    slice_uv.min.y + ty * slice_uv.height(),
                )
            };
            mesh.vertices.push(egui::epaint::Vertex {
                pos: center,
                uv: uv_at(center),
                color: Color32::WHITE,
            });
            let steps = 6usize;
            let corners = [
                (Pos2::new(rect.left() + r, rect.top() + r), PI, PI * 1.5),
                (
                    Pos2::new(rect.right() - r, rect.top() + r),
                    PI * 1.5,
                    PI * 2.0,
                ),
                (
                    Pos2::new(rect.right() - r, rect.bottom() - r),
                    0.0,
                    PI * 0.5,
                ),
                (Pos2::new(rect.left() + r, rect.bottom() - r), PI * 0.5, PI),
            ];
            let mut count = 0u32;
            for (c, a0, a1) in corners {
                for s in 0..=steps {
                    let a = a0 + (a1 - a0) * (s as f32 / steps as f32);
                    let p = Pos2::new(c.x + r * a.cos(), c.y + r * a.sin());
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: p,
                        uv: uv_at(p),
                        color: Color32::WHITE,
                    });
                    count += 1;
                }
            }
            for i in 0..count {
                mesh.add_triangle(0, 1 + i, 1 + ((i + 1) % count));
            }
            ui.painter().set(slot_blur, Shape::mesh(mesh));
        }

        ui.painter().set(
            slot_tint,
            Shape::Vec(vec![
                Shape::rect_filled(rect, CornerRadius::same(radius), theme.pane()),
                Shape::rect_stroke(
                    rect,
                    CornerRadius::same(radius),
                    Stroke::new(1.0, theme.border()),
                    StrokeKind::Inside,
                ),
            ]),
        );
    }

    inner
}

pub fn badge_pill(
    ui: &mut egui::Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    border: Color32,
    mono: bool,
) {
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(6)
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            let mut rt = RichText::new(text).color(fg).size(11.0);
            if mono {
                rt = rt.monospace().strong();
            }
            ui.label(rt);
        });
}

pub fn icon_text_button(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: Option<IconKind>,
    icon_color: Color32,
    text: &str,
    bg: Color32,
    bg_hover: Color32,
    fg: Color32,
    border: Color32,
    height: f32,
) -> Response {
    let font_id = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_id.clone(), fg);
    let has_icon = icon.is_some();
    let has_text = !text.is_empty();
    let pad_x = if has_text { 10.0 } else { 7.0 };
    let icon_w = if has_icon { 14.0 } else { 0.0 };
    let gap = if has_icon && has_text { 6.0 } else { 0.0 };
    let width = pad_x * 2.0 + icon_w + gap + galley.size().x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() { bg_hover } else { bg };
        let stroke_col = if response.hovered() {
            theme.accent()
        } else {
            border
        };
        ui.painter().rect(
            rect,
            8.0,
            fill,
            Stroke::new(1.0, stroke_col),
            StrokeKind::Inside,
        );

        let mut x = rect.left() + pad_x;
        if let Some(kind) = icon {
            draw_icon(
                ui.painter(),
                Pos2::new(x + 7.0, rect.center().y),
                13.0,
                kind,
                icon_color,
            );
            x += icon_w + gap;
        }
        if has_text {
            ui.painter().text(
                Pos2::new(x, rect.center().y),
                Align2::LEFT_CENTER,
                text,
                font_id,
                fg,
            );
        }
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn green_cta_button(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: IconKind,
    text: &str,
    height: f32,
) -> Response {
    icon_text_button(
        ui,
        theme,
        Some(icon),
        Color32::WHITE,
        text,
        theme.btn_green(),
        theme.btn_green_hover(),
        Color32::WHITE,
        Color32::TRANSPARENT,
        height,
    )
}

pub fn glass_action_button(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: Option<IconKind>,
    icon_color: Color32,
    text: &str,
    height: f32,
) -> Response {
    icon_text_button(
        ui,
        theme,
        icon,
        icon_color,
        text,
        theme.btn_bg(),
        theme.btn_hover(),
        theme.text(),
        theme.border(),
        height,
    )
}

pub fn search_input(
    ui: &mut egui::Ui,
    theme: Theme,
    value: &mut String,
    placeholder: &str,
    width: f32,
) {
    egui::Frame::NONE
        .fill(theme.input_bg())
        .stroke(Stroke::new(1.0, theme.border()))
        .corner_radius(11)
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width((width - 18.0).max(40.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                draw_icon(
                    ui.painter(),
                    icon_rect.center(),
                    13.0,
                    IconKind::Search,
                    theme.muted(),
                );

                let avail =
                    (ui.available_width() - if value.is_empty() { 0.0 } else { 18.0 }).max(40.0);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .frame(egui::Frame::NONE)
                        .text_color(theme.text())
                        .hint_text(RichText::new(placeholder).color(theme.muted()).size(11.5))
                        .font(FontId::proportional(11.5))
                        .desired_width(avail),
                );
                if !value.is_empty() {
                    let (clr_rect, clr_resp) =
                        ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                    draw_icon(
                        ui.painter(),
                        clr_rect.center(),
                        12.0,
                        IconKind::Close,
                        if clr_resp.hovered() {
                            theme.text()
                        } else {
                            theme.muted()
                        },
                    );
                    if clr_resp
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        value.clear();
                    }
                }
            });
        });
}

pub fn status_badge(ui: &mut egui::Ui, theme: Theme, status: TorrentStatus) {
    let (label, bg, fg, border) = match status {
        TorrentStatus::Metadata => (
            "Metadatos",
            Color32::from_rgba_unmultiplied(14, 165, 233, 38),
            if theme == Theme::Dark {
                Color32::from_rgb(125, 211, 252)
            } else {
                Color32::from_rgb(7, 89, 133)
            },
            Color32::from_rgba_unmultiplied(56, 189, 248, 90),
        ),
        TorrentStatus::Downloading => (
            "Descargando",
            Color32::from_rgba_unmultiplied(99, 102, 241, 46),
            if theme == Theme::Dark {
                theme.accent()
            } else {
                Color32::from_rgb(55, 48, 163)
            },
            Color32::from_rgba_unmultiplied(129, 140, 248, 95),
        ),
        TorrentStatus::Queued => (
            "En cola",
            Color32::from_rgba_unmultiplied(245, 158, 11, 38),
            if theme == Theme::Dark {
                Color32::from_rgb(252, 211, 77)
            } else {
                Color32::from_rgb(146, 64, 14)
            },
            Color32::from_rgba_unmultiplied(245, 158, 11, 90),
        ),
        TorrentStatus::Paused => (
            "Pausado",
            theme.pill_bg(),
            theme.secondary(),
            theme.border(),
        ),
        TorrentStatus::Seeding => (
            "Sembrando",
            Color32::from_rgba_unmultiplied(16, 185, 129, 38),
            if theme == Theme::Dark {
                Color32::from_rgb(110, 231, 183)
            } else {
                Color32::from_rgb(6, 95, 70)
            },
            Color32::from_rgba_unmultiplied(16, 185, 129, 95),
        ),
        TorrentStatus::Completed => (
            "Completado",
            Color32::from_rgba_unmultiplied(16, 185, 129, 38),
            if theme == Theme::Dark {
                Color32::from_rgb(110, 231, 183)
            } else {
                Color32::from_rgb(6, 95, 70)
            },
            Color32::from_rgba_unmultiplied(16, 185, 129, 95),
        ),
        TorrentStatus::Error => (
            "Error",
            Color32::from_rgba_unmultiplied(244, 63, 94, 40),
            if theme == Theme::Dark {
                Color32::from_rgb(253, 164, 175)
            } else {
                Color32::from_rgb(159, 18, 57)
            },
            Color32::from_rgba_unmultiplied(244, 63, 94, 95),
        ),
    };
    badge_pill(ui, label, bg, fg, border, false);
}

pub fn piece_visual_bars(ui: &mut egui::Ui, theme: Theme, torrent: &TorrentItem, tall: bool) {
    let h = if tall { 22.0 } else { 17.0 };
    let pct_text = format!("{:.1} %", (torrent.progress * 100.0).clamp(0.0, 100.0));
    let avail_text = format!("{:.3}", torrent.availability);

    // Downloaded bar
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(84.0, h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Descargado:")
                        .size(11.0)
                        .color(theme.secondary()),
                );
            },
        );
        let bar_w = (ui.available_width() - 62.0).max(80.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, h), Sense::hover());
        ui.painter().rect(
            rect,
            4.0,
            theme.bar_bg(),
            Stroke::new(1.0, theme.border()),
            StrokeKind::Inside,
        );

        let top_w = rect.width() * (torrent.progress as f32).clamp(0.0, 1.0);
        if top_w > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(top_w, 3.0)),
                2.0,
                theme.accent(),
            );
        }

        let inner = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 3.0),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
        );
        if torrent.piece_segments.is_empty() {
            let fill_w = inner.width()
                * if torrent.done {
                    1.0
                } else {
                    (torrent.progress as f32).clamp(0.0, 1.0)
                };
            if fill_w > 0.5 {
                ui.painter().rect_filled(
                    Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height())),
                    2.0,
                    theme.green_live(),
                );
            }
        } else {
            let n = torrent.piece_segments.len() as f32;
            let seg_w = (inner.width() / n).max(1.0);
            for (i, &val) in torrent.piece_segments.iter().enumerate() {
                if val <= 0.0 {
                    continue;
                }
                let x = inner.left() + (i as f32 / n) * inner.width();
                let color = if val >= 0.99 {
                    theme.green_live()
                } else {
                    Color32::from_rgba_unmultiplied(
                        theme.green_live().r(),
                        theme.green_live().g(),
                        theme.green_live().b(),
                        120,
                    )
                };
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(x, inner.top()),
                        Vec2::new(seg_w.ceil(), inner.height()),
                    ),
                    0.0,
                    color,
                );
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(pct_text)
                    .monospace()
                    .size(11.0)
                    .color(theme.text()),
            );
        });
    });

    ui.add_space(4.0);

    // Availability bar
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(84.0, h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    RichText::new("Disponibilidad:")
                        .size(11.0)
                        .color(theme.secondary()),
                );
            },
        );
        let bar_w = (ui.available_width() - 62.0).max(80.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, h), Sense::hover());
        ui.painter().rect(
            rect,
            4.0,
            theme.bar_bg(),
            Stroke::new(1.0, theme.border()),
            StrokeKind::Inside,
        );

        let inner = rect.shrink(1.5);
        if torrent.availability_segments.is_empty() {
            let ratio = if torrent.done || torrent.num_peers > 0 {
                1.0
            } else {
                (torrent.progress as f32).clamp(0.0, 1.0)
            };
            let fill_w = inner.width() * ratio;
            if fill_w > 0.5 {
                let c = Color32::from_rgba_unmultiplied(
                    16,
                    185,
                    129,
                    if torrent.done || torrent.num_peers > 0 {
                        190
                    } else {
                        110
                    },
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(inner.min, Vec2::new(fill_w, inner.height())),
                    2.0,
                    c,
                );
            }
        } else {
            let n = torrent.availability_segments.len() as f32;
            let seg_w = (inner.width() / n).max(1.0);
            for (i, &val) in torrent.availability_segments.iter().enumerate() {
                if val <= 0.0 {
                    continue;
                }
                let x = inner.left() + (i as f32 / n) * inner.width();
                let alpha = (70.0 + val.clamp(0.0, 1.0) as f32 * 185.0) as u8;
                let c = Color32::from_rgba_unmultiplied(16, 185, 129, alpha);
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(x, inner.top()),
                        Vec2::new(seg_w.ceil(), inner.height()),
                    ),
                    0.0,
                    c,
                );
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(avail_text)
                    .monospace()
                    .size(11.0)
                    .color(theme.text()),
            );
        });
    });
}

pub fn dual_speed_sparkline(ui: &mut egui::Ui, theme: Theme, samples: &[SpeedSample], height: f32) {
    let max_sample = samples
        .iter()
        .fold(0.0f64, |acc, s| acc.max(s.down_mbps).max(s.up_mbps));
    let scale_steps = [10.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0];
    let y_max = scale_steps
        .iter()
        .copied()
        .find(|&step| step >= max_sample * 1.15)
        .unwrap_or_else(|| (max_sample * 1.2).ceil().max(10.0));

    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    ui.painter().rect(
        rect,
        10.0,
        theme.pane_subtle(),
        Stroke::new(1.0, theme.border()),
        StrokeKind::Inside,
    );

    let plot = rect.shrink2(Vec2::new(8.0, 8.0));
    for frac in [0.25f32, 0.5, 0.75] {
        let y = plot.top() + plot.height() * frac;
        ui.painter().add(Shape::dashed_line(
            &[Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
            Stroke::new(1.0, theme.border_subtle()),
            4.0,
            4.0,
        ));
    }

    if samples.len() >= 2 {
        let len = (samples.len() - 1) as f32;
        let to_pos = |idx: usize, val: f64| {
            let x = plot.left() + (idx as f32 / len) * plot.width();
            let ratio = (val / y_max).clamp(0.0, 1.0) as f32;
            let y = plot.bottom() - ratio * plot.height();
            Pos2::new(x, y)
        };

        let down_pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| to_pos(i, s.down_mbps))
            .collect();
        let up_pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| to_pos(i, s.up_mbps))
            .collect();

        // Subtle fill under download curve
        let fill_color = Color32::from_rgba_unmultiplied(
            theme.green_live().r(),
            theme.green_live().g(),
            theme.green_live().b(),
            36,
        );
        for pair in down_pts.windows(2) {
            let poly = vec![
                pair[0],
                pair[1],
                Pos2::new(pair[1].x, plot.bottom()),
                Pos2::new(pair[0].x, plot.bottom()),
            ];
            ui.painter()
                .add(Shape::convex_polygon(poly, fill_color, Stroke::NONE));
        }
        ui.painter()
            .add(Shape::line(up_pts, Stroke::new(1.5, theme.accent())));
        ui.painter()
            .add(Shape::line(down_pts, Stroke::new(2.0, theme.green_live())));
    }

    ui.painter().text(
        Pos2::new(plot.right() - 4.0, plot.top() + 2.0),
        Align2::RIGHT_TOP,
        format!("Escala {y_max:.0} Mbps"),
        FontId::monospace(10.5),
        theme.muted(),
    );
}

pub fn speedtest_gauge(ui: &mut egui::Ui, theme: Theme, prog: &SpeedtestProgress) {
    let size = Vec2::new(260.0, 165.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let center = Pos2::new(rect.center().x, rect.bottom() - 28.0);
    let radius = 104.0;

    // Track arc
    draw_arc(
        ui.painter(),
        center,
        radius,
        PI,
        PI * 2.0,
        Stroke::new(12.0, theme.bar_bg()),
    );

    let active_mbps = match prog.phase {
        SpeedtestPhase::Upload => prog.upload_mbps,
        SpeedtestPhase::Done => prog.download_mbps,
        _ => prog.current_mbps,
    };
    let ratio = ((active_mbps.max(0.0) + 1.0).log10() / 3.0).clamp(0.0, 1.0) as f32;
    let angle_end = PI + PI * ratio;
    let sweep_color = if prog.phase == SpeedtestPhase::Upload {
        theme.accent()
    } else {
        theme.green_live()
    };

    if ratio > 0.01 {
        draw_arc(
            ui.painter(),
            center,
            radius,
            PI,
            angle_end,
            Stroke::new(12.0, sweep_color),
        );
    }

    // Needle
    let needle_tip = Pos2::new(
        center.x + (radius - 16.0) * angle_end.cos(),
        center.y + (radius - 16.0) * angle_end.sin(),
    );
    ui.painter()
        .line_segment([center, needle_tip], Stroke::new(2.5, theme.coral()));
    ui.painter().circle_filled(center, 5.5, theme.coral());

    let phase_label = match prog.phase {
        SpeedtestPhase::Idle => "Listo para medir",
        SpeedtestPhase::Connecting => "Conectando al servidor...",
        SpeedtestPhase::Ping => "Midiendo Ping y Jitter...",
        SpeedtestPhase::Download => "Midiendo Bajada...",
        SpeedtestPhase::Upload => "Midiendo Subida...",
        SpeedtestPhase::Done => "Medición completada",
        SpeedtestPhase::Error => "Error al medir",
    };

    ui.painter().text(
        Pos2::new(center.x, center.y - 54.0),
        Align2::CENTER_CENTER,
        format!("{active_mbps:.1}"),
        FontId::monospace(28.0),
        theme.text(),
    );
    ui.painter().text(
        Pos2::new(center.x, center.y - 29.0),
        Align2::CENTER_CENTER,
        "Mbps",
        FontId::proportional(11.5),
        theme.muted(),
    );
    ui.painter().text(
        Pos2::new(center.x, rect.bottom() - 2.0),
        Align2::CENTER_BOTTOM,
        phase_label,
        FontId::proportional(11.5),
        theme.secondary(),
    );
}
