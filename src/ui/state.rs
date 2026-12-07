use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use eframe::egui::TextureHandle;

use crate::updater::UpdateManifest;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Torrents,
    Process,
    Create,
    Speedtest,
    Trackers,
    Speed,
    Readme,
    Version,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Downloading,
    Queued,
    Completed,
    Seeding,
    Active,
    Paused,
}

impl Filter {
    pub fn title(self) -> &'static str {
        match self {
            Self::All => "Todas las descargas",
            Self::Downloading => "Descargando ahora",
            Self::Queued => "En cola de espera",
            Self::Completed => "Completados",
            Self::Seeding => "Sembrando",
            Self::Active => "Con actividad",
            Self::Paused => "Pausados",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailTab {
    Files,
    Info,
    Peers,
    Trackers,
    Speed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Queue,
    Name,
    Length,
    Progress,
    DownloadSpeed,
    UploadSpeed,
    TimeRemaining,
    NumPeers,
}

pub struct UiState {
    pub section: Section,
    pub filter: Filter,
    pub detail_tab: DetailTab,
    pub inspector_collapsed: bool,
    pub sort_key: SortKey,
    pub sort_asc: bool,
    pub selected_id: Option<String>,
    pub last_sent_selected_id: Option<String>,
    pub queue_search: String,
    pub sidebar_search: String,
    pub show_add_modal: bool,
    pub show_updater_modal: bool,
    pub magnet_input: String,
    pub remove_target: Option<(String, String)>,
    pub image_preview: Option<(String, Option<TextureHandle>, Option<String>)>,
    /// Decodificación de la imagen en curso (fuera del hilo de UI).
    pub image_preview_rx: Option<Receiver<(String, Result<(usize, usize, Vec<u8>), String>)>>,
    pub copied_until: Option<Instant>,
    pub notice: Option<(bool, String, Instant)>,

    // Create Torrent form
    pub create_sources: Vec<PathBuf>,
    pub create_name: String,
    pub create_output: String,
    pub create_piece_length: u64,
    pub create_trackers: String,
    pub create_seed: bool,
    pub create_private: bool,

    // Speed settings draft
    pub settings_dirty: bool,
    pub max_conns: i32,
    pub max_concurrent: i32,
    pub download_limit: i64,
    pub upload_limit: i64,
    pub listen_port_input: String,
    pub sequential: bool,

    // Trackers view
    pub tracker_input: String,

    // Updater modal
    pub update_url: String,
    pub available_update: Option<UpdateManifest>,
    pub update_manifest: Option<UpdateManifest>,
    pub update_downloaded_path: Option<PathBuf>,
    pub update_status: String,
    pub update_error: Option<String>,
    pub auto_update_rx: Option<Receiver<Option<UpdateManifest>>>,
    pub update_rx: Option<Receiver<Result<UpdateManifest, String>>>,
    pub download_rx: Option<Receiver<Result<PathBuf, String>>>,
}
