use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::net::{TcpListener, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use serde_json::{Value, json};

use crate::config::AppSettings;

use super::aria2::{Aria2Client, Aria2Process, build_aria2_args, find_free_port, random_secret};
use super::helpers::{bytes_to_mbps, extract_info_hash, get_display_name_from_input, now_millis};
use super::mapping::map_torrent_item_with_peers;
use super::types::{
    CompletedItems, DesktopStateSnapshot, EngineError, GlobalMetrics, RawAria2Item, RawAria2Peer,
    RawGlobalStat, SpeedSample, TorrentItem, TorrentMeta, TorrentStatus, TrackerEntry,
};

const ARIA2_KEYS: [&str; 20] = [
    "gid",
    "status",
    "infoHash",
    "totalLength",
    "completedLength",
    "uploadLength",
    "downloadSpeed",
    "uploadSpeed",
    "connections",
    "numSeeders",
    "seeder",
    "pieceLength",
    "numPieces",
    "bitfield",
    "errorCode",
    "errorMessage",
    "dir",
    "bittorrent",
    "files",
    "followedBy",
];

const DEFAULT_TRACKERS_JSON: &str = include_str!("../../resources/defaultTrackers.json");

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub bin_path: PathBuf,
    pub user_data_dir: PathBuf,
    pub settings: AppSettings,
}

pub struct Aria2Service {
    config: EngineConfig,
    client: Aria2Client,
    process: Option<Aria2Process>,
    engine_ready: bool,
    engine_error: Option<String>,
    torrents: Vec<TorrentItem>,
    completed: CompletedItems,
    meta: HashMap<String, TorrentMeta>,
    speed_history: VecDeque<SpeedSample>,
    trackers: Vec<TrackerEntry>,
    listen_port: u16,
    selected_gid: Option<String>,
    shutting_down: bool,
}

/// Puerto de escucha BT estable: se elige una vez y se guarda, así el usuario
/// puede reenviarlo en el router y recibir conexiones entrantes. Si el puerto
/// guardado está ocupado (o choca con el RPC), se busca otro y se persiste.
fn stable_listen_port(settings: &mut AppSettings, data_dir: &Path, rpc_port: u16) -> u16 {
    let saved_ok = settings.listen_port != 0
        && settings.listen_port != rpc_port
        && TcpListener::bind(("127.0.0.1", settings.listen_port)).is_ok();
    if saved_ok {
        return settings.listen_port;
    }
    let mut port = find_free_port().unwrap_or(0);
    for _ in 0..5 {
        if port != 0 && port != rpc_port {
            break;
        }
        port = find_free_port().unwrap_or(0);
    }
    settings.listen_port = port;
    let _ = settings.save(&data_dir.join("settings.json"));
    port
}

impl Aria2Service {
    pub fn start(mut config: EngineConfig) -> Result<Self, EngineError> {
        fs::create_dir_all(&config.user_data_dir)?;
        fs::create_dir_all(config.user_data_dir.join("torrents-cache"))?;
        fs::create_dir_all(&config.settings.download_dir)?;

        let completed = load_completed(&config.user_data_dir.join("aria2-completed.json"));
        let meta = load_meta(&config.user_data_dir.join("aria2-meta.json"));
        let trackers = load_trackers(&config.settings);
        let enabled_trackers = trackers
            .iter()
            .filter(|tracker| tracker.enabled)
            .map(|tracker| tracker.url.clone())
            .collect::<Vec<_>>();
        let rpc_port = find_free_port()?;
        let rpc_secret = random_secret();
        let listen_port = stable_listen_port(&mut config.settings, &config.user_data_dir, rpc_port);
        let args = build_aria2_args(
            &config.settings,
            &config.user_data_dir,
            rpc_port,
            &rpc_secret,
            listen_port,
            &enabled_trackers,
            std::process::id(),
        );
        let client = Aria2Client::new(rpc_port, &rpc_secret)?;
        let process = Aria2Process::start(
            &config.bin_path,
            &args,
            client.clone(),
            config.user_data_dir.join("aria2.pid"),
        )?;

        let mut service = Self {
            config,
            client,
            process: Some(process),
            engine_ready: true,
            engine_error: None,
            torrents: Vec::new(),
            completed,
            meta,
            speed_history: VecDeque::with_capacity(60),
            trackers,
            listen_port,
            selected_gid: None,
            shutting_down: false,
        };
        service.refresh_snapshot()?;
        Ok(service)
    }

    pub fn set_selected_torrent(&mut self, gid: Option<String>) {
        self.selected_gid = gid;
    }

    fn map_raw_with_peers(
        &mut self,
        raw: &RawAria2Item,
        queue_index: usize,
        peers: &[RawAria2Peer],
    ) -> TorrentItem {
        let now = now_millis();
        let download_dir = self.config.settings.download_dir.clone();
        let meta = self
            .meta
            .entry(raw.gid.clone())
            .or_insert_with(|| TorrentMeta::new("Descarga Torrent", &download_dir, "", now));
        map_torrent_item_with_peers(raw, meta, queue_index, now, &self.config.settings, peers)
    }

