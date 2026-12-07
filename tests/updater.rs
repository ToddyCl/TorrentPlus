use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use sha2::{Digest, Sha256};
use tempfile::TempDir;
use torrent_plus::updater::{
    UpdateManifest, check_for_update, check_github_release, download_and_verify,
    parse_github_release, parse_manifest,
};

fn server(body: Vec<u8>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}/update", listener.local_addr().expect("addr"));
    let handle = thread::spawn(move || {
        for _ in 0..1 {
            let Ok((mut stream, _)) = listener.accept() else {
                break;
            };
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(header.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    (url, handle)
}

#[test]
fn parses_valid_manifest_and_rejects_missing_fields() {
    let manifest = parse_manifest(
        r#"{"channel":"beta","version":"1.1.0-beta.1","url":"https://example.com/app.zip","sha256":"abc","notes":"beta","publishedAt":"2026-12-04","minVersion":"1.0.0"}"#,
    )
    .expect("manifest");
    assert_eq!(manifest.channel, "beta");
    assert_eq!(manifest.version, "1.1.0-beta.1");
    assert!(parse_manifest(r#"{"channel":"beta"}"#).is_err());
}

#[test]
fn rejects_http_manifest_urls() {
    assert!(check_for_update("http://example.com/updates.json").is_err());
}

#[test]
fn downloads_and_verifies_sha256() {
    let payload = b"torrent-plus-update".to_vec();
    let hash = hex::encode(Sha256::digest(&payload));
    let (url, handle) = server(payload.clone());
    let manifest = UpdateManifest {
        channel: "beta".to_string(),
        version: "1.1.0-beta.1".to_string(),
        url,
        sha256: hash,
        notes: String::new(),
        published_at: String::new(),
        min_version: String::new(),
    };
    let dir = TempDir::new().expect("temp");
    let path = download_and_verify(&manifest, dir.path()).expect("download");
    assert_eq!(std::fs::read(path).expect("read"), payload);
    handle.join().expect("server");
}

#[test]
fn rejects_bad_hash() {
    let (url, handle) = server(b"bad".to_vec());
    let manifest = UpdateManifest {
        channel: "beta".to_string(),
        version: "1.1.0-beta.1".to_string(),
        url,
        sha256: "00".repeat(32),
        notes: String::new(),
        published_at: String::new(),
        min_version: String::new(),
    };
    let dir = TempDir::new().expect("temp");
    assert!(download_and_verify(&manifest, dir.path()).is_err());
    handle.join().expect("server");
}

#[test]
fn github_release_detects_newer_version_and_picks_verified_exe() {
    let payload = r#"{
        "tag_name": "v1.2.0",
        "name": "Torrent+ 1.2.0",
        "body": "Mejoras de velocidad",
        "html_url": "https://github.com/example/TorrentPlus/releases/tag/v1.2.0",
        "published_at": "2026-12-06T05:00:00Z",
        "draft": false,
        "assets": [
            {
                "name": "Torrent+.exe",
                "browser_download_url": "https://github.com/example/TorrentPlus/releases/download/v1.2.0/Torrent+.exe",
                "digest": "sha256:1111111111111111111111111111111111111111111111111111111111111111"
            },
            {
                "name": "Torrent+-portable.zip",
                "browser_download_url": "https://github.com/example/TorrentPlus/releases/download/v1.2.0/Torrent+-portable.zip",
                "digest": "sha256:2222222222222222222222222222222222222222222222222222222222222222"
            }
        ]
    }"#;
    let manifest = parse_github_release(payload, "1.1.0")
        .expect("parse")
        .expect("newer release");
    assert_eq!(manifest.channel, "github");
    assert_eq!(manifest.version, "v1.2.0");
    assert_eq!(
        manifest.url,
        "https://github.com/example/TorrentPlus/releases/download/v1.2.0/Torrent+.exe"
    );
    assert_eq!(manifest.sha256, "1".repeat(64));
    assert_eq!(manifest.notes, "Mejoras de velocidad");
}

#[test]
fn github_release_ignores_assets_without_digest() {
    let payload = r#"{
        "tag_name": "v1.2.0",
        "name": "Torrent+ 1.2.0",
        "html_url": "https://github.com/example/TorrentPlus/releases/tag/v1.2.0",
        "draft": false,
        "assets": [
            {
                "name": "Torrent+.exe",
                "browser_download_url": "https://github.com/example/TorrentPlus/releases/download/v1.2.0/Torrent+.exe"
            }
        ]
    }"#;
    let manifest = parse_github_release(payload, "1.1.0")
        .expect("parse")
        .expect("newer release");
    // Sin digest no se descarga nada: queda el enlace a la página del release.
    assert_eq!(
        manifest.url,
        "https://github.com/example/TorrentPlus/releases/tag/v1.2.0"
    );
    assert!(manifest.sha256.is_empty());
}

#[test]
fn github_release_falls_back_to_zip_when_no_exe_asset() {
    let payload = r#"{
        "tag_name": "v1.2.0",
        "name": "Torrent+ 1.2.0",
        "html_url": "https://github.com/example/TorrentPlus/releases/tag/v1.2.0",
        "draft": false,
        "assets": [
            {
                "name": "TorrentPlus-1.2.0-win64.zip",
                "browser_download_url": "https://github.com/example/TorrentPlus/releases/download/v1.2.0/TorrentPlus-1.2.0-win64.zip",
                "digest": "sha256:3333333333333333333333333333333333333333333333333333333333333333"
            },
            {
                "name": "TorrentPlus-Norton-FalsoPositivo.zip",
                "browser_download_url": "https://github.com/example/TorrentPlus/releases/download/v1.2.0/TorrentPlus-Norton-FalsoPositivo.zip"
            }
        ]
    }"#;
    let manifest = parse_github_release(payload, "1.1.0")
        .expect("parse")
        .expect("newer release");
    assert!(manifest.url.ends_with("TorrentPlus-1.2.0-win64.zip"));
    assert_eq!(manifest.sha256, "3".repeat(64));
}

#[test]
fn swap_binary_replaces_exe_and_restores_on_failure() {
    let dir = TempDir::new().expect("temp");
    let current = dir.path().join("app.exe");
    let downloaded = dir.path().join("new.exe");
    std::fs::write(&current, b"viejo").expect("write current");
    std::fs::write(&downloaded, b"nuevo").expect("write new");
    torrent_plus::updater::swap_binary(&current, &downloaded).expect("swap");
    assert_eq!(std::fs::read(&current).expect("read"), b"nuevo");
    assert_eq!(
        std::fs::read(current.with_extension("old.exe")).expect("backup"),
        b"viejo"
    );

    // Si la descarga desapareció, no se pierde el ejecutable original.
    std::fs::remove_file(&downloaded).expect("remove new");
    assert!(torrent_plus::updater::swap_binary(&current, &downloaded).is_err());
    assert_eq!(std::fs::read(&current).expect("read"), b"nuevo");
}

#[test]
fn github_release_returns_none_when_same_or_older_version() {
    let payload = r#"{
        "tag_name": "v1.1.0",
        "name": "Torrent+ 1.1.0",
        "html_url": "https://github.com/example/TorrentPlus/releases/tag/v1.1.0",
        "draft": false,
        "assets": []
    }"#;
    assert!(
        parse_github_release(payload, "1.1.0")
            .expect("parse")
            .is_none()
    );
    assert!(
        parse_github_release(payload, "1.2.0")
            .expect("parse")
            .is_none()
    );
}

#[test]
fn github_release_skips_when_repo_is_empty() {
    assert!(
        check_github_release("", "1.1.0")
            .expect("empty repo")
            .is_none()
    );
    assert!(
        check_github_release("invalid-repo-no-slash", "1.1.0")
            .expect("invalid repo")
            .is_none()
    );
}
