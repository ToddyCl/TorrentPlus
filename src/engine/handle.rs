use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::AppSettings;

use super::create_torrent::{CreateTorrentOptions, CreateTorrentResult};
use super::service::{Aria2Service, EngineConfig};
use super::speedtest::{SpeedtestProgress, SpeedtestResult, run_speedtest_with_progress};
use super::types::{DesktopStateSnapshot, EngineError};

#[derive(Debug, Clone)]
pub enum EngineCommand {
    Add(String),
    AddTorrentFile(PathBuf),
    SetSelected(Option<String>),
    Pause(String),
    Resume(String),
    Reannounce(String),
    MoveQueue(String, i32),
    PauseAll,
    ResumeAll,
    Remove(String, bool),
    UpdateSettings(AppSettings),
    RetryEngine,
    CreateTorrent(CreateTorrentOptions, bool),
    AddTracker(String),
    ToggleTracker(String),
    TestTracker(String),
    TestAllTrackers,
    RemoveTracker(String),
    ResetTrackers,
    RefreshBestTrackers,
    Speedtest,
    CancelSpeedtest,
    Shutdown,
}

#[derive(Debug, Clone)]
pub struct EngineNotice {
    pub error: bool,
    pub message: String,
}

#[derive(Clone)]
pub struct EngineHandle {
    tx: Sender<EngineCommand>,
    state: Arc<RwLock<DesktopStateSnapshot>>,
    notices: Arc<RwLock<Vec<EngineNotice>>>,
    speedtest: Arc<RwLock<Option<Result<SpeedtestResult, String>>>>,
    speedtest_progress: Arc<RwLock<SpeedtestProgress>>,
    speedtest_cancel: Arc<AtomicBool>,
    create_result: Arc<RwLock<Option<Result<CreateTorrentResult, String>>>>,
    shutdown: Arc<AtomicBool>,
}

impl EngineHandle {
    pub fn start(config: EngineConfig) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(RwLock::new(DesktopStateSnapshot {
            settings: config.settings.clone(),
            ..Default::default()
        }));
        let notices = Arc::new(RwLock::new(Vec::new()));
        let speedtest = Arc::new(RwLock::new(None));
        let speedtest_progress = Arc::new(RwLock::new(SpeedtestProgress::default()));
        let speedtest_cancel = Arc::new(AtomicBool::new(false));
        let create_result = Arc::new(RwLock::new(None));
        let shutdown = Arc::new(AtomicBool::new(false));
        let handle = Self {
            tx,
            state: state.clone(),
            notices: notices.clone(),
            speedtest: speedtest.clone(),
            speedtest_progress: speedtest_progress.clone(),
            speedtest_cancel: speedtest_cancel.clone(),
            create_result: create_result.clone(),
            shutdown: shutdown.clone(),
        };
        thread::spawn(move || {
            engine_thread(
                config,
                rx,
                state,
                notices,
                speedtest,
                speedtest_progress,
                speedtest_cancel,
                create_result,
                shutdown,
            );
        });
        handle
    }

    pub fn speedtest_result(&self) -> Option<Result<SpeedtestResult, String>> {
        self.speedtest.read().expect("speedtest").clone()
    }

    pub fn speedtest_progress(&self) -> SpeedtestProgress {
        self.speedtest_progress
            .read()
            .expect("speedtest_progress")
            .clone()
    }

    pub fn create_torrent_result(&self) -> Option<Result<CreateTorrentResult, String>> {
        self.create_result.read().expect("create_result").clone()
    }

    pub fn clear_create_torrent_result(&self) {
        *self.create_result.write().expect("create_result") = None;
    }

    pub fn snapshot(&self) -> DesktopStateSnapshot {
        self.state.read().expect("engine state").clone()
    }

    pub fn take_notices(&self) -> Vec<EngineNotice> {
        std::mem::take(&mut *self.notices.write().expect("notices"))
    }

    pub fn send(&self, command: EngineCommand) {
        let _ = self.tx.send(command);
    }

    pub fn command_sender(&self) -> Sender<EngineCommand> {
        self.tx.clone()
    }

    pub fn shutdown(&self) {
        self.speedtest_cancel.store(true, Ordering::SeqCst);
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = self.tx.send(EngineCommand::Shutdown);
    }
}

fn push_notice(notices: &Arc<RwLock<Vec<EngineNotice>>>, error: bool, message: String) {
    notices
        .write()
        .expect("notices")
        .push(EngineNotice { error, message });
}

fn push_error(notices: &Arc<RwLock<Vec<EngineNotice>>>, error: &EngineError) {
    push_notice(notices, true, error.to_string());
}

fn not_ready_err(state: &Arc<RwLock<DesktopStateSnapshot>>) -> EngineError {
    let detail = state
        .read()
        .expect("engine state")
        .engine_error
        .clone()
        .unwrap_or_else(|| "El motor aria2 no está disponible.".to_string());
    EngineError::NotReady(detail)
}

