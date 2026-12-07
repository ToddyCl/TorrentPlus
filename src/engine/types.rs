use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::AppSettings;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("rpc: {0}")]
    Rpc(String),
    #[error("motor no listo: {0}")]
    NotReady(String),
    #[error("entrada inválida: {0}")]
    InvalidInput(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TorrentStatus {
    #[default]
    Metadata,
    Downloading,
    Queued,
    Paused,
    Seeding,
    Completed,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TorrentFileItem {
    pub index: usize,
    pub name: String,
    pub path: String,
    pub full_path: String,
    pub length: u64,
    pub downloaded: u64,
    pub progress: f64,
    pub verified_ready: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TorrentPeerItem {
    pub id: String,
    pub address: String,
    pub kind: String,
    pub downloaded: u64,
    pub uploaded: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub progress: f64,
    pub peer_choking: bool,
    pub am_choking: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TorrentItem {
    pub id: String,
    pub info_hash: String,
    pub name: String,
    pub magnet_uri: String,
    pub status: TorrentStatus,
    pub progress: f64,
    pub downloaded: u64,
    pub uploaded: u64,
    pub length: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub avg_download_speed: f64,
    pub avg_upload_speed: f64,
    pub time_remaining: i64,
    pub elapsed_ms: u64,
    pub num_peers: u64,
    pub num_seeds: u64,
    pub total_swarm_seeds: u64,
    pub total_swarm_peers: u64,
    pub availability: f64,
    pub ratio: f64,
    pub ready: bool,
    pub done: bool,
    pub paused: bool,
    pub added_at: u64,
    pub created_on: Option<String>,
    pub save_path: String,
    pub queue_order: usize,
    pub piece_length: u64,
    pub total_pieces: u64,
    pub completed_pieces: u64,
    pub piece_segments: Vec<f64>,
    pub availability_segments: Vec<f64>,
    pub wasted_bytes: u64,
    pub hash_fails: u64,
    pub files: Vec<TorrentFileItem>,
    pub peers: Vec<TorrentPeerItem>,
    pub announce: Vec<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct GlobalMetrics {
    pub download_speed_bytes: u64,
    pub upload_speed_bytes: u64,
    pub peak_download_speed_bytes: u64,
    pub total_peers: u64,
    pub total_downloaded: u64,
    pub total_uploaded: u64,
    pub active_count: u64,
    pub downloading_count: u64,
    pub seeding_count: u64,
    pub completed_count: u64,
    pub paused_count: u64,
    pub total_count: u64,
    pub dht_nodes: u64,
    pub listening_port: u16,
    pub utp_enabled: bool,
    pub engine_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct SpeedSample {
    pub timestamp: u64,
    pub down_mbps: f64,
    pub up_mbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct TrackerEntry {
    pub url: String,
    pub enabled: bool,
    pub is_default: bool,
    pub status: String,
    pub latency_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct DesktopStateSnapshot {
    pub engine_ready: bool,
    pub engine_error: Option<String>,
    pub torrents: Vec<TorrentItem>,
    pub metrics: GlobalMetrics,
    pub speed_history: Vec<SpeedSample>,
    pub trackers: Vec<TrackerEntry>,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct TorrentMeta {
    pub info_hash: String,
    pub added_at: u64,
    pub active_elapsed_ms: u64,
    pub last_tick_at: u64,
    pub fallback_name: String,
    pub save_path: String,
    pub source: String,
    pub resolved_file_path: String,
    pub trackers: Vec<String>,
}

impl TorrentMeta {
    pub fn new(name: &str, save_path: &str, source: &str, now: u64) -> Self {
        Self {
            info_hash: String::new(),
            added_at: now,
            last_tick_at: now,
            fallback_name: name.to_string(),
            save_path: save_path.to_string(),
            source: source.to_string(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawAria2Item {
    pub gid: String,
    pub status: String,
    pub info_hash: String,
    pub total_length: String,
    pub completed_length: String,
    pub upload_length: String,
    pub download_speed: String,
    pub upload_speed: String,
    pub connections: String,
    pub num_seeders: String,
    pub seeder: String,
    pub piece_length: String,
    pub num_pieces: String,
    pub bitfield: String,
    pub error_code: String,
    pub error_message: String,
    pub dir: String,
    pub bittorrent: Option<RawBitTorrent>,
    pub files: Vec<RawAria2File>,
    pub followed_by: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawBitTorrent {
    pub info: Option<RawBitTorrentInfo>,
    pub announce_list: Vec<Vec<String>>,
    pub creation_date: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct RawBitTorrentInfo {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawAria2File {
    pub path: String,
    pub length: String,
    pub completed_length: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawAria2Peer {
    pub peer_id: String,
    pub ip: String,
    pub port: String,
    pub bitfield: String,
    pub am_choking: String,
    pub peer_choking: String,
    pub download_speed: String,
    pub upload_speed: String,
    pub seeder: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct RawGlobalStat {
    pub download_speed: String,
    pub upload_speed: String,
    pub num_active: String,
    pub num_waiting: String,
    pub num_stopped: String,
}

pub type CompletedItems = BTreeMap<String, TorrentItem>;
