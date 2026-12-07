use std::path::{Path, PathBuf};

use crate::config::AppSettings;

use super::helpers::{format_aria2_error_message, now_millis, parse_u64};
use super::types::{
    RawAria2Item, RawAria2Peer, TorrentFileItem, TorrentItem, TorrentMeta, TorrentPeerItem,
    TorrentStatus,
};

pub const PIECE_SEGMENT_COUNT: usize = 180;

#[derive(Debug, Clone, Default)]
pub struct BitfieldStats {
    pub completed_pieces: u64,
    pub piece_segments: Vec<f64>,
    pub availability_segments: Vec<f64>,
    pub availability: f64,
}

#[inline]
fn bit_at(bytes: &[u8], index: usize) -> bool {
    let byte_idx = index >> 3;
    if byte_idx >= bytes.len() {
        return false;
    }
    let mask = 1u8 << (7 - (index & 7));
    (bytes[byte_idx] & mask) != 0
}

fn decode_hex_bytes(hex_str: &str) -> Vec<u8> {
    let trimmed = hex_str.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let normalized = if trimmed.len() % 2 == 1 {
        format!("{trimmed}0")
    } else {
        trimmed.to_string()
    };
    hex::decode(normalized).unwrap_or_default()
}

pub fn decode_hex_bitfield(
    hex_str: &str,
    total_pieces: usize,
    peers: &[RawAria2Peer],
) -> BitfieldStats {
    if total_pieces == 0 {
        return BitfieldStats {
            completed_pieces: 0,
            piece_segments: vec![0.0; PIECE_SEGMENT_COUNT],
            availability_segments: vec![0.0; PIECE_SEGMENT_COUNT],
            availability: 0.0,
        };
    }

    let local_bytes = decode_hex_bytes(hex_str);
    let mut peer_seeder_count = 0u64;
    let mut non_seeder_bitfields: Vec<Vec<u8>> = Vec::new();
    for peer in peers {
        if peer.seeder == "true" {
            peer_seeder_count += 1;
        } else if !peer.bitfield.is_empty() {
            let bytes = decode_hex_bytes(&peer.bitfield);
            if !bytes.is_empty() {
                non_seeder_bitfields.push(bytes);
            }
        }
    }

    let mut bucket_totals = vec![0usize; PIECE_SEGMENT_COUNT];
    let mut bucket_done = vec![0usize; PIECE_SEGMENT_COUNT];
    let mut bucket_avail = vec![0usize; PIECE_SEGMENT_COUNT];
    let mut completed_pieces = 0u64;
    let mut total_copies = 0.0f64;

    for piece_idx in 0..total_pieces {
        let seg = ((piece_idx * PIECE_SEGMENT_COUNT) / total_pieces).min(PIECE_SEGMENT_COUNT - 1);
        bucket_totals[seg] += 1;
        let has_local = bit_at(&local_bytes, piece_idx);
        if has_local {
            completed_pieces += 1;
            bucket_done[seg] += 1;
        }
        let mut copies = u64::from(has_local) + peer_seeder_count;
        for peer_bytes in &non_seeder_bitfields {
            if bit_at(peer_bytes, piece_idx) {
                copies += 1;
            }
        }
        if copies > 0 {
            bucket_avail[seg] += 1;
            total_copies += copies as f64;
        }
    }

    let mut piece_segments = vec![0.0; PIECE_SEGMENT_COUNT];
    let mut availability_segments = vec![0.0; PIECE_SEGMENT_COUNT];
    for i in 0..PIECE_SEGMENT_COUNT {
        let denom = bucket_totals[i] as f64;
        if denom > 0.0 {
            piece_segments[i] = bucket_done[i] as f64 / denom;
            availability_segments[i] = bucket_avail[i] as f64 / denom;
        }
    }

    BitfieldStats {
        completed_pieces,
        piece_segments,
        availability_segments,
        availability: total_copies / total_pieces as f64,
    }
}