    fn map_raw(&mut self, raw: &RawAria2Item, queue_index: usize) -> TorrentItem {
        self.map_raw_with_peers(raw, queue_index, &[])
    }

    fn finish_completed(&mut self, mut item: TorrentItem, gid: &str) {
        let stable_id = if item.info_hash.is_empty() {
            format!("done-{gid}")
        } else {
            format!("done-{}", item.info_hash)
        };
        item.id = stable_id.clone();
        item.status = TorrentStatus::Completed;
        item.done = true;
        item.progress = 1.0;
        item.download_speed = 0;
        item.upload_speed = 0;
        item.time_remaining = 0;
        item.num_peers = 0;
        item.num_seeds = 0;
        item.total_swarm_peers = 0;
        item.total_swarm_seeds = 0;
        item.completed_pieces = item.total_pieces;
        item.piece_segments = vec![1.0; 180];
        item.availability_segments = vec![1.0; 180];
        item.peers.clear();
        self.completed.insert(stable_id, item);
    }

    pub fn refresh_snapshot(&mut self) -> Result<DesktopStateSnapshot, EngineError> {
        if !self.engine_ready {
            return Err(EngineError::NotReady(
                self.engine_error
                    .clone()
                    .unwrap_or_else(|| "El motor no está listo".to_string()),
            ));
        }
        let active: Vec<RawAria2Item> = self
            .client
            .call("aria2.tellActive", vec![json!(ARIA2_KEYS)])?;
        let waiting: Vec<RawAria2Item> = self.client.call(
            "aria2.tellWaiting",
            vec![json!(0), json!(100), json!(ARIA2_KEYS)],
        )?;
        let stopped: Vec<RawAria2Item> = self.client.call(
            "aria2.tellStopped",
            vec![json!(0), json!(100), json!(ARIA2_KEYS)],
        )?;
        let global: RawGlobalStat = self.client.call("aria2.getGlobalStat", vec![])?;

        let mut raw_items = Vec::new();
        raw_items.extend(active);
        raw_items.extend(waiting);
        raw_items.extend(stopped);

        for raw in &raw_items {
            if let Some(next_gid) = raw.followed_by.first() {
                if !self.meta.contains_key(next_gid) {
                    if let Some(previous) = self.meta.get(&raw.gid).cloned() {
                        self.meta.insert(next_gid.clone(), previous);
                    }
                }
            }
        }

        let present_gids: BTreeSet<String> = raw_items.iter().map(|r| r.gid.clone()).collect();
        let mut mapped = Vec::new();
        let mut completed_gids = Vec::new();
        let mut seen = BTreeSet::new();
        for raw in &raw_items {
            if !seen.insert(raw.gid.clone()) {
                continue;
            }
            if raw.status == "removed" {
                let _: Result<Value, _> = self
                    .client
                    .call("aria2.removeDownloadResult", vec![json!(raw.gid.clone())]);
                continue;
            }
            let is_wrapper = !raw.followed_by.is_empty()
                || raw
                    .files
                    .first()
                    .is_some_and(|f| f.path.starts_with("[METADATA]"));
            if raw.status == "complete" && is_wrapper {
                let _: Result<Value, _> = self
                    .client
                    .call("aria2.removeDownloadResult", vec![json!(raw.gid.clone())]);
                self.meta.remove(&raw.gid);
                continue;
            }
            if !raw.followed_by.is_empty()
                && raw
                    .followed_by
                    .iter()
                    .any(|next| present_gids.contains(next))
            {
                continue;
            }
            let index = mapped.len();
            if raw.status == "complete" {
                let item = self.map_raw(raw, index);
                self.finish_completed(item, &raw.gid);
                completed_gids.push(&raw.gid);
            } else {
                let raw_peers = if self.selected_gid.as_deref() == Some(raw.gid.as_str())
                    && raw.status == "active"
                {
                    self.client
                        .call::<Vec<RawAria2Peer>>("aria2.getPeers", vec![json!(raw.gid.clone())])
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                mapped.push(self.map_raw_with_peers(raw, index, &raw_peers));
            }
        }
        // Guardar el lote una sola vez antes de quitar los resultados de aria2.
        if !completed_gids.is_empty() {
            self.save_completed()?;
            for gid in completed_gids {
                let _ = self
                    .client
                    .call::<Value>("aria2.removeDownloadResult", vec![json!(gid)]);
            }
        }
        mapped.extend(self.completed.values().cloned());

        let now = now_millis();
        let download_speed = global.download_speed.parse::<u64>().unwrap_or(0);
        let upload_speed = global.upload_speed.parse::<u64>().unwrap_or(0);
        self.speed_history.push_back(SpeedSample {
            timestamp: now,
            down_mbps: bytes_to_mbps(download_speed),
            up_mbps: bytes_to_mbps(upload_speed),
        });
        while self.speed_history.len() > 60 {
            self.speed_history.pop_front();
        }

        let metrics = GlobalMetrics {
            download_speed_bytes: download_speed,
            upload_speed_bytes: upload_speed,
            peak_download_speed_bytes: self
                .speed_history
                .iter()
                .map(|sample| (sample.down_mbps * 125_000.0) as u64)
                .max()
                .unwrap_or(0),
            total_peers: mapped.iter().map(|item| item.num_peers).sum(),
            total_downloaded: mapped.iter().map(|item| item.downloaded).sum(),
            total_uploaded: mapped.iter().map(|item| item.uploaded).sum(),
            active_count: global.num_active.parse::<u64>().unwrap_or(0),
            downloading_count: mapped
                .iter()
                .filter(|item| {
                    matches!(
                        item.status,
                        TorrentStatus::Downloading | TorrentStatus::Metadata
                    )
                })
                .count() as u64,
            seeding_count: mapped
                .iter()
                .filter(|item| item.status == TorrentStatus::Seeding)
                .count() as u64,
            completed_count: self.completed.len() as u64,
            paused_count: mapped
                .iter()
                .filter(|item| item.status == TorrentStatus::Paused)
                .count() as u64,
            total_count: mapped.len() as u64,
            dht_nodes: 0,
            listening_port: self.listen_port,
            utp_enabled: false,
            engine_name: "aria2".to_string(),
        };
        self.torrents = mapped.clone();
        Ok(DesktopStateSnapshot {
            engine_ready: self.engine_ready,
            engine_error: self.engine_error.clone(),
            torrents: mapped,
            metrics,
            speed_history: self.speed_history.iter().cloned().collect(),
            trackers: self.trackers.clone(),
            settings: self.config.settings.clone(),
        })
    }

    pub fn add_magnet_or_url(&mut self, input: &str) -> Result<String, EngineError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(EngineError::InvalidInput(
                "Ingresa un enlace Magnet, InfoHash, URL .torrent o ruta local.".to_string(),
            ));
        }
        let mut normalized = trimmed.to_string();
        if trimmed.len() == 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            normalized = format!("magnet:?xt=urn:btih:{}", trimmed.to_lowercase());
        }
        let is_magnet = normalized.to_lowercase().starts_with("magnet:?");
        let is_http = normalized.to_lowercase().starts_with("http://")
            || normalized.to_lowercase().starts_with("https://");
        let local_path = Path::new(&normalized);
        if !is_magnet && !is_http && !local_path.exists() {
            return Err(EngineError::InvalidInput(
                "Formato no válido. Usa magnet, InfoHash, URL o un archivo .torrent.".to_string(),
            ));
        }

        if let Some(hash) = extract_info_hash(&normalized) {
            if let Some(existing) = self
                .torrents
                .iter()
                .chain(self.completed.values())
                .find(|item| item.info_hash == hash)
            {
                return Err(EngineError::InvalidInput(format!(
                    "\"{}\" ya está en tu lista.",
                    existing.name
                )));
            }
        }

        if local_path.exists() && local_path.is_file() {
            let bytes = fs::read(local_path)?;
            let name = local_path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Descarga Torrent");
            return self.add_torrent_buffer(name, &bytes, &normalized);
        }

        let target_dir = self.config.settings.download_dir.clone();
        fs::create_dir_all(&target_dir)?;
        let mut trackers = if is_magnet {
            magnet_trackers(&normalized)
        } else {
            Vec::new()
        };
        if self.config.settings.auto_boost_trackers {
            trackers.extend(self.enabled_trackers());
        }
        trackers.sort();
        trackers.dedup();
        let options = json!({
            "dir": target_dir,
            "bt-tracker": trackers.join(","),
        });
        let gid: String = self
            .client
            .call("aria2.addUri", vec![json!([normalized.clone()]), options])?;
        let now = now_millis();
        let mut meta = TorrentMeta::new(
            &get_display_name_from_input(&normalized),
            &target_dir,
            &normalized,
            now,
        );
        meta.trackers = trackers;
        self.meta.insert(gid.clone(), meta);
        self.save_meta()?;
        let _ = self.client.save_session();
        Ok(gid)
    }

    pub fn add_torrent_buffer(
        &mut self,
        file_name: &str,
        bytes: &[u8],
        source: &str,
    ) -> Result<String, EngineError> {
        self.add_torrent_buffer_at(file_name, bytes, source, None)
    }

    pub fn add_torrent_buffer_at(
        &mut self,
        file_name: &str,
        bytes: &[u8],
        source: &str,
        target_dir: Option<PathBuf>,
    ) -> Result<String, EngineError> {
        if bytes.is_empty() || bytes[0] != b'd' {
            return Err(EngineError::InvalidInput(
                "El archivo no es un .torrent válido.".to_string(),
            ));
        }
        let parsed = super::create_torrent::parse_torrent(bytes)?;
        if let Some(existing) = self
            .torrents
            .iter()
            .chain(self.completed.values())
            .find(|item| item.info_hash == parsed.info_hash)
        {
            return Err(EngineError::InvalidInput(format!(
                "\"{}\" ya está en tu lista.",
                existing.name
            )));
        }

        let base_dir =
            target_dir.unwrap_or_else(|| PathBuf::from(&self.config.settings.download_dir));
        let final_dir = if parsed.is_single_file
            && base_dir == PathBuf::from(&self.config.settings.download_dir)
        {
            base_dir.join(super::helpers::get_single_file_folder_name(
                parsed.files.first().unwrap_or(&parsed.name),
            ))
        } else {
            base_dir
        };
        fs::create_dir_all(&final_dir)?;
        let options = json!({
            "dir": final_dir,
            "bt-tracker": self.enabled_trackers().join(","),
        });
        let gid: String = self.client.call(
            "aria2.addTorrent",
            vec![json!(BASE64_STANDARD.encode(bytes)), json!([]), options],
        )?;
        let now = now_millis();
        let mut meta = TorrentMeta::new(file_name, &final_dir.to_string_lossy(), source, now);
        meta.info_hash = parsed.info_hash.clone();
        self.meta.insert(gid.clone(), meta);
        let cache = self
            .config
            .user_data_dir
            .join("torrents-cache")
            .join(format!("{}.torrent", parsed.info_hash));
        let _ = fs::write(cache, bytes);
        self.save_meta()?;
        let _ = self.client.save_session();
        Ok(gid)
    }

    pub fn pause_torrent(&self, gid: &str) -> Result<(), EngineError> {
        let primary = self
            .client
            .call::<Value>("aria2.forcePause", vec![json!(gid)]);
        if let Ok(raw) = self
            .client
            .call::<RawAria2Item>("aria2.tellStatus", vec![json!(gid), json!(["followedBy"])])
        {
            if !raw.followed_by.is_empty() {
                for next_gid in &raw.followed_by {
                    let _: Result<Value, _> =
                        self.client.call("aria2.forcePause", vec![json!(next_gid)]);
                }
                let _ = self.client.save_session();
                return Ok(());
            }
        }
        let res = primary.map(|_| ());
        if res.is_ok() {
            let _ = self.client.save_session();
        }
        res
    }

    pub fn resume_torrent(&self, gid: &str) -> Result<(), EngineError> {
        let _: Value = self.client.call("aria2.unpause", vec![json!(gid)])?;
        let _ = self.client.save_session();
        Ok(())
    }

    pub fn pause_all(&self) -> Result<(), EngineError> {
        let _: Value = self.client.call("aria2.forcePauseAll", vec![])?;
        let _ = self.client.save_session();
        Ok(())
    }

    pub fn resume_all(&self) -> Result<(), EngineError> {
        let _: Value = self.client.call("aria2.unpauseAll", vec![])?;
        let _ = self.client.save_session();
        Ok(())
    }

    pub fn reannounce_torrent(&self, gid: &str) -> Result<(), EngineError> {
        if let Ok(raw) = self
            .client
            .call::<RawAria2Item>("aria2.tellStatus", vec![json!(gid), json!(["status"])])
        {
            if raw.status == "active" || raw.status == "waiting" {
                let _: Result<Value, _> = self.client.call("aria2.forcePause", vec![json!(gid)]);
                let trackers = self.enabled_trackers().join(",");
                if !trackers.is_empty() {
                    let _: Result<Value, _> = self.client.call(
                        "aria2.changeOption",
                        vec![json!(gid), json!({ "bt-tracker": trackers })],
                    );
                }
                let _: Value = self.client.call("aria2.unpause", vec![json!(gid)])?;
            }
        }
        Ok(())
    }

    pub fn move_queue(&self, gid: &str, delta: i32) -> Result<(), EngineError> {
        let _: Value = self.client.call(
            "aria2.changePosition",
            vec![json!(gid), json!(delta), json!("POS_CUR")],
        )?;
        Ok(())
    }

    pub fn remove_torrent(&mut self, gid: &str, delete_files: bool) -> Result<(), EngineError> {
        let raw = self
            .client
            .call::<RawAria2Item>("aria2.tellStatus", vec![json!(gid), json!(ARIA2_KEYS)])
            .ok();
        let followed_by = raw
            .as_ref()
            .map(|r| r.followed_by.clone())
            .unwrap_or_default();
        let save_path = self
            .meta
            .get(gid)
            .map(|meta| meta.save_path.clone())
            .or_else(|| {
                self.completed
                    .values()
                    .find(|item| item.id == gid)
                    .map(|item| item.save_path.clone())
            })
            .unwrap_or_default();
        let download_dir = self.config.settings.download_dir.clone();

        let mut gids_to_remove = vec![gid.to_string()];
        for next_gid in &followed_by {
            if !gids_to_remove.contains(next_gid) {
                gids_to_remove.push(next_gid.clone());
            }
        }

        let mut deletion_targets = DeleteTargets::default();
        if delete_files {
            if let Some(ref r) = raw {
                // Nunca borrar `dir` completo: al sembrar, aria2 lo fija al padre
                // y arrastraría archivos de otros torrents.
                let base_dir = if r.dir.is_empty() {
                    &download_dir
                } else {
                    &r.dir
                };
                if let Some(bt_name) = r
                    .bittorrent
                    .as_ref()
                    .and_then(|bt| bt.info.as_ref())
                    .map(|info| info.name.as_str())
                    .filter(|name| !name.is_empty())
                {
                    deletion_targets
                        .push_with_aria2_sibling(&PathBuf::from(base_dir).join(bt_name));
                }
                for f in &r.files {
                    if !f.path.is_empty() && !f.path.starts_with("[METADATA]") {
                        deletion_targets.push_with_aria2_sibling(Path::new(&f.path));
                    }
                }
            }
            if !save_path.is_empty() {
                deletion_targets.push_with_aria2_sibling(Path::new(&save_path));
            }
        }

        for g in &gids_to_remove {
            let _: Result<Value, _> = self.client.call("aria2.forceRemove", vec![json!(g)]);
            let _: Result<Value, _> = self
                .client
                .call("aria2.removeDownloadResult", vec![json!(g)]);
            self.meta.remove(g);
        }
        self.torrents
            .retain(|item| !gids_to_remove.iter().any(|g| g == &item.id));
        self.completed
            .retain(|key, item| key != gid && item.id != gid);

        if delete_files && !deletion_targets.list.is_empty() {
            // Borrar miles de archivos puede tardar minutos: fuera del hilo del motor.
            let targets = deletion_targets.list;
            thread::spawn(move || {
                for target in &targets {
                    delete_target_safely(target, &download_dir);
                }
            });
        }
        self.save_meta()?;
        self.save_completed()?;
        let _ = self.client.save_session();
        Ok(())
    }

    pub fn update_settings(&mut self, mut settings: AppSettings) -> Result<(), EngineError> {
        settings.normalize(None, None);
        let needs_restart = settings.listen_port != self.config.settings.listen_port
            || settings.sequential_mode != self.config.settings.sequential_mode;
        let _ = fs::create_dir_all(&settings.download_dir);

        if needs_restart {
            // Si el reinicio falla, marcar el motor caído para poder reintentar
            // en vez de quedar con un proceso muerto y la UI en verde.
            let restarted: Result<(), EngineError> = (|| {
                let _ = self.client.save_session();
                let _ = self.save_meta();
                if let Some(mut old_proc) = self.process.take() {
                    old_proc.stop();
                }
                let rpc_port = find_free_port()?;
                let rpc_secret = random_secret();
                let listen_port =
                    stable_listen_port(&mut settings, &self.config.user_data_dir, rpc_port);
                let enabled = self.enabled_trackers();
                let args = build_aria2_args(
                    &settings,
                    &self.config.user_data_dir,
                    rpc_port,
                    &rpc_secret,
                    listen_port,
                    &enabled,
                    std::process::id(),
                );
                let client = Aria2Client::new(rpc_port, &rpc_secret)?;
                let process = Aria2Process::start(
                    &self.config.bin_path,
                    &args,
                    client.clone(),
                    self.config.user_data_dir.join("aria2.pid"),
                )?;
                self.client = client;
                self.process = Some(process);
                self.listen_port = listen_port;
                self.config.settings = settings;
                self.config
                    .settings
                    .save(&self.config.user_data_dir.join("settings.json"))?;
                Ok(())
            })();
            if let Err(error) = restarted {
                self.engine_ready = false;
                return Err(error);
            }
            return Ok(());
        }

        let options = json!({
            "dir": settings.download_dir,
            "max-concurrent-downloads": settings.max_concurrent_downloads.to_string(),
            "bt-max-peers": if settings.max_conns <= 0 { "200".to_string() } else { settings.max_conns.clamp(50, 400).to_string() },
            "max-overall-download-limit": super::helpers::format_aria2_speed_limit(settings.download_limit_bps),
            "max-overall-upload-limit": super::helpers::format_aria2_speed_limit(settings.upload_limit_bps),
            "bt-tracker": self.enabled_trackers().join(","),
        });
        let _: Value = self
            .client
            .call("aria2.changeGlobalOption", vec![options])?;
        self.config.settings = settings;
        self.config
            .settings
            .save(&self.config.user_data_dir.join("settings.json"))?;
        Ok(())
    }

    pub fn add_tracker(&mut self, raw_url: &str) -> Result<(), EngineError> {
        let url = raw_url.trim();
        if !is_valid_tracker_url(url) {
            return Err(EngineError::InvalidInput(
                "Tracker inválido. Usa udp://, http://, https:// o wss://.".to_string(),
            ));
        }
        if self.trackers.iter().any(|tracker| tracker.url == url) {
            return Ok(());
        }
        self.trackers.push(TrackerEntry {
            url: url.to_string(),
            enabled: true,
            is_default: false,
            status: "idle".to_string(),
            latency_ms: None,
        });
        self.save_tracker_settings()?;
        self.sync_trackers_to_aria2()
    }

    pub fn toggle_tracker(&mut self, url: &str) -> Result<(), EngineError> {
        if let Some(tracker) = self.trackers.iter_mut().find(|tracker| tracker.url == url) {
            tracker.enabled = !tracker.enabled;
        }
        self.save_tracker_settings()?;
        self.sync_trackers_to_aria2()
    }

    pub fn test_tracker(&mut self, url: &str) -> Result<(), EngineError> {
        let result = probe_tracker(url);
        if let Some(tracker) = self.trackers.iter_mut().find(|tracker| tracker.url == url) {
            tracker.status = if result.0 { "online" } else { "offline" }.to_string();
            tracker.latency_ms = result.1;
        }
        Ok(())
    }

    pub fn test_all_trackers(&mut self) -> usize {
        let urls: Vec<String> = self.trackers.iter().map(|t| t.url.clone()).collect();
        let results: Vec<(String, (bool, Option<u64>))> = thread::scope(|scope| {
            let handles = urls
                .into_iter()
                .map(|url| {
                    scope.spawn(move || {
                        let res = probe_tracker(&url);
                        (url, res)
                    })
                })
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok())
                .collect()
        });
        let mut online_count = 0usize;
        for (url, (ok, latency)) in results {
            if let Some(tracker) = self.trackers.iter_mut().find(|t| t.url == url) {
                tracker.status = if ok { "online" } else { "offline" }.to_string();
                tracker.latency_ms = latency;
                if ok {
                    online_count += 1;
                }
            }
        }
        online_count
    }

    pub fn remove_tracker(&mut self, url: &str) -> Result<(), EngineError> {
        self.trackers.retain(|t| t.url != url || t.is_default);
        self.save_tracker_settings()?;
        self.sync_trackers_to_aria2()
    }

    pub fn reset_trackers(&mut self) -> Result<(), EngineError> {
        self.config.settings.custom_trackers.clear();
        self.config.settings.disabled_default_trackers.clear();
        self.trackers = load_trackers(&self.config.settings);
        self.save_tracker_settings()?;
        self.sync_trackers_to_aria2()
    }

    pub fn refresh_best_trackers(&mut self) -> Result<usize, EngineError> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(4))
            .build()?;
        let text = client
            .get("https://ngosang.github.io/trackerslist/trackers_best.txt")
            .send()?
            .error_for_status()?
            .text()?;
        let mut added = 0usize;
        for line in text.lines() {
            let url = line.trim();
            if is_valid_tracker_url(url)
                && !url.to_lowercase().starts_with("ws")
                && !self
                    .trackers
                    .iter()
                    .any(|t| t.url.eq_ignore_ascii_case(url))
            {
                self.trackers.push(TrackerEntry {
                    url: url.to_string(),
                    enabled: true,
                    is_default: false,
                    status: "idle".to_string(),
                    latency_ms: None,
                });
                added += 1;
                if added >= 20 {
                    break;
                }
            }
        }
        if added > 0 {
            self.config.settings.last_tracker_refresh_at = now_millis() as i64;
            self.save_tracker_settings()?;
            self.sync_trackers_to_aria2()?;
        }
        Ok(added)
    }

    fn save_tracker_settings(&mut self) -> Result<(), EngineError> {
        self.config.settings.custom_trackers = self
            .trackers
            .iter()
            .filter(|tracker| !tracker.is_default)
            .map(|tracker| crate::config::TrackerSetting {
                url: tracker.url.clone(),
                enabled: tracker.enabled,
            })
            .collect();
        self.config.settings.disabled_default_trackers = self
            .trackers
            .iter()
            .filter(|tracker| tracker.is_default && !tracker.enabled)
            .map(|tracker| tracker.url.clone())
            .collect();
        self.config
            .settings
            .save(&self.config.user_data_dir.join("settings.json"))?;
        Ok(())
    }

    fn sync_trackers_to_aria2(&self) -> Result<(), EngineError> {
        let options = json!({ "bt-tracker": self.enabled_trackers().join(",") });
        let _: Value = self
            .client
            .call("aria2.changeGlobalOption", vec![options])?;
        Ok(())
    }

    pub fn enabled_trackers(&self) -> Vec<String> {
        self.trackers
            .iter()
            .filter(|tracker| tracker.enabled)
            .map(|tracker| tracker.url.clone())
            .collect()
    }

    pub fn save_meta(&self) -> Result<(), EngineError> {
        save_json(
            &self.config.user_data_dir.join("aria2-meta.json"),
            &self.meta,
        )?;
        Ok(())
    }

    pub fn save_completed(&self) -> Result<(), EngineError> {
        let items = self.completed.values().collect::<Vec<_>>();
        save_json(
            &self.config.user_data_dir.join("aria2-completed.json"),
            &items,
        )?;
        Ok(())
    }

    pub fn shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        let _ = self.save_meta();
        let _ = self.save_completed();
        let _ = self
            .config
            .settings
            .save(&self.config.user_data_dir.join("settings.json"));
        if let Some(mut process) = self.process.take() {
            process.stop();
        }
        self.engine_ready = false;
    }
}

