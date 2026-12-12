use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;

use eframe::egui::{
    self, Align2, Color32, Context, CornerRadius, Margin, Pos2, Rect, RichText, Sense, Stroke,
    TextureOptions, Vec2,
};
use image::imageops::FilterType;

use crate::engine::{EngineCommand, EngineHandle};
use crate::updater::{check_for_update, install_update, is_exe_asset};

use super::constants::HIGH_SPEED_TEST_TORRENTS;
use super::icons::IconKind;
use super::opener;
use super::state::UiState;
use super::theme::{BackdropTextures, Theme};
use super::widgets::{
    badge_pill, glass_action_button, green_cta_button, icon_text_button, show_glass_pane,
};

pub fn poll_background_modals(state: &mut UiState) {
    if let Some(rx) = &state.auto_update_rx {
        if let Ok(maybe_manifest) = rx.try_recv() {
            if let Some(manifest) = maybe_manifest {
                state.available_update = Some(manifest.clone());
                if state.update_manifest.is_none() {
                    state.update_manifest = Some(manifest.clone());
                }
                // Desde 1.3.0 la actualización es automática: descarga, verifica
                // e instala sin que el usuario tenga que pulsar nada.
                if state.download_rx.is_none() && state.update_downloaded_path.is_none() {
                    state.show_updater_modal = true;
                    state.update_error = None;
                    state.update_status = format!("Actualizando a {}...", manifest.version);
                    state.download_rx = Some(crate::updater::spawn_download(manifest));
                }
            } else if state.update_status.is_empty() {
                state.update_status = format!(
                    "Tenés la última versión ({}).",
                    crate::updater::current_app_version()
                );
            }
            state.auto_update_rx = None;
        }
    }

    if let Some(rx) = &state.update_rx {
        if let Ok(res) = rx.try_recv() {
            match res {
                Ok(manifest) => {
                    state.update_status = format!("Nueva versión encontrada: {}", manifest.version);
                    state.update_manifest = Some(manifest);
                    state.update_error = None;
                }
                Err(err) => {
                    state.update_error = Some(err);
                    state.update_status = "No se pudo consultar el manifiesto.".to_string();
                }
            }
            state.update_rx = None;
        }
    }

    if let Some(rx) = &state.download_rx {
        if let Ok(res) = rx.try_recv() {
            match res {
                Ok(path) => {
                    state.update_status =
                        "Paquete descargado y verificado por SHA-256.".to_string();
                    // Si cerró el modal, canceló: no instalarlo al reabrirlo.
                    state.update_downloaded_path = state.show_updater_modal.then_some(path);
                    state.update_error = None;
                }
                Err(err) => {
                    state.update_error = Some(err);
                    state.update_status =
                        "Error descargando o verificando actualización.".to_string();
                }
            }
            state.download_rx = None;
        }
    }
}

pub fn render_modals(
    ctx: &Context,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    state: &mut UiState,
    allow_exit: &AtomicBool,
) {
    poll_background_modals(state);

    let any_open = state.show_add_modal
        || state.show_updater_modal
        || state.remove_target.is_some()
        || state.image_preview.is_some();

    if !any_open {
        return;
    }

    // Dim backdrop covering whole window & absorbing clicks underneath
    egui::Area::new(egui::Id::unique("modal-scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(viewport.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(viewport.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                0.0,
                Color32::from_rgba_unmultiplied(
                    8,
                    9,
                    20,
                    if theme == Theme::Dark { 172 } else { 115 },
                ),
            );
            if resp.clicked() {
                if state.image_preview.is_some() {
                    state.image_preview = None;
                } else if state.remove_target.is_some() {
                    state.remove_target = None;
                } else if state.show_updater_modal {
                    state.show_updater_modal = false;
                } else if state.show_add_modal {
                    state.show_add_modal = false;
                }
            }
        });

    if state.show_add_modal {
        render_add_modal(ctx, viewport, textures, theme, engine, state);
    } else if state.show_updater_modal {
        render_updater_modal(ctx, viewport, textures, theme, state, allow_exit);
    } else if let Some((id, name)) = state.remove_target.clone() {
        render_remove_modal(ctx, viewport, textures, theme, engine, state, &id, &name);
    } else if state.image_preview.is_some() {
        render_image_preview_modal(ctx, viewport, textures, theme, state);
    }
}