#[allow(clippy::too_many_arguments)]
fn engine_thread(
    mut config: EngineConfig,
    rx: Receiver<EngineCommand>,
    state: Arc<RwLock<DesktopStateSnapshot>>,
    notices: Arc<RwLock<Vec<EngineNotice>>>,
    speedtest: Arc<RwLock<Option<Result<SpeedtestResult, String>>>>,
    speedtest_progress: Arc<RwLock<SpeedtestProgress>>,
    speedtest_cancel: Arc<AtomicBool>,
    create_result: Arc<RwLock<Option<Result<CreateTorrentResult, String>>>>,
    shutdown: Arc<AtomicBool>,
) {
    let mut service: Option<Aria2Service> = match Aria2Service::start(config.clone()) {
        Ok(service) => Some(service),
        Err(error) => {
            push_error(&notices, &error);
            let mut guard = state.write().expect("engine state");
            guard.engine_ready = false;
            guard.engine_error = Some(error.to_string());
            None
        }
    };
    let mut last_refresh = Instant::now() - Duration::from_secs(1);

    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(command) => {
                if matches!(command, EngineCommand::Shutdown) || shutdown.load(Ordering::SeqCst) {
                    break;
                }
                let result = match command {
                    EngineCommand::Add(input) => match service.as_mut() {
                        Some(s) => s.add_magnet_or_url(&input).map(|_| ()),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::AddTorrentFile(path) => match service.as_mut() {
                        Some(s) => {
                            let name = path
                                .file_stem()
                                .and_then(|name| name.to_str())
                                .unwrap_or("Descarga Torrent")
                                .to_string();
                            std::fs::read(&path)
                                .map_err(EngineError::from)
                                .and_then(|bytes| {
                                    s.add_torrent_buffer(&name, &bytes, &path.to_string_lossy())
                                })
                                .map(|_| ())
                        }
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::SetSelected(gid) => {
                        if let Some(s) = service.as_mut() {
                            s.set_selected_torrent(gid);
                        }
                        Ok(())
                    }
                    EngineCommand::Pause(gid) => match service.as_mut() {
                        Some(s) => s.pause_torrent(&gid),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::Resume(gid) => match service.as_mut() {
                        Some(s) => s.resume_torrent(&gid),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::Reannounce(gid) => match service.as_mut() {
                        Some(s) => s.reannounce_torrent(&gid).map(|_| {
                            push_notice(
                                &notices,
                                false,
                                "Re-anuncio enviado a trackers y peers.".to_string(),
                            );
                        }),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::MoveQueue(gid, delta) => match service.as_mut() {
                        Some(s) => s.move_queue(&gid, delta),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::PauseAll => match service.as_mut() {
                        Some(s) => s.pause_all(),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::ResumeAll => match service.as_mut() {
                        Some(s) => s.resume_all(),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::Remove(gid, delete_files) => match service.as_mut() {
                        Some(s) => s.remove_torrent(&gid, delete_files),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::UpdateSettings(settings) => {
                        if let Some(s) = service.as_mut() {
                            let res = s.update_settings(settings.clone());
                            if res.is_ok() {
                                config.settings = settings;
                            }
                            res
                        } else {
                            let mut next = settings;
                            next.normalize(None, None);
                            next.save(&config.user_data_dir.join("settings.json"))
                                .map_err(EngineError::from)
                                .map(|_| {
                                    config.settings = next.clone();
                                    state.write().expect("engine state").settings = next;
                                })
                        }
                    }
                    EngineCommand::RetryEngine => {
                        let dead = service
                            .as_ref()
                            .is_none_or(|_| !state.read().expect("engine state").engine_ready);
                        if dead {
                            // Soltar el servicio muerto antes de recrearlo.
                            service = None;
                            match Aria2Service::start(config.clone()) {
                                Ok(s) => {
                                    {
                                        let mut guard = state.write().expect("engine state");
                                        guard.engine_error = None;
                                        guard.engine_ready = true;
                                    }
                                    service = Some(s);
                                    push_notice(
                                        &notices,
                                        false,
                                        "Motor aria2 iniciado correctamente.".to_string(),
                                    );
                                    Ok(())
                                }
                                Err(error) => {
                                    let mut guard = state.write().expect("engine state");
                                    guard.engine_ready = false;
                                    guard.engine_error = Some(error.to_string());
                                    Err(error)
                                }
                            }
                        } else {
                            Ok(())
                        }
                    }
                    EngineCommand::CreateTorrent(options, seed) => {
                        let sources = options.sources.clone();
                        match super::create_torrent::create_torrent(options.clone()) {
                            Ok(result) => {
                                *create_result.write().expect("create_result") =
                                    Some(Ok(result.clone()));
                                push_notice(
                                    &notices,
                                    false,
                                    format!(
                                        "Torrent creado: {} · {} · {} piezas",
                                        result.name, result.info_hash, result.total_pieces
                                    ),
                                );
                                if seed {
                                    if let Some(s) = service.as_mut() {
                                        let target = sources
                                            .first()
                                            .and_then(|source| source.parent())
                                            .map(PathBuf::from);
                                        std::fs::read(&result.output_path)
                                            .map_err(EngineError::from)
                                            .and_then(|bytes| {
                                                s.add_torrent_buffer_at(
                                                    &result.name,
                                                    &bytes,
                                                    &result.output_path.to_string_lossy(),
                                                    target,
                                                )
                                            })
                                            .map(|_| ())
                                    } else {
                                        push_notice(
                                            &notices,
                                            false,
                                            "Torrent creado, pero no se pudo sembrar porque falta aria2c."
                                                .to_string(),
                                        );
                                        Ok(())
                                    }
                                } else {
                                    Ok(())
                                }
                            }
                            Err(error) => {
                                *create_result.write().expect("create_result") =
                                    Some(Err(error.to_string()));
                                Err(error)
                            }
                        }
                    }
                    EngineCommand::AddTracker(url) => match service.as_mut() {
                        Some(s) => s.add_tracker(&url),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::ToggleTracker(url) => match service.as_mut() {
                        Some(s) => s.toggle_tracker(&url),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::TestTracker(url) => match service.as_mut() {
                        Some(s) => s.test_tracker(&url),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::TestAllTrackers => match service.as_mut() {
                        Some(s) => {
                            let online = s.test_all_trackers();
                            push_notice(
                                &notices,
                                false,
                                format!("Prueba completada: {online} trackers en línea."),
                            );
                            Ok(())
                        }
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::RemoveTracker(url) => match service.as_mut() {
                        Some(s) => s.remove_tracker(&url),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::ResetTrackers => match service.as_mut() {
                        Some(s) => s.reset_trackers().map(|_| {
                            push_notice(
                                &notices,
                                false,
                                "Trackers predeterminados restaurados.".to_string(),
                            );
                        }),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::RefreshBestTrackers => match service.as_mut() {
                        Some(s) => s.refresh_best_trackers().map(|added| {
                            push_notice(
                                &notices,
                                false,
                                format!(
                                    "Se importaron {added} trackers públicos de alto rendimiento."
                                ),
                            );
                        }),
                        None => Err(not_ready_err(&state)),
                    },
                    EngineCommand::Speedtest => {
                        speedtest_cancel.store(false, Ordering::SeqCst);
                        *speedtest.write().expect("speedtest") = None;
                        *speedtest_progress.write().expect("speedtest_progress") =
                            SpeedtestProgress {
                                phase: super::speedtest::SpeedtestPhase::Connecting,
                                ..Default::default()
                            };
                        let speedtest_out = speedtest.clone();
                        let progress_out = speedtest_progress.clone();
                        let cancel_flag = speedtest_cancel.clone();
                        thread::spawn(move || {
                            let res = run_speedtest_with_progress(&cancel_flag, |prog| {
                                *progress_out.write().expect("speedtest_progress") = prog;
                            });
                            if let Err(ref err) = res {
                                let mut p = progress_out.write().expect("speedtest_progress");
                                p.phase = super::speedtest::SpeedtestPhase::Error;
                                p.error = Some(err.to_string());
                            }
                            *speedtest_out.write().expect("speedtest") =
                                Some(res.map_err(|e| e.to_string()));
                        });
                        Ok(())
                    }
                    EngineCommand::CancelSpeedtest => {
                        speedtest_cancel.store(true, Ordering::SeqCst);
                        *speedtest_progress.write().expect("speedtest_progress") =
                            SpeedtestProgress::default();
                        Ok(())
                    }
                    EngineCommand::Shutdown => Ok(()),
                };
                if let Err(error) = result {
                    push_error(&notices, &error);
                }
                last_refresh = Instant::now() - Duration::from_secs(1);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if last_refresh.elapsed() >= Duration::from_secs(1) {
            if let Some(s) = service.as_mut() {
                match s.refresh_snapshot() {
                    Ok(snapshot) => {
                        *state.write().expect("engine state") = snapshot;
                    }
                    Err(error) => {
                        let mut guard = state.write().expect("engine state");
                        // aria2 puede seguir vivo con un fallo puntual; solo se marca
                        // caído si el refresco falla de forma persistente al reintentar.
                        guard.engine_error = Some(error.to_string());
                        guard.engine_ready = false;
                    }
                }
            }
            last_refresh = Instant::now();
        }
    }
    if let Some(mut s) = service {
        s.shutdown();
    }
}
