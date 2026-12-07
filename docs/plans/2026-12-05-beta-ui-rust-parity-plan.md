# Torrent+ (Rust) Beta UI Parity & Brand Logo Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Replicate the `TorrentPlus+` `v1.1 Beta` dark smoked-glass UI (with `palms-bg.jpg`, rounded floating panes, full tool/filter directory, `Archivos`-first inspector, piece/availability bars, 60s speed graph, Speedtest gauge, and full engine parity) into `C:\Users\isaia\Desktop\TorrentPlus` (`eframe`/`egui` without Chromium), remove the Classic `v1.0` UI completely, enable Beta for all users by default, and replace the blocky `T+` logo with a crisp coastal P2P flow arrow emblem.

**Architecture:** Pre-blur `palms-bg.jpg` once into a cached `TextureHandle` (`palms_bg_blur`) and draw exact UV slices inside `16px`-rounded smoked-glass frames (`10px` outer/panel gutters) to recreate frosted-glass panels natively at 60 FPS with zero Chromium memory cost. Split `src/ui/app.rs` into clean modules (`theme`, `widgets`, `topbar`, `sidebar`, `torrents_panel`, `inspector`, `views`, `modals`) while extending `src/engine/` with missing aria2 RPC features (`bitfield` decoding, selected-torrent `getPeers`, `reannounce`, `changePosition`, full tracker controls, live speedtest progress).

**Tech Stack:** Rust 2024, `eframe`/`egui` 0.38, `egui_extras` 0.38, `image` 0.25, `reqwest` 0.13, `aria2c.exe`.

**Spec:** `C:\Users\isaia\Desktop\TorrentPlus\docs\specs\2026-12-05-beta-ui-rust-parity-design.md`

---

### Task 1: Replace Blocky `T+` Logo Assets (`resources/icon-source.png` -> `icon-gen`)
- Render 1024×1024 RGBA transparent-squircle icon matching the approved twilight P2P downward arrow + orbital arc + emerald `+` spark node (no `T+` letter block).
- Inspect `resources/icon-source.png` visually via `read_file`.
- Refine `src/bin/icon-gen.rs` if needed so `tray-dark.png` & `tray-light.png` save crisply alongside multi-size `icon.ico` (`16..256`) and 512px `icon.png`, then run `cargo run --bin icon-gen`.

### Task 2: Complete Rust Engine Parity (`src/engine/*` & `src/ui/format.rs`)
- **Tests first:** Add unit tests in `src/engine/helpers.rs` / `src/engine/mapping.rs` for:
  - `decode_hex_bitfield(hex, num_pieces, peers)` producing 180-bucket `piece_segments`, `availability_segments`, `completed_pieces`, `availability`.
  - `normalize_es_text(input)` accent/case folding + `is_risky_executable(path)` extension check.
- **Engine extensions:**
  - Decode `bitfield` and `aria2.getPeers` in `service.rs` & `mapping.rs` (scoped to `selected_gid` via `EngineCommand::SetSelected(Option<String>)` for peer table + swarm availability).
  - Implement `EngineCommand::Reannounce(String)` (`pause` + `changeOption` / `unpause`), `EngineCommand::MoveQueue(String, i32)` (`aria2.changePosition`), `EngineCommand::TestAllTrackers`, `EngineCommand::RemoveTracker(String)`, `EngineCommand::ResetTrackers`, `EngineCommand::RefreshBestTrackers`.
  - Update `speedtest.rs` & `handle.rs` to report `SpeedtestProgress` (`phase`, `progress`, `current_mbps`, `ping_ms`, `jitter_ms`, `download_mbps`, `upload_mbps`, `ip`, `isp`, `server`, `samples`) live during measurements.
- **Settings defaults:** Ensure `ui_mode` cleanup never re-enables Classic (`license.rs` preserved untouched for CLI `--license-check`, updater channels, and dev key).