fn centered_modal_frame(
    ctx: &Context,
    id: &str,
    viewport: Rect,
    width: f32,
    textures: &BackdropTextures,
    theme: Theme,
    add: impl FnOnce(&mut egui::Ui),
) {
    let w = width.min((viewport.width() - 36.0).max(280.0));
    egui::Window::new(id)
        .id(egui::Id::unique(id))
        .order(egui::Order::Foreground)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(w, 0.0))
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            show_glass_pane(ui, viewport, textures, theme, 16, Margin::same(18), |ui| {
                ui.set_width(w - 36.0);
                let solid_slot = ui.painter().add(egui::Shape::Noop);
                add(ui);
                let rect = ui.min_rect().expand(18.0);
                ui.painter().set(
                    solid_slot,
                    egui::Shape::rect_filled(
                        rect,
                        CornerRadius::same(16),
                        Color32::from_rgba_unmultiplied(
                            theme.panel_solid().r(),
                            theme.panel_solid().g(),
                            theme.panel_solid().b(),
                            238,
                        ),
                    ),
                );
            });
        });
}

fn render_add_modal(
    ctx: &Context,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    state: &mut UiState,
) {
    centered_modal_frame(
        ctx,
        "add-torrent-modal",
        viewport,
        560.0,
        textures,
        theme,
        |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Añadir enlace Magnet, URL o InfoHash")
                        .size(16.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Close),
                        theme.muted(),
                        "",
                        24.0,
                    )
                    .clicked()
                    {
                        state.show_add_modal = false;
                    }
                });
            });
            ui.add_space(6.0);
            ui.label(
            RichText::new("Pega uno o varios enlaces por línea (magnet:?xt=..., https://.../archivo.torrent o hash hexadecimal).")
                .size(12.0)
                .color(theme.secondary()),
        );
            ui.add_space(10.0);

            ui.add(
                egui::TextEdit::multiline(&mut state.magnet_input)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("magnet:?xt=urn:btih:...")
                    .font(egui::FontId::monospace(11.5)),
            );

            ui.add_space(10.0);
            ui.label(
                RichText::new("Pruebas rápidas sugeridas:")
                    .size(11.0)
                    .color(theme.muted()),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for preset in HIGH_SPEED_TEST_TORRENTS {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Zap),
                        theme.accent(),
                        &format!("{} ({})", preset.label, preset.size_label),
                        24.0,
                    )
                    .clicked()
                    {
                        if !state.magnet_input.trim().is_empty()
                            && !state.magnet_input.ends_with('\n')
                        {
                            state.magnet_input.push('\n');
                        }
                        state.magnet_input.push_str(preset.magnet_uri);
                    }
                }
            });

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if glass_action_button(
                    ui,
                    theme,
                    Some(IconKind::Folder),
                    theme.folder_gold(),
                    "Elegir .torrent",
                    32.0,
                )
                .clicked()
                {
                    if let Some(paths) = super::opener::file_dialog()
                        .add_filter("Archivos Torrent", &["torrent"])
                        .pick_files()
                    {
                        for p in paths {
                            engine.send(EngineCommand::AddTorrentFile(p));
                        }
                        state.show_add_modal = false;
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if green_cta_button(ui, theme, IconKind::Plus, "Añadir a la cola", 32.0)
                        .clicked()
                    {
                        let lines: Vec<String> = state
                            .magnet_input
                            .lines()
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty())
                            .collect();
                        if !lines.is_empty() {
                            for line in lines {
                                engine.send(EngineCommand::Add(line));
                            }
                            state.magnet_input.clear();
                            state.show_add_modal = false;
                        }
                    }
                    if glass_action_button(ui, theme, None, theme.secondary(), "Cancelar", 32.0)
                        .clicked()
                    {
                        state.show_add_modal = false;
                    }
                });
            });
        },
    );
}

