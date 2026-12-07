use eframe::egui::{self, Color32, Margin, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::engine::{DesktopStateSnapshot, EngineCommand, EngineHandle, TorrentStatus};
use crate::updater::UpdateManifest;

use super::constants::{APP_NAME, APP_VERSION};
use super::format;
use super::icons::{IconKind, draw_icon};
use super::opener;
use super::theme::{BackdropTextures, Theme};
use super::widgets::{
    badge_pill, glass_action_button, green_cta_button, icon_text_button, show_glass_pane,
};

pub struct TopBarActions {
    pub open_add_modal: bool,
    pub toggle_theme: bool,
    pub open_updater_modal: bool,
}

pub fn render_topbar(
    ui: &mut egui::Ui,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    snapshot: &DesktopStateSnapshot,
    available_update: Option<&UpdateManifest>,
) -> TopBarActions {
    let mut actions = TopBarActions {
        open_add_modal: false,
        toggle_theme: false,
        open_updater_modal: false,
    };

    show_glass_pane(
        ui,
        viewport,
        textures,
        theme,
        16,
        Margin::symmetric(14, 9),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);

                // Brand: New custom icon mark + Torrent+ + v1.1 Beta badge
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    if let Some(logo) = &textures.logo {
                        let (logo_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                        ui.painter().image(
                            logo.id(),
                            logo_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    ui.label(
                        RichText::new(APP_NAME)
                            .size(15.0)
                            .strong()
                            .color(theme.text()),
                    );
                    badge_pill(
                        ui,
                        APP_VERSION,
                        theme.pill_bg(),
                        theme.accent(),
                        theme.border(),
                        true,
                    );
                });

                // Live global download/upload telemetry capsule
                egui::Frame::NONE
                    .fill(theme.pane_subtle())
                    .stroke(Stroke::new(1.0, theme.border()))
                    .corner_radius(11)
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(format!(
                                    "↓ {}",
                                    format::speed(snapshot.metrics.download_speed_bytes)
                                ))
                                .monospace()
                                .size(11.5)
                                .strong()
                                .color(theme.green_ink()),
                            );
                            ui.label(RichText::new("|").size(11.0).color(theme.border()));
                            ui.label(
                                RichText::new(format!(
                                    "↑ {}",
                                    format::speed(snapshot.metrics.upload_speed_bytes)
                                ))
                                .monospace()
                                .size(11.5)
                                .strong()
                                .color(theme.accent()),
                            );
                        });
                    });

                // Right-aligned action bar
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Segmented Theme Toggle (Oscuro | Blanco)
                    egui::Frame::NONE
                        .fill(theme.pane_subtle())
                        .stroke(Stroke::new(1.0, theme.border()))
                        .corner_radius(8)
                        .inner_margin(Margin::same(2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 2.0;
                                let light_active = theme == Theme::Light;
                                let dark_active = theme == Theme::Dark;

                                if segmented_theme_pill(
                                    ui,
                                    theme,
                                    IconKind::Sun,
                                    "Blanco",
                                    light_active,
                                )
                                .clicked()
                                    && !light_active
                                {
                                    actions.toggle_theme = true;
                                }
                                if segmented_theme_pill(
                                    ui,
                                    theme,
                                    IconKind::Moon,
                                    "Oscuro",
                                    dark_active,
                                )
                                .clicked()
                                    && !dark_active
                                {
                                    actions.toggle_theme = true;
                                }
                            });
                        });

                    // Folder split pill: Open | Change
                    egui::Frame::NONE
                        .fill(theme.btn_bg())
                        .stroke(Stroke::new(1.0, theme.border()))
                        .corner_radius(8)
                        .inner_margin(Margin::same(1))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                if icon_text_button(
                                    ui,
                                    theme,
                                    Some(IconKind::Sliders),
                                    theme.secondary(),
                                    "",
                                    Color32::TRANSPARENT,
                                    theme.btn_hover(),
                                    theme.text(),
                                    Color32::TRANSPARENT,
                                    26.0,
                                )
                                .on_hover_text(format!(
                                    "Cambiar carpeta de descargas ({})",
                                    snapshot.settings.download_dir
                                ))
                                .clicked()
                                {
                                    if let Some(path) = super::opener::file_dialog().pick_folder() {
                                        let mut next = snapshot.settings.clone();
                                        next.download_dir = path.display().to_string();
                                        engine.send(EngineCommand::UpdateSettings(next));
                                    }
                                }
                                let (sep, _) =
                                    ui.allocate_exact_size(Vec2::new(1.0, 18.0), Sense::hover());
                                ui.painter().vline(
                                    sep.center().x,
                                    sep.y_range(),
                                    Stroke::new(1.0, theme.border()),
                                );
                                if icon_text_button(
                                    ui,
                                    theme,
                                    Some(IconKind::Folder),
                                    theme.folder_gold(),
                                    "Carpeta",
                                    Color32::TRANSPARENT,
                                    theme.btn_hover(),
                                    theme.text(),
                                    Color32::TRANSPARENT,
                                    26.0,
                                )
                                .on_hover_text(format!(
                                    "Abrir carpeta: {}",
                                    snapshot.settings.download_dir
                                ))
                                .clicked()
                                {
                                    opener::open_folder(&snapshot.settings.download_dir);
                                }
                            });
                        });

                    let has_paused = snapshot
                        .torrents
                        .iter()
                        .any(|t| matches!(t.status, TorrentStatus::Paused | TorrentStatus::Error));
                    let has_active = snapshot.torrents.iter().any(|t| {
                        matches!(
                            t.status,
                            TorrentStatus::Downloading
                                | TorrentStatus::Metadata
                                | TorrentStatus::Seeding
                                | TorrentStatus::Queued
                        )
                    });

                    if has_paused
                        && glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Play),
                            theme.green_ink(),
                            "Reanudar todo",
                            28.0,
                        )
                        .clicked()
                    {
                        engine.send(EngineCommand::ResumeAll);
                    }

                    if has_active
                        && glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Pause),
                            theme.amber_ink(),
                            "Pausar todo",
                            28.0,
                        )
                        .clicked()
                    {
                        engine.send(EngineCommand::PauseAll);
                    }

                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Link),
                        theme.accent(),
                        "Magnet / URL",
                        28.0,
                    )
                    .on_hover_text("Pegar enlace Magnet, InfoHash o URL .torrent (Ctrl+U)")
                    .clicked()
                    {
                        actions.open_add_modal = true;
                    }

                    if green_cta_button(ui, theme, IconKind::Plus, ".torrent", 28.0)
                        .on_hover_text("Añadir archivo .torrent desde PC (Ctrl+O)")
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

                    if let Some(update) = available_update {
                        if circular_update_button(ui, &update.version).clicked() {
                            actions.open_updater_modal = true;
                        }
                    }
                });
            });
        },
    );

    actions
}

