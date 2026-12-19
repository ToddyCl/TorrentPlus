use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use tempfile::TempDir;
use torrent_plus::config::{AppSettings, MIN_CONCURRENT_DOWNLOADS as MIN};
use torrent_plus::engine::{
    Aria2Service, EngineConfig, RawAria2Item, RawAria2Peer, TorrentMeta, TorrentStatus,
    build_aria2_args, decode_hex_bitfield, extract_info_hash, get_display_name_from_input,
    is_previewable_image, is_risky_executable, map_aria2_status, map_torrent_item,
    normalize_es_text, now_millis,
};

fn raw(value: serde_json::Value) -> RawAria2Item {
    serde_json::from_value(value).expect("raw aria2 item")
}

fn test_settings(root: &std::path::Path) -> AppSettings {
    let mut settings = AppSettings::default_for(Some(root), None);
    settings.download_dir = root.join("downloads").to_string_lossy().into_owned();
    settings.auto_boost_trackers = false;
    settings
}

fn test_config(root: &std::path::Path) -> EngineConfig {
    EngineConfig {
        bin_path: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/aria2c.exe"),
        user_data_dir: root.join("data"),
        settings: test_settings(root),
    }
}

#[test]
fn extracts_info_hash_from_hex_and_base32_magnets() {
    let hex = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(
        extract_info_hash(&format!("magnet:?xt=urn:btih:{hex}")),
        Some(hex.to_string())
    );
    assert_eq!(
        extract_info_hash("magnet:?xt=urn:btih:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        Some("0000000000000000000000000000000000000000".to_string())
    );
    assert_eq!(extract_info_hash("not a torrent"), None);
}

#[test]
fn display_name_uses_magnet_dn_or_hash() {
    assert_eq!(
        get_display_name_from_input(
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Ubuntu+24.04"
        ),
        "Ubuntu 24.04"
    );
    assert!(
        get_display_name_from_input("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567")
            .starts_with("Torrent 0123456789")
    );
}

#[test]
fn aria2_args_keep_native_speed_tuning() {
    let root = PathBuf::from("C:\\TorrentPlusTest");
    let mut settings = test_settings(&root);
    settings.auto_boost_trackers = true;
    let args = build_aria2_args(
        &settings,
        &root,
        6800,
        "secret",
        54321,
        &["udp://tracker.example:1337".to_string()],
        1234,
    );
    let joined = args.join(" ");
    assert!(joined.contains("--split=32"));
    assert!(joined.contains("--bt-request-peer-speed-limit=250M"));
    assert!(joined.contains("--enable-dht=true"));
    assert!(joined.contains("--seed-time=0"));
    assert!(joined.contains("--stop-with-process=1234"));
    assert!(joined.contains("--bt-tracker=udp://tracker.example:1337"));
    assert!(joined.contains("--rpc-secret=secret"));
    assert!(args.iter().any(|arg| arg == &format!("--max-concurrent-downloads={MIN}")));
    assert!(joined.contains("--bt-max-peers=400"));
    assert!(!joined.contains("--socket-recv-buffer-size"));
}

#[test]
fn maps_download_progress_eta_and_files() {
    let now = now_millis();
    let item = raw(json!({
        "gid": "abc",
        "status": "active",
        "infoHash": "0123456789abcdef0123456789abcdef01234567",
        "totalLength": "200",
        "completedLength": "50",
        "uploadLength": "5",
        "downloadSpeed": "25",
        "uploadSpeed": "2",
        "connections": "4",
        "numSeeders": "3",
        "pieceLength": "100",
        "numPieces": "2",
        "dir": "C:\\downloads",
        "bittorrent": {"info": {"name": "ubuntu"}},
        "files": [{"path": "C:\\downloads\\ubuntu\\file.iso", "length": "200", "completedLength": "50"}]
    }));
    let mut settings = AppSettings::default();
    settings.download_dir = "C:\\downloads".to_string();
    let mut meta = TorrentMeta::new("Descarga", "C:\\downloads", "", now);
    let mapped = map_torrent_item(&item, &mut meta, 0, now, &settings);
    assert_eq!(mapped.status, TorrentStatus::Downloading);
    assert_eq!(mapped.name, "ubuntu");
    assert_eq!(mapped.progress, 0.25);
    assert_eq!(mapped.time_remaining, 6_000);
    assert_eq!(mapped.download_speed, 25);
    assert_eq!(mapped.files[0].progress, 0.25);
}

#[test]
fn maps_paused_error_metadata_seeding_and_completed_states() {
    let now = now_millis();
    let settings = AppSettings::default();
    let mut meta = TorrentMeta::new("Descarga", "C:\\downloads", "", now);

    let paused = raw(
        json!({"gid":"p", "status":"paused", "downloadSpeed":"100", "uploadSpeed":"50", "totalLength":"100", "completedLength":"20", "files":[]}),
    );
    let paused_item = map_torrent_item(&paused, &mut meta, 0, now, &settings);
    assert_eq!(paused_item.status, TorrentStatus::Paused);
    assert_eq!(paused_item.download_speed, 0);
    assert_eq!(paused_item.time_remaining, -1);

    let error = raw(
        json!({"gid":"e", "status":"error", "errorCode":"9", "errorMessage":"not enough disk space", "files":[]}),
    );
    assert_eq!(map_aria2_status(&error), TorrentStatus::Error);

    let metadata = raw(
        json!({"gid":"m", "status":"active", "totalLength":"0", "files":[{"path":"[METADATA]x", "length":"0", "completedLength":"0"}]}),
    );
    assert_eq!(map_aria2_status(&metadata), TorrentStatus::Metadata);

    let waiting = raw(json!({
        "gid": "w", "status": "waiting", "totalLength": "0",
        "files": [{"path": "[METADATA]pending"}]
    }));
    assert_eq!(map_aria2_status(&waiting), TorrentStatus::Queued);

    let seeding = raw(
        json!({"gid":"s", "status":"active", "seeder":"true", "totalLength":"100", "completedLength":"100", "files":[]}),
    );
    assert_eq!(map_aria2_status(&seeding), TorrentStatus::Seeding);

    let complete = raw(
        json!({"gid":"c", "status":"complete", "totalLength":"100", "completedLength":"100", "files":[]}),
    );
    assert_eq!(map_aria2_status(&complete), TorrentStatus::Completed);
}

fn serve_file(bytes: &'static [u8]) -> (String, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind test server");
    listener.set_nonblocking(true).expect("nonblocking");
    let url = format!("http://{}/file.bin", listener.local_addr().expect("addr"));
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !stop_thread.load(Ordering::SeqCst) && Instant::now() < deadline {
            let Ok((mut stream, _)) = listener.accept() else {
                thread::sleep(Duration::from_millis(20));
                continue;
            };
            let mut request = [0u8; 1024];
            let count = stream.read(&mut request).unwrap_or(0);
            let method = String::from_utf8_lossy(&request[..count]);
            let body: &[u8] = if method.starts_with("HEAD") {
                &[]
            } else {
                bytes
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(body);
        }
    });
    (url, stop)
}

