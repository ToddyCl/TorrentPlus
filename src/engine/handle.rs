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
        self.speedtest
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn speedtest_progress(&self) -> SpeedtestProgress {
        self.speedtest_progress
            .read()
            .expect("speedtest_progress")
            .clone()
    }

    pub fn create_torrent_result(&self) -> Option<Result<CreateTorrentResult, String>> {
        self.create_result
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn clear_create_torrent_result(&self) {
        *self
            .create_result
            .write()
            .unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn snapshot(&self) -> DesktopStateSnapshot {
        self.state.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn take_notices(&self) -> Vec<EngineNotice> {
        std::mem::take(&mut *self.notices.write().unwrap_or_else(|e| e.into_inner()))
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
        Ok(service) => {
            // Marcar listo antes del primer refresco: si no, la UI cree que el
            // motor está caído durante el primer segundo.
            let mut guard = state.write().unwrap_or_else(|e| e.into_inner());
            guard.engine_ready = true;
            guard.engine_error = None;
            Some(service)
        }
        Err(error) => {
            push_error(&notices, &error);
            let mut guard = state.write().unwrap_or_else(|e| e.into_inner());
            guard.engine_ready = false;
            guard.engine_error = Some(error.to_string());
            None
        }
    };
    let mut last_refresh = Instant::now() - Duration::from_secs(1);
    let mut refresh_failures = 0u32;
    let mut creating = false;
    let (create_tx, create_worker_rx) =
        mpsc::channel::<(Result<CreateTorrentResult, String>, Vec<PathBuf>, bool)>();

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
                                    state.write().unwrap_or_else(|e| e.into_inner()).settings =
                                        next;
                                })
                        }
                    }
                    EngineCommand::RetryEngine => {
                        let dead = service.as_ref().is_none_or(|_| {
                            !state.read().unwrap_or_else(|e| e.into_inner()).engine_ready
                        });
                        if dead {
                            // Soltar el servicio muerto antes de recrearlo.
                            service = None;
                            match Aria2Service::start(config.clone()) {
                                Ok(s) => {
                                    {
                                        let mut guard =
                                            state.write().unwrap_or_else(|e| e.into_inner());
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
                                    let mut guard =
                                        state.write().unwrap_or_else(|e| e.into_inner());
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
                        if creating {
                            push_notice(
                                &notices,
                                false,
                                "Ya se está creando un torrent; esperá a que termine.".to_string(),
                            );
                            Ok(())
                        } else {
                            // Hashear cientos de GB tarda minutos: fuera del hilo del
                            // motor para que no se congelen refresco ni comandos.
                            creating = true;
                            let sources = options.sources.clone();
                            let tx = create_tx.clone();
                            thread::spawn(move || {
                                let result = super::create_torrent::create_torrent(options)
                                    .map_err(|error| error.to_string());
                                let _ = tx.send((result, sources, seed));
                            });
                            Ok(())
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
                        *speedtest.write().unwrap_or_else(|e| e.into_inner()) = None;
                        *speedtest_progress
                            .write()
                            .unwrap_or_else(|e| e.into_inner()) = SpeedtestProgress {
                            phase: super::speedtest::SpeedtestPhase::Connecting,
                            ..Default::default()
                        };
                        let speedtest_out = speedtest.clone();
                        let progress_out = speedtest_progress.clone();
                        let cancel_flag = speedtest_cancel.clone();
                        thread::spawn(move || {
                            let res = run_speedtest_with_progress(&cancel_flag, |prog| {
                                *progress_out.write().unwrap_or_else(|e| e.into_inner()) = prog;
                            });
                            if let Err(ref err) = res {
                                let mut p = progress_out.write().unwrap_or_else(|e| e.into_inner());
                                p.phase = super::speedtest::SpeedtestPhase::Error;
                                p.error = Some(err.to_string());
                            }
                            *speedtest_out.write().unwrap_or_else(|e| e.into_inner()) =
                                Some(res.map_err(|e| e.to_string()));
                        });
                        Ok(())
                    }
                    EngineCommand::CancelSpeedtest => {
                        speedtest_cancel.store(true, Ordering::SeqCst);
                        *speedtest_progress
                            .write()
                            .unwrap_or_else(|e| e.into_inner()) = SpeedtestProgress::default();
                        Ok(())
                    }
                    EngineCommand::Shutdown => Ok(()),
                };
                if let Err(error) = result {
                    push_error(&notices, &error);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        // Resultado del hashing de "Crear .torrent" (corre en otro hilo).
        while let Ok((result, sources, seed)) = create_worker_rx.try_recv() {
            creating = false;
            match result {
                Ok(created) => {
                    *create_result.write().unwrap_or_else(|e| e.into_inner()) =
                        Some(Ok(created.clone()));
                    push_notice(
                        &notices,
                        false,
                        format!(
                            "Torrent creado: {} · {} · {} piezas",
                            created.name, created.info_hash, created.total_pieces
                        ),
                    );
                    if seed {
                        let outcome = match service.as_mut() {
                            Some(s) => {
                                let target = sources
                                    .first()
                                    .and_then(|source| source.parent())
                                    .map(PathBuf::from);
                                std::fs::read(&created.output_path)
                                    .map_err(EngineError::from)
                                    .and_then(|bytes| {
                                        s.add_torrent_buffer_at(
                                            &created.name,
                                            &bytes,
                                            &created.output_path.to_string_lossy(),
                                            target,
                                        )
                                        .map(|_| ())
                                    })
                            }
                            None => {
                                push_notice(
                                    &notices,
                                    false,
                                    "Torrent creado, pero no se pudo sembrar porque falta aria2c."
                                        .to_string(),
                                );
                                Ok(())
                            }
                        };
                        if let Err(error) = outcome {
                            push_error(&notices, &error);
                        }
                    }
                }
                Err(message) => {
                    *create_result.write().unwrap_or_else(|e| e.into_inner()) =
                        Some(Err(message.clone()));
                    push_notice(
                        &notices,
                        true,
                        format!("No se pudo crear el torrent: {message}"),
                    );
                }
            }
            last_refresh = Instant::now() - Duration::from_secs(1);
        }

        if last_refresh.elapsed() >= Duration::from_secs(1) {
            if let Some(s) = service.as_mut() {
                match s.refresh_snapshot() {
                    Ok(snapshot) => {
                        refresh_failures = 0;
                        *state.write().unwrap_or_else(|e| e.into_inner()) = snapshot;
                    }
                    Err(error) => {
                        // Un fallo aislado no es motor caído: solo tras 2 seguidos.
                        refresh_failures += 1;
                        if refresh_failures >= 2 {
                            let mut guard = state.write().unwrap_or_else(|e| e.into_inner());
                            guard.engine_error = Some(error.to_string());
                            guard.engine_ready = false;
                        }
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
