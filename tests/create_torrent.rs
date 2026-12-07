use std::fs;

use tempfile::TempDir;
use torrent_plus::engine::{CreateTorrentOptions, create_torrent, parse_torrent};

#[test]
fn creates_single_file_torrent_with_real_infohash() {
    let root = TempDir::new().expect("temp");
    let source = root.path().join("ubuntu.iso");
    fs::write(&source, vec![7u8; 1024]).expect("source");
    let output = root.path().join("ubuntu.torrent");
    let result = create_torrent(CreateTorrentOptions {
        sources: vec![source],
        output_path: output.clone(),
        piece_length: 16 * 1024,
        trackers: vec!["udp://tracker.example:1337".to_string()],
    })
    .expect("create torrent");

    assert_eq!(result.total_size, 1024);
    assert_eq!(result.total_pieces, 1);
    assert_eq!(result.info_hash.len(), 40);
    assert!(result.magnet_uri.contains(&result.info_hash));
    assert!(result.magnet_uri.contains("ubuntu.iso"));

    let bytes = fs::read(output).expect("read torrent");
    let parsed = parse_torrent(&bytes).expect("parse torrent");
    assert_eq!(parsed.info_hash, result.info_hash);
    assert_eq!(parsed.name, "ubuntu.iso");
    assert_eq!(parsed.total_size, 1024);
    assert!(parsed.is_single_file);
}

#[test]
fn creates_multifile_torrent_with_relative_paths() {
    let root = TempDir::new().expect("temp");
    let package = root.path().join("package");
    fs::create_dir_all(package.join("data")).expect("data");
    fs::write(package.join("a.bin"), vec![1u8; 300]).expect("a");
    fs::write(package.join("data").join("b.bin"), vec![2u8; 200]).expect("b");
    let output = root.path().join("package.torrent");
    let result = create_torrent(CreateTorrentOptions {
        sources: vec![package],
        output_path: output.clone(),
        piece_length: 16 * 1024,
        trackers: vec![],
    })
    .expect("create torrent");

    assert_eq!(result.total_size, 500);
    assert_eq!(result.total_pieces, 1);
    let parsed = parse_torrent(&fs::read(output).expect("read")).expect("parse");
    assert_eq!(parsed.name, "package");
    assert!(!parsed.is_single_file);
    assert!(parsed.files.iter().any(|path| path.contains("a.bin")));
    assert!(parsed.files.iter().any(|path| path.contains("b.bin")));
}