#[test]
fn real_engine_runs_thirty_at_once_and_expands_queue_without_restart() {
    let root = TempDir::new().expect("temp root");
    // Keep the requests pending locally so no job finishes during the assertions.
    let listener = TcpListener::bind("127.0.0.1:0").expect("local server");
    let address = listener.local_addr().unwrap();
    let mut service = Aria2Service::start(test_config(root.path())).expect("start aria2");
    for index in 0..31 {
        service
            .add_magnet_or_url(&format!("http://{address}/{index}.bin"))
            .expect("queue download");
    }

    let wait_for_active = |expected: u64, service: &mut Aria2Service| {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let snapshot = service.refresh_snapshot().expect("snapshot");
            let queued = snapshot
                .torrents
                .iter()
                .filter(|item| item.status == TorrentStatus::Queued)
                .count();
            if snapshot.metrics.active_count == expected && queued == 31 - expected as usize {
                assert_eq!(snapshot.metrics.downloading_count, expected);
                return snapshot;
            }
            assert!(
                Instant::now() < deadline,
                "active={}, queued={queued}",
                snapshot.metrics.active_count
            );
            thread::sleep(Duration::from_millis(50));
        }
    };
    let mut settings = wait_for_active(30, &mut service).settings;
    settings.max_concurrent_downloads = 40;
    service.update_settings(settings).expect("apply live limit");
    let snapshot = wait_for_active(31, &mut service);
    assert_eq!(snapshot.settings.max_concurrent_downloads, 40);
    let saved = AppSettings::load(&root.path().join("data/settings.json"), None, None);
    assert_eq!(saved.max_concurrent_downloads, 40);
    service.shutdown();
}