fn segmented_theme_pill(
    ui: &mut egui::Ui,
    theme: Theme,
    icon: IconKind,
    label: &str,
    active: bool,
) -> egui::Response {
    let font = egui::FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE);
    let width = 8.0 + 13.0 + 5.0 + galley.size().x + 8.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let (bg, fg) = if active {
            if theme == Theme::Light {
                (Color32::WHITE, Color32::from_rgb(31, 27, 51))
            } else {
                (theme.nav_active(), Color32::WHITE)
            }
        } else {
            (
                Color32::TRANSPARENT,
                if response.hovered() {
                    theme.text()
                } else {
                    theme.secondary()
                },
            )
        };
        if active {
            ui.painter()
                .rect(rect, 6.0, bg, Stroke::NONE, StrokeKind::Inside);
        }
        draw_icon(
            ui.painter(),
            Pos2::new(rect.left() + 14.0, rect.center().y),
            12.0,
            icon,
            fg,
        );
        ui.painter().text(
            Pos2::new(rect.left() + 26.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            font,
            fg,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn circular_update_button(ui: &mut egui::Ui, version: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if response.is_pointer_button_down_on() {
            Color32::from_rgb(29, 78, 216)
        } else if response.hovered() {
            Color32::from_rgb(59, 130, 246)
        } else {
            Color32::from_rgb(37, 99, 235)
        };
        let center = rect.center();
        let radius = rect.width() * 0.5;
        ui.painter().circle_filled(center, radius, bg);
        ui.painter().circle_stroke(
            center,
            radius - 0.5,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(147, 197, 253, 190)),
        );
        draw_icon(ui.painter(), center, 13.5, IconKind::Update, Color32::WHITE);
    }
    response
        .on_hover_text(format!(
            "Actualización disponible: {version} — Clic para descargar"
        ))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