fn render_updater_modal(
    ctx: &Context,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    state: &mut UiState,
    allow_exit: &AtomicBool,
) {
    let license = crate::license::cached_license();
    centered_modal_frame(
        ctx,
        "updater-modal",
        viewport,
        520.0,
        textures,
        theme,
        |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Actualizador Nativo Torrent+")
                        .size(16.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Close),
                        theme.muted(),
                        "",
                        24.0,
                    )
                    .clicked()
                    {
                        state.show_updater_modal = false;
                    }
                });
            });
            ui.add_space(6.0);
            let auto_github = !crate::updater::configured_github_repo().is_empty();
            let is_github_release = auto_github
                || state
                    .update_manifest
                    .as_ref()
                    .is_some_and(|m| m.channel == "github");
            ui.label(
                RichText::new(format!(
                    "Verificación segura por HTTPS{}. Canal detectado: {:?}",
                    if is_github_release {
                        " desde GitHub Releases"
                    } else {
                        " + firma SHA-256"
                    },
                    license.tier
                ))
                .size(12.0)
                .color(theme.secondary()),
            );
            ui.add_space(10.0);

            if auto_github && state.update_status.is_empty() {
                state.update_status = format!(
                    "Buscando actualizaciones (versión actual {}).",
                    crate::updater::current_app_version()
                );
            }

            if !auto_github {
                ui.label(
                    RichText::new("URL del manifiesto JSON (HTTPS):")
                        .size(11.5)
                        .color(theme.secondary()),
                );
                ui.add_space(3.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.update_url)
                        .hint_text("https://ejemplo.com/torrentplus/manifest.json")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);
            }
            if !state.update_status.is_empty() {
                ui.label(
                    RichText::new(&state.update_status)
                        .size(12.0)
                        .color(theme.accent()),
                );
            }
            if let Some(err) = &state.update_error {
                ui.label(RichText::new(err).size(12.0).color(theme.error_red()));
            }

            if let Some(manifest) = &state.update_manifest {
                ui.add_space(8.0);
                egui::Frame::NONE
                    .fill(theme.pane_subtle())
                    .stroke(Stroke::new(1.0, theme.border()))
                    .corner_radius(10)
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            badge_pill(
                                ui,
                                &manifest.version,
                                theme.pill_bg(),
                                theme.green_ink(),
                                theme.border(),
                                true,
                            );
                            ui.label(
                                RichText::new(format!("Canal: {}", manifest.channel))
                                    .size(11.5)
                                    .color(theme.secondary()),
                            );
                        });
                        if !manifest.notes.is_empty() {
                            ui.add_space(4.0);
                            // Notas largas no deben empujar los botones fuera de la ventana.
                            egui::ScrollArea::vertical()
                                .max_height(160.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(&manifest.notes)
                                            .size(12.0)
                                            .color(theme.text()),
                                    );
                                });
                        }
                        if !manifest.sha256.trim().is_empty() {
                            ui.label(
                                RichText::new(format!("SHA-256: {}", manifest.sha256))
                                    .monospace()
                                    .size(10.5)
                                    .color(theme.muted()),
                            );
                        }
                    });
            }

            if let Some(downloaded) = state.update_downloaded_path.clone() {
                let is_exe = is_exe_asset(&downloaded.to_string_lossy());
                if is_exe {
                    // Consumir la ruta antes de instalar: eframe renderiza un frame
                    // más tras Close y sin esto se instalaría dos veces.
                    state.update_downloaded_path = None;
                    // Un clic en el botón de arriba basta: instala y reinicia solo.
                    state.update_status =
                        "Actualización verificada. Reiniciando con la versión nueva...".to_string();
                    match install_update(&downloaded) {
                        Ok(_) => {
                            allow_exit.store(true, Ordering::SeqCst);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(error) => {
                            state.update_error = Some(error.to_string());
                            state.update_status.clear();
                            // Sin ruta descargada no se reintenta cada frame.
                            state.update_downloaded_path = None;
                        }
                    }
                    return;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Guardado en: {}", downloaded.to_string_lossy()))
                            .size(11.5)
                            .color(theme.green_ink()),
                    );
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
                        if let Some(parent) = downloaded.parent() {
                            opener::open_folder(parent);
                        }
                    }
                });
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                let checking = state.update_rx.is_some()
                    || state.download_rx.is_some()
                    || state.auto_update_rx.is_some();
                if !auto_github {
                    ui.add_enabled_ui(!checking && !state.update_url.trim().is_empty(), |ui| {
                        if green_cta_button(
                            ui,
                            theme,
                            IconKind::Update,
                            "Comprobar actualización",
                            32.0,
                        )
                        .clicked()
                        {
                            let url = state.update_url.trim().to_string();
                            state.update_error = None;
                            state.update_status = "Consultando manifiesto HTTPS...".to_string();
                            let (tx, rx) = mpsc::channel();
                            state.update_rx = Some(rx);
                            thread::spawn(move || {
                                let _ = tx.send(check_for_update(&url).map_err(|e| e.to_string()));
                            });
                        }
                    });
                } else if state.update_manifest.is_none() {
                    ui.add_enabled_ui(!checking, |ui| {
                        if green_cta_button(
                            ui,
                            theme,
                            IconKind::Update,
                            "Buscar actualizaciones",
                            32.0,
                        )
                        .clicked()
                        {
                            state.update_error = None;
                            state.update_status = "Buscando actualizaciones...".to_string();
                            let repo = crate::updater::configured_github_repo();
                            let (tx, rx) = mpsc::channel();
                            state.auto_update_rx = Some(rx);
                            thread::spawn(move || {
                                let result = crate::updater::check_github_release(
                                    &repo,
                                    crate::updater::current_app_version(),
                                )
                                .ok()
                                .flatten();
                                let _ = tx.send(result);
                            });
                        }
                    });
                }

                if let Some(manifest) = state.update_manifest.clone() {
                    ui.add_enabled_ui(!checking && state.update_downloaded_path.is_none(), |ui| {
                        let btn_label = if state.update_error.is_some() {
                            "Reintentar descarga"
                        } else if manifest.channel == "github" {
                            "Descargar actualización"
                        } else {
                            "Descargar y verificar"
                        };
                        if glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Download),
                            theme.green_ink(),
                            btn_label,
                            32.0,
                        )
                        .clicked()
                        {
                            state.update_error = None;
                            state.update_status = "Descargando actualización...".to_string();
                            state.download_rx =
                                Some(crate::updater::spawn_download(manifest.clone()));
                        }
                    });
                    if manifest.channel == "github"
                        && glass_action_button(
                            ui,
                            theme,
                            Some(IconKind::Link),
                            theme.accent(),
                            "Ver en GitHub",
                            32.0,
                        )
                        .clicked()
                    {
                        let _ = open::that_detached(&manifest.url);
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(ui, theme, None, theme.secondary(), "Cerrar", 32.0)
                        .clicked()
                    {
                        state.show_updater_modal = false;
                    }
                });
            });
        },
    );
}

