use std::io;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use reqwest::blocking::Client as HttpClient;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::config::AppSettings;

use super::helpers::format_aria2_speed_limit;
use super::types::EngineError;

// aria2c va dentro del .exe: un solo archivo basta para funcionar, sin carpeta resources.
const EMBEDDED_BINARY: &[u8] = include_bytes!("../../resources/aria2c.exe");

/// Usa `resources\aria2c.exe` si existe; si no, extrae el embebido en `cache_dir\bin`.
pub fn ensure_binary(candidate: PathBuf, cache_dir: &Path) -> PathBuf {
    if candidate.exists() {
        return candidate;
    }
    let dest = cache_dir.join("bin").join("aria2c.exe");
    let intact = std::fs::metadata(&dest).is_ok_and(|m| m.len() == EMBEDDED_BINARY.len() as u64);
    if !intact {
        if let Some(dir) = dest.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&dest, EMBEDDED_BINARY);
    }
    dest
}

pub fn find_free_port() -> io::Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

pub fn random_secret() -> String {
    use rand::RngExt;
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    hex::encode(bytes)
}

pub fn build_aria2_args(
    settings: &AppSettings,
    user_data_dir: &Path,
    rpc_port: u16,
    rpc_secret: &str,
    listen_port: u16,
    trackers: &[String],
    parent_pid: u32,
) -> Vec<String> {
    // Sin tope explícito: 200 peers alcanza para saturar y evita miles de sockets.
    let max_peers = if settings.max_conns <= 0 {
        "200".to_string()
    } else {
        settings.max_conns.clamp(50, 400).to_string()
    };
    let dht_path = user_data_dir.join("dht.dat");
    let session_path = user_data_dir.join("aria2.session");
    let mut args = vec![
        "--enable-rpc=true".to_string(),
        "--rpc-listen-all=false".to_string(),
        format!("--rpc-listen-port={rpc_port}"),
        format!("--rpc-secret={rpc_secret}"),
        "--rpc-max-request-size=64M".to_string(),
        format!("--dir={}", settings.download_dir),
        "--max-connection-per-server=16".to_string(),
        "--split=32".to_string(),
        "--min-split-size=1M".to_string(),
        "--enable-http-pipelining=true".to_string(),
        "--stream-piece-selector=geom".to_string(),
        format!(
            "--max-concurrent-downloads={}",
            settings.max_concurrent_downloads
        ),
        format!("--bt-max-peers={max_peers}"),
        "--bt-request-peer-speed-limit=250M".to_string(),
        "--bt-max-open-files=512".to_string(),
        "--bt-tracker-connect-timeout=5".to_string(),
        "--bt-tracker-timeout=10".to_string(),
        "--bt-hash-check-seed=false".to_string(),
        "--bt-detach-seed-only=true".to_string(),
        "--bt-enable-lpd=true".to_string(),
        "--enable-dht=true".to_string(),
        "--enable-dht6=true".to_string(),
        "--dht-entry-point=dht.transmissionbt.com:6881".to_string(),
        format!("--dht-file-path={}", dht_path.display()),
        format!("--dht-listen-port={listen_port}"),
        format!("--listen-port={listen_port}"),
        "--enable-peer-exchange=true".to_string(),
        "--bt-save-metadata=true".to_string(),
        "--bt-load-saved-metadata=true".to_string(),
        "--follow-torrent=true".to_string(),
        "--async-dns=true".to_string(),
        "--disk-cache=256M".to_string(),
        "--file-allocation=none".to_string(),
        "--continue=true".to_string(),
        "--allow-overwrite=true".to_string(),
        "--auto-file-renaming=false".to_string(),
        "--force-save=false".to_string(),
        format!(
            "--max-overall-download-limit={}",
            format_aria2_speed_limit(settings.download_limit_bps)
        ),
        format!(
            "--max-overall-upload-limit={}",
            format_aria2_speed_limit(settings.upload_limit_bps)
        ),
        "--seed-ratio=1.0".to_string(),
        "--seed-time=0".to_string(),
        format!("--save-session={}", session_path.display()),
        "--save-session-interval=15".to_string(),
        format!("--stop-with-process={}", parent_pid),
        "--quiet=true".to_string(),
    ];

    if settings.auto_boost_trackers && !trackers.is_empty() {
        args.push(format!("--bt-tracker={}", trackers.join(",")));
    }
    if settings.sequential_mode {
        args.push("--bt-prioritize-piece=head,tail".to_string());
    }
    if session_path.exists() {
        args.push(format!("--input-file={}", session_path.display()));
    }
    args
}

#[derive(Clone)]
pub struct Aria2Client {
    base_url: String,
    secret: String,
    http: HttpClient,
    seq: Arc<AtomicU64>,
}