#[test]
fn real_engine_downloads_and_persists_completed_item() {
    let root = TempDir::new().expect("temp root");
    let (url, stop) = serve_file(&[7u8; 1024]);
    let mut service = Aria2Service::start(test_config(root.path())).expect("start aria2");
    service.add_magnet_or_url(&url).expect("add http download");

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut completed = false;
    while Instant::now() < deadline {
        let snapshot = service.refresh_snapshot().expect("snapshot");
        if snapshot
            .torrents
            .iter()
            .any(|item| item.status == TorrentStatus::Completed && item.name == "file.bin")
        {
            completed = true;
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    assert!(completed, "download did not complete");
    assert!(root.path().join("downloads").join("file.bin").exists());
    service.shutdown();
    stop.store(true, Ordering::SeqCst);

    let completed_json = root.path().join("data").join("aria2-completed.json");
    assert!(completed_json.exists());
    let text = std::fs::read_to_string(completed_json).expect("read completed");
    assert!(text.contains("file.bin"));
}

#[test]
fn real_engine_pauses_resumes_and_removes_magnet() {
    let root = TempDir::new().expect("temp root");
    let mut service = Aria2Service::start(test_config(root.path())).expect("start aria2");
    let gid = service
        .add_magnet_or_url("magnet:?xt=urn:btih:0000000000000000000000000000000000000001&dn=Test")
        .expect("add magnet");

    service.pause_torrent(&gid).expect("pause");
    let paused = service.refresh_snapshot().expect("paused snapshot");
    assert_eq!(
        paused
            .torrents
            .iter()
            .find(|item| item.id == gid)
            .map(|item| item.status),
        Some(TorrentStatus::Paused)
    );

    service.resume_torrent(&gid).expect("resume");
    let resumed = service.refresh_snapshot().expect("resumed snapshot");
    assert_ne!(
        resumed
            .torrents
            .iter()
            .find(|item| item.id == gid)
            .map(|item| item.status),
        Some(TorrentStatus::Paused)
    );

    service.remove_torrent(&gid, false).expect("remove");
    let removed = service.refresh_snapshot().expect("removed snapshot");
    assert!(!removed.torrents.iter().any(|item| item.id == gid));
    service.shutdown();
}

#[test]
fn decodes_hex_bitfield_and_peer_availability() {
    let peers = vec![RawAria2Peer {
        seeder: "false".to_string(),
        bitfield: "4".to_string(),
        ..Default::default()
    }];
    let decoded = decode_hex_bitfield("8", 4, &peers);
    assert_eq!(decoded.completed_pieces, 1);
    assert_eq!(decoded.piece_segments.len(), 180);
    assert_eq!(decoded.availability_segments.len(), 180);
    assert!((decoded.availability - 0.5).abs() < 0.01);
    assert_eq!(decoded.piece_segments[0], 1.0);
    assert_eq!(decoded.piece_segments[45], 0.0);
    assert_eq!(decoded.availability_segments[45], 1.0);
}

#[test]
fn normalizes_spanish_accents_and_guards_executables() {
    assert_eq!(normalize_es_text("Velocidad Máxima"), "velocidad maxima");
    assert_eq!(normalize_es_text("Guía (Léeme)"), "guia (leeme)");
    assert!(is_risky_executable("C:\\Downloads\\setup.exe"));
    assert!(is_risky_executable("install.ps1"));
    assert!(!is_risky_executable("movie.mp4"));
    assert!(is_previewable_image("cover.JPG"));
    assert!(!is_previewable_image("video.mkv"));
}

#[test]
fn real_engine_reannounce_and_tracker_crud() {
    let root = TempDir::new().expect("temp root");
    let mut service = Aria2Service::start(test_config(root.path())).expect("start aria2");
    let gid = service
        .add_magnet_or_url(
            "magnet:?xt=urn:btih:0000000000000000000000000000000000000002&dn=TrackerTest",
        )
        .expect("add magnet");

    service.reannounce_torrent(&gid).expect("reannounce");
    service
        .add_tracker("udp://tracker.example.org:1337/announce")
        .expect("add custom");
    service
        .remove_tracker("udp://tracker.example.org:1337/announce")
        .expect("remove custom");
    service.reset_trackers().expect("reset");
    service.shutdown();
}

#[test]
fn real_engine_force_pauses_metadata_and_removes_completed_item() {
    let root = TempDir::new().expect("temp root");
    let (url, stop) = serve_file(&[9u8; 512]);
    let mut service = Aria2Service::start(test_config(root.path())).expect("start aria2");

    // 1. Force pause works immediately on a newly added magnet (Metadata state) and via pause_all
    let gid = service
        .add_magnet_or_url(
            "magnet:?xt=urn:btih:0000000000000000000000000000000000000003&dn=PauseMeta",
        )
        .expect("add magnet");
    service.pause_torrent(&gid).expect("force pause magnet");
    service.resume_torrent(&gid).expect("resume magnet");
    service.pause_all().expect("force pause all");

    // 2. Removing a Completed item (`done-...`) succeeds cleanly without RPC tellStatus failure
    service.add_magnet_or_url(&url).expect("add http item");
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut done_id = None;
    while Instant::now() < deadline {
        let snap = service.refresh_snapshot().expect("snapshot");
        if let Some(found) = snap
            .torrents
            .iter()
            .find(|item| item.status == TorrentStatus::Completed && item.name == "file.bin")
        {
            done_id = Some(found.id.clone());
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    let done_id = done_id.expect("completed item id");
    service
        .remove_torrent(&done_id, false)
        .expect("remove completed item");
    let after = service.refresh_snapshot().expect("after remove");
    assert!(!after.torrents.iter().any(|item| item.id == done_id));

    service.shutdown();
    stop.store(true, Ordering::SeqCst);
}

#[test]
fn real_engine_persists_paused_magnet_across_restart() {
    let root = TempDir::new().expect("temp root");
    let config = test_config(root.path());

    {
        let mut service = Aria2Service::start(config.clone()).expect("start aria2 first");
        let gid = service
            .add_magnet_or_url(
                "magnet:?xt=urn:btih:0000000000000000000000000000000000000004&dn=PersistMagnet",
            )
            .expect("add magnet");
        service.pause_torrent(&gid).expect("pause magnet");
        let paused = service.refresh_snapshot().expect("paused snapshot");
        assert_eq!(
            paused
                .torrents
                .iter()
                .find(|item| item.id == gid)
                .map(|item| item.status),
            Some(TorrentStatus::Paused)
        );
        service.shutdown();
    }

    let mut restarted = Aria2Service::start(config).expect("restart aria2");
    let snap = restarted.refresh_snapshot().expect("restarted snapshot");
    let item = snap
        .torrents
        .iter()
        .find(|item| item.info_hash == "0000000000000000000000000000000000000004")
        .expect("paused magnet restored after restart");
    assert_eq!(item.status, TorrentStatus::Paused);

    restarted
        .resume_torrent(&item.id)
        .expect("resume after restart");
    let resumed = restarted.refresh_snapshot().expect("resumed snapshot");
    assert_ne!(
        resumed
            .torrents
            .iter()
            .find(|t| t.id == item.id)
            .map(|t| t.status),
        Some(TorrentStatus::Paused)
    );
    restarted.shutdown();
}

#[test]
fn real_engine_persists_paused_torrent_file_across_restart() {
    let root = TempDir::new().expect("temp root");
    let source = root.path().join("source.bin");
    std::fs::write(&source, vec![5u8; 4096]).expect("write source");
    let torrent_out = root.path().join("sample.torrent");
    let created =
        torrent_plus::engine::create_torrent(torrent_plus::engine::CreateTorrentOptions {
            sources: vec![source],
            output_path: torrent_out.clone(),
            piece_length: 16 * 1024,
            trackers: vec![],
        })
        .expect("create torrent");
    let bytes = std::fs::read(&torrent_out).expect("read torrent bytes");
    let config = test_config(root.path());

    {
        let mut service = Aria2Service::start(config.clone()).expect("start aria2 first");
        let gid = service
            .add_torrent_buffer("sample", &bytes, &torrent_out.to_string_lossy())
            .expect("add torrent buffer");
        service.pause_torrent(&gid).expect("pause torrent");
        let paused = service.refresh_snapshot().expect("paused snapshot");
        assert_eq!(
            paused
                .torrents
                .iter()
                .find(|item| item.id == gid)
                .map(|item| item.status),
            Some(TorrentStatus::Paused)
        );
        service.shutdown();
    }

    let mut restarted = Aria2Service::start(config).expect("restart aria2");
    let snap = restarted.refresh_snapshot().expect("restarted snapshot");
    let item = snap
        .torrents
        .iter()
        .find(|item| item.info_hash == created.info_hash)
        .expect("paused .torrent restored after restart");
    assert_eq!(item.status, TorrentStatus::Paused);
    restarted.shutdown();
}