fn render_remove_modal(
    ctx: &Context,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    engine: &EngineHandle,
    state: &mut UiState,
    id: &str,
    name: &str,
) {
    centered_modal_frame(
        ctx,
        "remove-torrent-modal",
        viewport,
        460.0,
        textures,
        theme,
        |ui| {
            ui.label(
                RichText::new("Eliminar descarga")
                    .size(16.0)
                    .strong()
                    .color(theme.text()),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(name)
                    .size(13.0)
                    .strong()
                    .color(theme.accent()),
            );
            ui.add_space(6.0);
            ui.label(
            RichText::new("¿Quieres quitar este torrent solo de la cola o borrar también sus archivos descargados del disco?")
                .size(12.0)
                .color(theme.secondary()),
        );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if glass_action_button(
                    ui,
                    theme,
                    Some(IconKind::Close),
                    theme.secondary(),
                    "Solo de la lista",
                    32.0,
                )
                .clicked()
                {
                    engine.send(EngineCommand::Remove(id.to_string(), false));
                    state.remove_target = None;
                }
                if icon_text_button(
                    ui,
                    theme,
                    Some(IconKind::Trash),
                    Color32::WHITE,
                    "Eliminar con archivos",
                    theme.error_red(),
                    Color32::from_rgb(190, 48, 68),
                    Color32::WHITE,
                    Color32::TRANSPARENT,
                    32.0,
                )
                .clicked()
                {
                    engine.send(EngineCommand::Remove(id.to_string(), true));
                    state.remove_target = None;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(ui, theme, None, theme.muted(), "Cancelar", 32.0)
                        .clicked()
                    {
                        state.remove_target = None;
                    }
                });
            });
        },
    );
}