fn map_peers(peers: &[RawAria2Peer], total_pieces: usize) -> Vec<TorrentPeerItem> {
    peers
        .iter()
        .enumerate()
        .map(|(idx, peer)| {
            let progress = if peer.seeder == "true" {
                1.0
            } else if total_pieces > 0 && !peer.bitfield.is_empty() {
                let bytes = decode_hex_bytes(&peer.bitfield);
                let set_bits: usize = bytes.iter().map(|b| b.count_ones() as usize).sum();
                (set_bits as f64 / total_pieces as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            TorrentPeerItem {
                id: if peer.peer_id.is_empty() {
                    format!("{}:{}:{idx}", peer.ip, peer.port)
                } else {
                    peer.peer_id.clone()
                },
                address: if peer.port.is_empty() {
                    peer.ip.clone()
                } else {
                    format!("{}:{}", peer.ip, peer.port)
                },
                kind: if peer.seeder == "true" {
                    "Seed BT".to_string()
                } else {
                    "Peer BT".to_string()
                },
                downloaded: 0,
                uploaded: 0,
                download_speed: parse_u64(&peer.download_speed),
                upload_speed: parse_u64(&peer.upload_speed),
                progress,
                peer_choking: peer.peer_choking == "true",
                am_choking: peer.am_choking == "true",
            }
        })
        .collect()
}

pub fn map_aria2_status(item: &RawAria2Item) -> TorrentStatus {
    let total = parse_u64(&item.total_length);
    let completed = parse_u64(&item.completed_length);
    let first_file = item
        .files
        .first()
        .map(|file| file.path.as_str())
        .unwrap_or("");
    let is_done_by_bytes = total > 0 && completed >= total;

    if item.status == "error" {
        TorrentStatus::Error
    } else if item.status == "paused" {
        TorrentStatus::Paused
    } else if item.status == "complete" {
        TorrentStatus::Completed
    } else if is_done_by_bytes && item.seeder == "true" {
        TorrentStatus::Seeding
    } else if total == 0 || first_file.starts_with("[METADATA]") {
        TorrentStatus::Metadata
    } else if item.status == "waiting" {
        TorrentStatus::Queued
    } else {
        TorrentStatus::Downloading
    }
}

pub fn map_torrent_item(
    item: &RawAria2Item,
    meta: &mut TorrentMeta,
    queue_index: usize,
    now: u64,
    settings: &AppSettings,
) -> TorrentItem {
    map_torrent_item_with_peers(item, meta, queue_index, now, settings, &[])
}

pub fn map_torrent_item_with_peers(
    item: &RawAria2Item,
    meta: &mut TorrentMeta,
    queue_index: usize,
    now: u64,
    settings: &AppSettings,
    raw_peers: &[RawAria2Peer],
) -> TorrentItem {
    let total = parse_u64(&item.total_length);
    let completed = parse_u64(&item.completed_length);
    let uploaded = parse_u64(&item.upload_length);
    let download_speed = parse_u64(&item.download_speed);
    let upload_speed = parse_u64(&item.upload_speed);
    let piece_length = parse_u64(&item.piece_length);
    let total_pieces = parse_u64(&item.num_pieces);
    let info_hash = item.info_hash.to_lowercase();
    let status = map_aria2_status(item);
    let done = matches!(status, TorrentStatus::Seeding | TorrentStatus::Completed);
    let paused = status == TorrentStatus::Paused;
    let queued = status == TorrentStatus::Queued;

    let first_file_path = item
        .files
        .first()
        .map(|file| file.path.clone())
        .unwrap_or_default();
    let valid_first_file = if first_file_path.starts_with("[METADATA]") {
        ""
    } else {
        first_file_path.as_str()
    };
    let bt_name = item
        .bittorrent
        .as_ref()
        .and_then(|bt| bt.info.as_ref())
        .map(|info| info.name.clone())
        .unwrap_or_default();
    let name = if !bt_name.is_empty() {
        bt_name.clone()
    } else if !valid_first_file.is_empty() {
        Path::new(valid_first_file)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&meta.fallback_name)
            .to_string()
    } else if !meta.fallback_name.is_empty() {
        meta.fallback_name.clone()
    } else if !info_hash.is_empty() {
        format!("Torrent {}", &info_hash[..10])
    } else {
        format!("Torrent {}", item.gid)
    };

    if matches!(status, TorrentStatus::Downloading | TorrentStatus::Metadata) {
        let delta = now.saturating_sub(meta.last_tick_at);
        if delta > 0 && delta < 5000 {
            meta.active_elapsed_ms = meta.active_elapsed_ms.saturating_add(delta);
        }
        meta.last_tick_at = now;
    }
    if !valid_first_file.is_empty() && bt_name.is_empty() {
        meta.resolved_file_path = valid_first_file.to_string();
    }

    let progress = if done {
        1.0
    } else if total > 0 {
        (completed as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let time_remaining = if paused || queued {
        -1
    } else if done {
        0
    } else if download_speed > 0 && total > completed {
        (((total - completed) as f64 / download_speed as f64) * 1000.0) as i64
    } else {
        -1
    };
    let elapsed_seconds = (meta.active_elapsed_ms as f64 / 1000.0).max(1.0);
    let base_dir = if item.dir.is_empty() {
        settings.download_dir.clone()
    } else {
        item.dir.clone()
    };
    let save_path = if !bt_name.is_empty() {
        PathBuf::from(&base_dir)
            .join(&bt_name)
            .to_string_lossy()
            .into_owned()
    } else if !valid_first_file.is_empty() {
        valid_first_file.to_string()
    } else {
        meta.save_path.clone()
    };
    let files = item
        .files
        .iter()
        .take(250)
        .enumerate()
        .map(|(index, file)| {
            let length = parse_u64(&file.length);
            let downloaded = if done {
                length
            } else {
                parse_u64(&file.completed_length).min(length)
            };
            let full_path = if file.path.is_empty() {
                PathBuf::from(&base_dir)
                    .join(&name)
                    .to_string_lossy()
                    .into_owned()
            } else {
                file.path.clone()
            };
            let relative = Path::new(&full_path)
                .strip_prefix(&base_dir)
                .unwrap_or(Path::new(&full_path))
                .to_string_lossy()
                .into_owned();
            TorrentFileItem {
                index,
                name: Path::new(&full_path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("archivo")
                    .to_string(),
                path: relative,
                full_path,
                length,
                downloaded,
                progress: if length > 0 {
                    downloaded as f64 / length as f64
                } else {
                    1.0
                },
                verified_ready: done || (length > 0 && downloaded >= length),
            }
        })
        .collect::<Vec<_>>();
    let announce = item
        .bittorrent
        .as_ref()
        .map(|bt| {
            bt.announce_list
                .iter()
                .flatten()
                .filter(|url| !url.is_empty())
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let magnet_uri = if !info_hash.is_empty() {
        format!(
            "magnet:?xt=urn:btih:{info_hash}&dn={}",
            urlencoding::encode(&name)
        )
    } else if meta.source.starts_with("magnet:") {
        meta.source.clone()
    } else {
        String::new()
    };
    let num_peers = if paused || queued {
        0
    } else {
        parse_u64(&item.connections)
    };
    let num_seeds = parse_u64(&item.num_seeders);
    let error_message = if status == TorrentStatus::Error {
        Some(format_aria2_error_message(
            &item.error_code,
            &item.error_message,
            &base_dir,
        ))
    } else {
        None
    };

    let bitfield_stats = if done {
        BitfieldStats {
            completed_pieces: total_pieces,
            piece_segments: vec![1.0; PIECE_SEGMENT_COUNT],
            availability_segments: vec![1.0; PIECE_SEGMENT_COUNT],
            availability: 1.0 + num_seeds as f64,
        }
    } else if !item.bitfield.is_empty() && total_pieces > 0 {
        decode_hex_bitfield(&item.bitfield, total_pieces as usize, raw_peers)
    } else {
        let filled = (progress * PIECE_SEGMENT_COUNT as f64).round() as usize;
        let segs = (0..PIECE_SEGMENT_COUNT)
            .map(|i| if i < filled { 1.0 } else { 0.0 })
            .collect();
        BitfieldStats {
            completed_pieces: (progress * total_pieces as f64).round() as u64,
            piece_segments: segs,
            availability_segments: vec![
                if num_peers > 0 || num_seeds > 0 {
                    1.0
                } else {
                    0.0
                };
                PIECE_SEGMENT_COUNT
            ],
            availability: num_seeds as f64 + progress,
        }
    };
    let peers = if paused || queued {
        Vec::new()
    } else {
        map_peers(raw_peers, total_pieces as usize)
    };

    TorrentItem {
        id: item.gid.clone(),
        info_hash,
        name,
        magnet_uri,
        status,
        progress,
        downloaded: if done && total > 0 { total } else { completed },
        uploaded,
        length: total,
        download_speed: if paused || queued { 0 } else { download_speed },
        upload_speed: if paused || queued { 0 } else { upload_speed },
        avg_download_speed: completed as f64 / elapsed_seconds,
        avg_upload_speed: uploaded as f64 / elapsed_seconds,
        time_remaining,
        elapsed_ms: meta.active_elapsed_ms,
        num_peers,
        num_seeds,
        total_swarm_seeds: num_seeds,
        total_swarm_peers: num_peers,
        availability: bitfield_stats.availability.max(num_seeds as f64 + progress),
        ratio: if completed > 0 {
            uploaded as f64 / completed as f64
        } else {
            0.0
        },
        ready: total > 0,
        done,
        paused,
        added_at: if meta.added_at > 0 {
            meta.added_at
        } else {
            now
        },
        created_on: None,
        save_path,
        queue_order: queue_index + 1,
        piece_length,
        total_pieces,
        completed_pieces: bitfield_stats.completed_pieces,
        piece_segments: bitfield_stats.piece_segments,
        availability_segments: bitfield_stats.availability_segments,
        wasted_bytes: 0,
        hash_fails: 0,
        files,
        peers,
        announce,
        error_message,
    }
}

#[allow(dead_code)]
fn _now_for_docs() -> u64 {
    now_millis()
}