impl Drop for Aria2Service {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn magnet_trackers(input: &str) -> Vec<String> {
    input
        .split('&')
        .filter_map(|part| part.strip_prefix("tr="))
        .filter_map(|value| urlencoding::decode(value).ok())
        .map(|value| value.into_owned())
        .filter(|value| !value.is_empty() && !value.to_lowercase().starts_with("ws"))
        .collect()
}

fn load_trackers(settings: &AppSettings) -> Vec<TrackerEntry> {
    let defaults: Vec<String> = serde_json::from_str(DEFAULT_TRACKERS_JSON).unwrap_or_default();
    let disabled: BTreeSet<&str> = settings
        .disabled_default_trackers
        .iter()
        .map(String::as_str)
        .collect();
    let mut trackers = defaults
        .into_iter()
        .map(|url| TrackerEntry {
            enabled: !disabled.contains(url.as_str()),
            is_default: true,
            status: "idle".to_string(),
            url,
            latency_ms: None,
        })
        .collect::<Vec<_>>();
    for custom in &settings.custom_trackers {
        if !trackers.iter().any(|tracker| tracker.url == custom.url) {
            trackers.push(TrackerEntry {
                url: custom.url.clone(),
                enabled: custom.enabled,
                is_default: false,
                status: "idle".to_string(),
                latency_ms: None,
            });
        }
    }
    trackers
}

fn load_meta(path: &Path) -> HashMap<String, TorrentMeta> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn load_completed(path: &Path) -> BTreeMap<String, TorrentItem> {
    let items: Vec<TorrentItem> = fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    items
        .into_iter()
        .filter(|item| {
            let name_lower = item.name.to_lowercase();
            let is_metadata = item.name.starts_with("[METADATA]");
            let is_phantom_torrent = name_lower.ends_with(".torrent")
                && item.info_hash.is_empty()
                && item.length < 5 * 1024 * 1024;
            !is_metadata && !is_phantom_torrent
        })
        .map(|item| (item.id.clone(), item))
        .collect()
}

fn save_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), EngineError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value)?;
    let temp = path.with_extension("tmp");
    fs::write(&temp, text)?;
    fs::rename(temp, path)?;
    Ok(())
}