fn render_image_preview_modal(
    ctx: &Context,
    viewport: Rect,
    textures: &BackdropTextures,
    theme: Theme,
    state: &mut UiState,
) {
    let Some((path, tex_opt, err_opt)) = &mut state.image_preview else {
        return;
    };

    if tex_opt.is_none() && err_opt.is_none() {
        // Decodificar en otro hilo: una foto de 24 MP o un PNG gigante congela
        // la ventana varios segundos si se hace dentro del frame.
        if state.image_preview_rx.is_none() {
            let decode_path = path.clone();
            let (tx, rx) = mpsc::channel();
            state.image_preview_rx = Some(rx);
            thread::spawn(move || {
                let decoded = (|| -> Result<(usize, usize, Vec<u8>), String> {
                    let img = image::open(&decode_path).map_err(|error| error.to_string())?;
                    let thumb = if img.width() > 1600 || img.height() > 1000 {
                        img.resize(1600, 1000, FilterType::Triangle)
                    } else {
                        img
                    };
                    let rgba = thumb.to_rgba8();
                    Ok((
                        rgba.width() as usize,
                        rgba.height() as usize,
                        rgba.into_raw(),
                    ))
                })();
                let _ = tx.send((decode_path, decoded));
            });
        }
        let received = state
            .image_preview_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some((decoded_path, decoded)) = received {
            state.image_preview_rx = None;
            if decoded_path == *path {
                match decoded {
                    Ok((width, height, data)) => {
                        *tex_opt = Some(ctx.load_texture(
                            format!("preview-{path}"),
                            egui::ColorImage::from_rgba_unmultiplied([width, height], &data),
                            TextureOptions::LINEAR,
                        ));
                    }
                    Err(err) => {
                        *err_opt = Some(format!("No se pudo decodificar la imagen: {err}"));
                    }
                }
            }
        }
    }

    let path_clone = path.clone();
    let tex_clone = tex_opt.clone();
    let err_clone = err_opt.clone();

    centered_modal_frame(
        ctx,
        "image-preview-modal",
        viewport,
        (viewport.width() * 0.72).clamp(440.0, 820.0),
        textures,
        theme,
        |ui| {
            let mut close_now = false;
            ui.horizontal(|ui| {
                let file_name = PathBuf::from(&path_clone)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Vista previa")
                    .to_string();
                ui.label(
                    RichText::new(file_name)
                        .size(15.0)
                        .strong()
                        .color(theme.text()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Close),
                        theme.muted(),
                        "Cerrar",
                        26.0,
                    )
                    .clicked()
                    {
                        close_now = true;
                    }
                    if glass_action_button(
                        ui,
                        theme,
                        Some(IconKind::Folder),
                        theme.folder_gold(),
                        "Abrir externo",
                        26.0,
                    )
                    .clicked()
                    {
                        opener::open_path(&path_clone);
                    }
                });
            });
            ui.add_space(10.0);

            if let Some(tex) = tex_clone {
                let tex_sz = tex.resolution_vec2();
                let max_w = ui.available_width();
                let max_h = (viewport.height() * 0.58).max(220.0);
                let scale = (max_w / tex_sz.x.max(1.0))
                    .min(max_h / tex_sz.y.max(1.0))
                    .min(1.0);
                let draw_sz = tex_sz * scale;
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(draw_sz, Sense::hover());
                    ui.painter().image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                });
            } else if let Some(err) = err_clone {
                ui.label(RichText::new(err).size(12.5).color(theme.error_red()));
            } else {
                ui.label(
                    RichText::new("Cargando vista previa...")
                        .size(12.5)
                        .color(theme.secondary()),
                );
            }

            if close_now {
                state.image_preview = None;
            }
        },
    );
}
