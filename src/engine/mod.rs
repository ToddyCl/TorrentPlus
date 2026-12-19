pub mod aria2;
mod aria2_setup;
pub mod create_torrent;
pub mod firewall;
pub mod handle;
pub mod helpers;
pub mod mapping;
pub mod service;
pub mod speedtest;
pub mod types;

pub use aria2::{Aria2Client, Aria2Process, build_aria2_args};
pub(crate) use aria2_setup::prepare_binary;
pub use create_torrent::{
    CreateTorrentOptions, CreateTorrentResult, TorrentMetadata, create_torrent, parse_torrent,
};
pub use handle::{EngineCommand, EngineHandle, EngineNotice};
pub use helpers::{
    extract_info_hash, get_display_name_from_input, get_single_file_folder_name,
    is_previewable_image, is_risky_executable, is_single_root_file_torrent, normalize_es_text,
    now_millis, sanitize_folder_name,
};
pub use mapping::{BitfieldStats, decode_hex_bitfield, map_aria2_status, map_torrent_item};
pub use service::{Aria2Service, EngineConfig};
pub use speedtest::{
    SpeedtestPhase, SpeedtestProgress, SpeedtestResult, run_speedtest, run_speedtest_with_progress,
};
pub use types::{
    CompletedItems, DesktopStateSnapshot, EngineError, GlobalMetrics, RawAria2Item, RawAria2Peer,
    SpeedSample, TorrentFileItem, TorrentItem, TorrentMeta, TorrentPeerItem, TorrentStatus,
    TrackerEntry,
};