fn is_valid_tracker_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    (lower.starts_with("udp://")
        || lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("ws://")
        || lower.starts_with("wss://"))
        && url.len() > 10
}

fn probe_tracker(url: &str) -> (bool, Option<u64>) {
    let start = Instant::now();
    if url.to_lowercase().starts_with("udp://") {
        return (
            probe_udp_tracker(url),
            Some(start.elapsed().as_millis() as u64),
        );
    }
    let http_url = url
        .replace("wss://", "https://")
        .replace("ws://", "http://");
    let client = match reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(2))
        .build()
    {
        Ok(client) => client,
        Err(_) => return (false, None),
    };
    match client.get(http_url).send() {
        Ok(response) => {
            let online = response.status().is_success() || response.status().as_u16() == 400;
            (online, Some(start.elapsed().as_millis() as u64))
        }
        Err(_) => (false, None),
    }
}

fn probe_udp_tracker(url: &str) -> bool {
    let without_scheme = url.trim_start_matches("udp://");
    let authority = without_scheme.split('/').next().unwrap_or(without_scheme);
    let authority = if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    let Ok(mut addresses) = authority.to_socket_addrs() else {
        return false;
    };
    let Some(address) = addresses.next() else {
        return false;
    };
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return false;
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(1500)));
    let transaction = rand::random::<u32>();
    let mut packet = [0u8; 16];
    packet[0..8].copy_from_slice(&0x0000_0417_2710_1980u64.to_be_bytes());
    packet[8..12].copy_from_slice(&0u32.to_be_bytes());
    packet[12..16].copy_from_slice(&transaction.to_be_bytes());
    if socket.send_to(&packet, address).is_err() {
        return false;
    }
    let mut response = [0u8; 64];
    match socket.recv_from(&mut response) {
        Ok((size, _)) if size >= 16 => {
            let action = u32::from_be_bytes([response[0], response[1], response[2], response[3]]);
            let tx = u32::from_be_bytes([response[4], response[5], response[6], response[7]]);
            action == 0 && tx == transaction
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn validates_tracker_schemes() {
        assert!(is_valid_tracker_url("udp://tracker.example:1337/announce"));
        assert!(is_valid_tracker_url("https://tracker.example/announce"));
        assert!(!is_valid_tracker_url("ftp://tracker.example"));
        assert!(!is_valid_tracker_url(""));
    }

    #[test]
    fn delete_target_safely_only_removes_inside_download_dir() {
        let root = TempDir::new().expect("temp dir");
        let download_dir = root.path().join("downloads");
        let outside_dir = root.path().join("outside");
        let inside_folder = download_dir.join("UbuntuISO");
        let inside_file = inside_folder.join("ubuntu.iso");
        let aria2_file = inside_folder.join("ubuntu.iso.aria2");
        let outside_file = outside_dir.join("keep.txt");

        fs::create_dir_all(&inside_folder).expect("create inside folder");
        fs::create_dir_all(&outside_dir).expect("create outside dir");
        fs::write(&inside_file, b"part").expect("write inside file");
        fs::write(&aria2_file, b"ctrl").expect("write aria2 file");
        fs::write(&outside_file, b"keep").expect("write outside file");

        let dl_str = download_dir.to_string_lossy().to_string();

        // Must never delete download_dir itself or outside paths
        delete_target_safely(&dl_str, &dl_str);
        assert!(download_dir.exists());

        delete_target_safely(&outside_file.to_string_lossy(), &dl_str);
        assert!(outside_file.exists());

        // Must delete file + .aria2 sibling even when aria2 reports forward slashes
        let forward_file = inside_file.to_string_lossy().replace('\\', "/");
        let forward_aria2 = aria2_file.to_string_lossy().replace('\\', "/");
        delete_target_safely(&forward_file, &dl_str);
        delete_target_safely(&forward_aria2, &dl_str);
        assert!(!inside_file.exists());
        assert!(!aria2_file.exists());

        // Must delete subfolder strictly inside download_dir
        delete_target_safely(&inside_folder.to_string_lossy(), &dl_str);
        assert!(!inside_folder.exists());
        assert!(download_dir.exists());
    }
}

/// Deduplica con HashSet: con decenas de miles de archivos, `Vec::contains`
/// por cada destino era O(n²) y trababa el motor.
#[derive(Default)]
struct DeleteTargets {
    list: Vec<String>,
    seen: HashSet<String>,
}

impl DeleteTargets {
    fn push(&mut self, path: &Path) {
        let text = path.to_string_lossy().into_owned();
        if !text.is_empty() && self.seen.insert(text.clone()) {
            self.list.push(text);
        }
    }

    fn push_with_aria2_sibling(&mut self, path: &Path) {
        self.push(path);
        let mut aria2_os = path.as_os_str().to_os_string();
        aria2_os.push(".aria2");
        self.push(&PathBuf::from(aria2_os));
    }
}

fn canonical_components(path: &Path) -> Vec<String> {
    let normalized = if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('/', "\\"))
    } else {
        path.to_path_buf()
    };
    let mut parts = Vec::new();
    for comp in normalized.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if parts.len() > 1 {
                    parts.pop();
                }
            }
            other => {
                let text = other.as_os_str().to_string_lossy();
                parts.push(if cfg!(windows) {
                    text.to_ascii_lowercase()
                } else {
                    text.into_owned()
                });
            }
        }
    }
    parts
}

fn is_strictly_inside(target: &Path, download_dir: &Path) -> bool {
    let target_parts = canonical_components(target);
    let root_parts = canonical_components(download_dir);
    !root_parts.is_empty()
        && target_parts.len() > root_parts.len()
        && target_parts.starts_with(&root_parts)
}

fn delete_target_safely(target: &str, download_dir: &str) {
    let target_path = if cfg!(windows) {
        PathBuf::from(target.replace('/', "\\"))
    } else {
        PathBuf::from(target)
    };
    let download_path = if cfg!(windows) {
        PathBuf::from(download_dir.replace('/', "\\"))
    } else {
        PathBuf::from(download_dir)
    };
    if !is_strictly_inside(&target_path, &download_path) {
        return;
    }
    for attempt in 0..8 {
        let result = if target_path.is_dir() {
            fs::remove_dir_all(&target_path)
        } else {
            fs::remove_file(&target_path)
        };
        if result.is_ok() || !target_path.exists() {
            break;
        }
        if attempt < 7 {
            thread::sleep(Duration::from_millis(120));
        }
    }
}
