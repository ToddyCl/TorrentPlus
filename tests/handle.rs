use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;
use torrent_plus::config::AppSettings;
use torrent_plus::engine::{EngineCommand, EngineConfig, EngineHandle};

#[test]
fn background_engine_updates_snapshot_without_blocking_caller() {
    let root = TempDir::new().expect("temp");
    let mut settings = AppSettings::default_for(Some(root.path()), None);
    settings.download_dir = root.path().join("downloads").to_string_lossy().into_owned();
    settings.auto_boost_trackers = false;
    let handle = EngineHandle::start(EngineConfig {
        bin_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/aria2c.exe"),
        user_data_dir: root.path().join("data"),
        settings,
    });

    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if handle.snapshot().engine_ready {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(handle.snapshot().engine_ready);

    handle.send(EngineCommand::Add(
        "magnet:?xt=urn:btih:0000000000000000000000000000000000000002&dn=Background".to_string(),
    ));
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if handle
            .snapshot()
            .torrents
            .iter()
            .any(|item| item.name == "Background")
        {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert!(
        handle
            .snapshot()
            .torrents
            .iter()
            .any(|item| item.name == "Background")
    );
    handle.shutdown();
}

#[test]
fn handle_stays_alive_when_aria2_is_missing() {
    let root = TempDir::new().expect("temp");
    let data_dir = root.path().join("data");
    let mut settings = AppSettings::default_for(Some(root.path()), None);
    settings.download_dir = root.path().join("downloads").to_string_lossy().into_owned();
    let handle = EngineHandle::start(EngineConfig {
        bin_path: root.path().join("missing-aria2c.exe"),
        user_data_dir: data_dir.clone(),
        settings: settings.clone(),
    });

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if handle.snapshot().engine_error.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let snap = handle.snapshot();
    assert!(!snap.engine_ready);
    assert!(snap.engine_error.is_some());

    let mut updated = settings.clone();
    updated.max_conns = 150;
    handle.send(EngineCommand::UpdateSettings(updated));

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if handle.snapshot().settings.max_conns == 150 && data_dir.join("settings.json").exists() {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(handle.snapshot().settings.max_conns, 150);
    assert!(data_dir.join("settings.json").exists());

    handle.send(EngineCommand::CancelSpeedtest);
    handle.send(EngineCommand::RetryEngine);

    let mut updated_again = settings;
    updated_again.max_conns = 250;
    handle.send(EngineCommand::UpdateSettings(updated_again));

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if handle.snapshot().settings.max_conns == 250 {
            break;
        }
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(handle.snapshot().settings.max_conns, 250);
    assert!(!handle.snapshot().engine_ready);
    assert!(handle.snapshot().engine_error.is_some());

    handle.shutdown();
}