### Task 3: Theme Tokens, Blurred Glass Backdrop & Custom Painter Widgets (`src/ui/theme.rs`, `src/ui/widgets.rs`)
- Load `palms-bg.jpg` (`include_bytes!`) plus a pre-blurred copy computed once at startup via `image::imageops::fast_blur` and cached as textures (`bg_crisp`, `bg_blur`), plus embedded `icon.png` texture (`app_logo`).
- Map `torrent_plus::DESIGN.md` colors verbatim for `Theme::Dark` (default) and `Theme::Light` (`#5140b8`, `#9d8df7`, `#15803d`/`#166534`, `#4ade80`, `#f4978e`, `#e05263`, smoked panes & crisp contrast-safe light badges).
- Implement `widgets.rs` helpers: `paint_glass_panel` (UV-aligned blurred backdrop + smoked translucent tint + `16px` rounded border), `pill_button`, `badge_pill`, `piece_visual_bars` (180 vertical piece stripes), `dual_speed_sparkline` (60s SVG-equivalent painted graph), and `speedtest_gauge` (180° arc + needle).

### Task 4: Replicate Full Beta UI (`src/ui/{mod.rs,topbar.rs,sidebar.rs,torrents_panel.rs,inspector.rs,views.rs,modals.rs}`)
- Remove Classic `v1.0` completely (`UiMode::Classic`, `Clásica` toggle); Beta `v1.1 Beta` is always active regardless of license tier.
- Build exact 1:1 Beta shell components:
  - `topbar.rs`: custom `app_logo` (`28x28`), `Torrent+`, `v1.1 Beta` pill, live `↓`/`↑` telemetry capsule, `+ .torrent`, `Magnet / URL`, `Carpeta | Cambiar`, `Pausar todo` / `Reanudar todo`, and `Oscuro | Blanco` toggle.
  - `sidebar.rs`: accent-normalized search box, `Descargas` (7 filters + count pills), `Herramientas` (8 tools; `Actualizar app` triggers modal; `Trackers` & `Versión` badges), and footer engine indicator (`aria2c C++`, port, peers, `Con amor de toddycl`).
  - `torrents_panel.rs`: category heading + count, queue search, 8-column `Ordenar` controls (`Cola`, `Nombre`, `Tamaño`, `Progreso`, `Bajada`, `Subida`, `ETA`, `Peers`), rich empty state with quick test presets (`Ubuntu`, `Big Buck Bunny`, `Sintel`), and rounded queue rows with semantic status pills, progress bar, aligned right columns, queue move arrows (`Queued`), and contextual row controls (no `Reanudar` on `Completed`).
  - `inspector.rs`: persistent bottom rounded glass card (`py-10` compact empty message when unselected, `250px` when active/expanded), `Archivos` first & default (`Abrir` with exec confirmation modal + native `Ver` preview modal for images + `Carpeta`), `Info` (`piece_visual_bars` + 3-column metrics + `Copiar Magnet` + `Re-anunciar`), `Peers` table, `Trackers` list, and `Velocidad` 60s dual chart.
  - `views.rs` & `modals.rs`: `Proceso en tiempo real`, `Crear .torrent`, `Test de Velocidad`, `Trackers`, `Velocidad Máxima`, `Guía (Léeme)`, `Versión` (`v0.1` -> `v1.0` -> `v1.1 Beta`), `AddTorrentModal`, `UpdaterModal`, `RemoveConfirmModal`, `ExecConfirmModal`, `ImagePreviewModal`.

### Task 5: Test, Package & Live Window Visual Verification
- Run `cargo test` and `cargo build --release`.
- Run `powershell -ExecutionPolicy Bypass -File scripts\package.ps1` cleanly to update `TorrentPlusApp.exe`, `release\TorrentPlus\TorrentPlus.exe`, `release\TorrentPlus-portable.zip`, and shortcut.
- Launch built `TorrentPlus` window, capture real screenshots in Dark and Light modes, inspect via `read_file` for visual alignment/contrast/clipping, fix any defects found, and confirm clean exit.