impl Aria2Client {
    pub fn new(port: u16, secret: &str) -> Result<Self, EngineError> {
        let http = HttpClient::builder()
            .connect_timeout(Duration::from_millis(800))
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self {
            base_url: format!("http://127.0.0.1:{port}/jsonrpc"),
            secret: secret.to_string(),
            http,
            seq: Arc::new(AtomicU64::new(1)),
        })
    }

    pub fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Vec<Value>,
    ) -> Result<T, EngineError> {
        // El sondeo no puede colgar el refresco: si aria2 no contesta en 3 s,
        // es mejor reintentar que quedarse 15 s con la UI congelada.
        let timeout = if method == "aria2.getVersion"
            || method == "aria2.getGlobalStat"
            || method.starts_with("aria2.tell")
            || method.starts_with("aria2.get")
        {
            Duration::from_secs(3)
        } else {
            Duration::from_secs(15)
        };
        self.call_with_timeout(method, params, timeout)
    }

    pub fn call_with_timeout<T: DeserializeOwned>(
        &self,
        method: &str,
        params: Vec<Value>,
        timeout: Duration,
    ) -> Result<T, EngineError> {
        let id = self.seq.fetch_add(1, Ordering::Relaxed);
        let mut rpc_params = Vec::with_capacity(params.len() + 1);
        rpc_params.push(json!(format!("token:{}", self.secret)));
        rpc_params.extend(params);
        let body = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": rpc_params,
        });
        let response = self
            .http
            .post(&self.base_url)
            .timeout(timeout)
            .json(&body)
            .send()?
            .error_for_status()?;
        let value: Value = response.json()?;
        if let Some(error) = value.get("error") {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Error RPC de aria2");
            return Err(EngineError::Rpc(format!("{method}: {message}")));
        }
        Ok(serde_json::from_value(value["result"].clone())?)
    }

    pub fn save_session(&self) -> Result<(), EngineError> {
        let _: Value = self.call("aria2.saveSession", vec![])?;
        Ok(())
    }

    pub fn force_shutdown(&self) -> Result<(), EngineError> {
        let _: Value = self.call("aria2.forceShutdown", vec![])?;
        Ok(())
    }

    pub fn wait_ready(&self, timeout: Duration) -> Result<(), EngineError> {
        let deadline = Instant::now() + timeout;
        let mut last_error = None;
        while Instant::now() < deadline {
            // Sondeo corto: el timeout general de 3 s haría que un aria2 que aún
            // no abrió el socket consuma todo el presupuesto en un intento.
            match self.call_with_timeout::<Value>(
                "aria2.getVersion",
                vec![],
                Duration::from_millis(700),
            ) {
                Ok(_) => return Ok(()),
                Err(error) => {
                    last_error = Some(error);
                    thread::sleep(Duration::from_millis(80));
                }
            }
        }
        Err(last_error.unwrap_or_else(|| {
            EngineError::NotReady("Tiempo de espera iniciando aria2c".to_string())
        }))
    }
}

pub struct Aria2Process {
    child: Option<Child>,
    client: Aria2Client,
    pid_path: PathBuf,
}

impl Aria2Process {
    pub fn start(
        bin_path: &Path,
        args: &[String],
        client: Aria2Client,
        pid_path: PathBuf,
    ) -> Result<Self, EngineError> {
        if !bin_path.exists() {
            return Err(EngineError::NotReady(format!(
                "No se encontró aria2c en {}",
                bin_path.display()
            )));
        }
        let mut command = Command::new(bin_path);
        if let Some(work_dir) = pid_path.parent().filter(|dir| dir.is_dir()) {
            command.current_dir(work_dir);
        }
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // DETACHED_PROCESS evita que aria2c cree conhost.exe, que Norton usa
            // como señal de "app desconocida lanza una consola oculta".
            const DETACHED_PROCESS: u32 = 0x00000008;
            command.creation_flags(DETACHED_PROCESS);
        }
        let mut child = command.spawn()?;
        std::fs::write(&pid_path, child.id().to_string())?;
        if let Err(err) = client.wait_ready(Duration::from_secs(6)) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&pid_path);
            return Err(err);
        }
        Ok(Self {
            child: Some(child),
            client,
            pid_path,
        })
    }

    pub fn stop(&mut self) {
        let _ = self.client.save_session();
        let _ = self.client.force_shutdown();
        if let Some(mut child) = self.child.take() {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&self.pid_path);
    }
}

impl Drop for Aria2Process {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_embedded_binary_when_missing_or_truncated() {
        let temp = tempfile::TempDir::new().expect("temp");
        let missing = temp.path().join("resources").join("aria2c.exe");
        let cache = temp.path().join("cache");

        let bin = ensure_binary(missing, &cache);
        assert_eq!(bin, cache.join("bin").join("aria2c.exe"));
        assert_eq!(std::fs::metadata(&bin).unwrap().len(), EMBEDDED_BINARY.len() as u64);

        std::fs::write(&bin, b"truncado").expect("truncate");
        ensure_binary(temp.path().join("nope.exe"), &cache);
        assert_eq!(std::fs::metadata(&bin).unwrap().len(), EMBEDDED_BINARY.len() as u64);
    }

    #[test]
    fn keeps_binary_that_sits_next_to_the_exe() {
        let temp = tempfile::TempDir::new().expect("temp");
        let existing = temp.path().join("aria2c.exe");
        std::fs::write(&existing, b"stub").expect("write");

        assert_eq!(ensure_binary(existing.clone(), temp.path()), existing);
    }
}
