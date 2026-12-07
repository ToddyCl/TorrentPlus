use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderMap, HeaderValue, ORIGIN, REFERER, USER_AGENT};
use serde::Deserialize;

use super::types::EngineError;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpeedtestPhase {
    #[default]
    Idle,
    Connecting,
    Ping,
    Download,
    Upload,
    Done,
    Error,
}

#[derive(Debug, Clone, Default)]
pub struct SpeedtestProgress {
    pub phase: SpeedtestPhase,
    pub progress: f32,
    pub current_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ip: String,
    pub isp: String,
    pub server: String,
    pub samples: Vec<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SpeedtestResult {
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ip: String,
    pub isp: String,
    pub server: String,
}

pub fn mbps(bytes: u64, seconds: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    (bytes as f64 * 8.0) / seconds / 1_000_000.0
}

pub fn jitter(samples: &[f64]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut total = 0.0;
    for pair in samples.windows(2) {
        total += (pair[1] - pair[0]).abs();
    }
    total / (samples.len() - 1) as f64
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CloudflareColo {
    Code(String),
    Object {
        #[serde(default)]
        iata: String,
        #[serde(default)]
        city: String,
    },
}

impl Default for CloudflareColo {
    fn default() -> Self {
        Self::Code(String::new())
    }
}

impl CloudflareColo {
    fn display(&self) -> String {
        match self {
            Self::Code(code) => code.trim().to_string(),
            Self::Object { iata, city } => {
                let i = iata.trim();
                let c = city.trim();
                match (c.is_empty(), i.is_empty()) {
                    (false, false) => format!("{c} ({i})"),
                    (false, true) => c.to_string(),
                    (true, false) => i.to_string(),
                    (true, true) => String::new(),
                }
            }
        }
    }
}

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct CloudflareMeta {
    #[serde(alias = "clientIp")]
    ip: String,
    as_organization: String,
    colo: CloudflareColo,
}

pub fn run_speedtest() -> Result<SpeedtestResult, EngineError> {
    let never = AtomicBool::new(false);
    run_speedtest_with_progress(&never, |_| {})
}

pub fn run_speedtest_with_progress<F: FnMut(SpeedtestProgress)>(
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<SpeedtestResult, EngineError> {
    let mut state = SpeedtestProgress {
        phase: SpeedtestPhase::Connecting,
        ..Default::default()
    };
    on_progress(state.clone());

    let mut headers = HeaderMap::new();
    headers.insert(
        USER_AGENT,
        HeaderValue::from_static(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36",
        ),
    );
    headers.insert(
        REFERER,
        HeaderValue::from_static("https://speed.cloudflare.com/"),
    );
    headers.insert(
        ORIGIN,
        HeaderValue::from_static("https://speed.cloudflare.com"),
    );
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(45))
        .default_headers(headers)
        .build()?;
    let meta = client
        .get("https://speed.cloudflare.com/meta")
        .send()
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.json::<CloudflareMeta>())
        .unwrap_or_default();
    let mut ip = meta.ip.clone();
    let mut server = meta.colo.display();
    if ip.is_empty() || server.is_empty() {
        if let Ok(trace_text) = client
            .get("https://speed.cloudflare.com/cdn-cgi/trace")
            .send()
            .and_then(|response| response.error_for_status())
            .and_then(|response| response.text())
        {
            for line in trace_text.lines() {
                if ip.is_empty() {
                    if let Some(value) = line.strip_prefix("ip=") {
                        ip = value.trim().to_string();
                    }
                }
                if server.is_empty() {
                    if let Some(value) = line.strip_prefix("colo=") {
                        server = value.trim().to_string();
                    }
                }
            }
        }
    }
    state.ip = ip.clone();
    state.isp = meta.as_organization.clone();
    state.server = server.clone();

    let mut ping_samples = Vec::new();
    state.phase = SpeedtestPhase::Ping;
    for i in 0..5 {
        if cancel.load(Ordering::SeqCst) {
            return Err(EngineError::InvalidInput("Test cancelado.".to_string()));
        }
        let start = Instant::now();
        let response = client
            .get("https://speed.cloudflare.com/__down?bytes=0")
            .send()?
            .error_for_status()?;
        let _ = response.bytes();
        ping_samples.push(start.elapsed().as_secs_f64() * 1000.0);
        state.progress = (i + 1) as f32 / 5.0;
        state.ping_ms = ping_samples.iter().copied().fold(f64::INFINITY, f64::min);
        state.jitter_ms = jitter(&ping_samples);
        on_progress(state.clone());
    }
    let ping_ms = if state.ping_ms.is_finite() {
        state.ping_ms
    } else {
        0.0
    };
    let jitter_ms = jitter(&ping_samples);

    state.phase = SpeedtestPhase::Download;
    state.progress = 0.0;
    state.samples.clear();
    on_progress(state.clone());

    let start = Instant::now();
    let mut response = client
        .get("https://speed.cloudflare.com/__down?bytes=25000000")
        .send()?
        .error_for_status()?;
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(EngineError::InvalidInput("Test cancelado.".to_string()));
        }
        let count = response.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        downloaded = downloaded.saturating_add(count as u64);
        if start.elapsed() >= Duration::from_secs(8) && downloaded >= 512 * 1024 {
            break;
        }
        if last_emit.elapsed() >= Duration::from_millis(120) {
            let speed = mbps(downloaded, start.elapsed().as_secs_f64());
            state.current_mbps = speed;
            state.download_mbps = speed;
            state.progress = (downloaded as f32 / 25_000_000.0).min(1.0);
            state.samples.push(speed);
            if state.samples.len() > 40 {
                state.samples.remove(0);
            }
            on_progress(state.clone());
            last_emit = Instant::now();
        }
    }
    let download_mbps = mbps(downloaded, start.elapsed().as_secs_f64());
    state.download_mbps = download_mbps;
    state.current_mbps = 0.0;

    if cancel.load(Ordering::SeqCst) {
        return Err(EngineError::InvalidInput("Test cancelado.".to_string()));
    }

    state.phase = SpeedtestPhase::Upload;
    state.progress = 0.25;
    on_progress(state.clone());

    let upload_start = Instant::now();
    let upload_bytes: u64 = if download_mbps < 15.0 {
        1024 * 1024
    } else {
        4 * 1024 * 1024
    };
    let upload_mbps = client
        .post("https://speed.cloudflare.com/__up")
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(vec![0u8; upload_bytes as usize])
        .send()
        .and_then(|response| response.error_for_status())
        .map(|_| mbps(upload_bytes, upload_start.elapsed().as_secs_f64()))
        .unwrap_or(0.0);

    state.phase = SpeedtestPhase::Done;
    state.progress = 1.0;
    state.upload_mbps = upload_mbps;
    state.current_mbps = download_mbps;
    on_progress(state);

    Ok(SpeedtestResult {
        ping_ms,
        jitter_ms,
        download_mbps,
        upload_mbps,
        ip,
        isp: meta.as_organization,
        server,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_mbps() {
        assert!((mbps(1_000_000, 1.0) - 8.0).abs() < 0.001);
        assert_eq!(mbps(1_000_000, 0.0), 0.0);
    }

    #[test]
    fn calculates_jitter() {
        assert_eq!(jitter(&[10.0, 12.0, 9.0]), 2.5);
        assert_eq!(jitter(&[10.0]), 0.0);
    }

    #[test]
    fn parses_cloudflare_meta_with_client_ip() {
        let obj_json = r#"{
            "hostname": "speed.cloudflare.com",
            "clientIp": "2001:db8::1",
            "asn": 27651,
            "asOrganization": "Ejemplo ISP",
            "colo": {"iata": "SCL", "city": "Santiago"}
        }"#;
        let parsed: CloudflareMeta =
            serde_json::from_str(obj_json).expect("valid meta object json");
        assert_eq!(parsed.ip, "2001:db8::1");
        assert_eq!(parsed.as_organization, "Ejemplo ISP");
        assert_eq!(parsed.colo.display(), "Santiago (SCL)");

        let str_json = r#"{
            "clientIp": "198.51.100.1",
            "asOrganization": "Otro ISP",
            "colo": "SCL"
        }"#;
        let parsed_str: CloudflareMeta =
            serde_json::from_str(str_json).expect("valid meta string json");
        assert_eq!(parsed_str.ip, "198.51.100.1");
        assert_eq!(parsed_str.colo.display(), "SCL");
    }

    #[test]
    #[ignore]
    fn live_cloudflare_speedtest_returns_metrics() {
        let res = run_speedtest().expect("live speedtest");
        println!("LIVE_SPEEDTEST: {res:?}");
        assert!(res.ping_ms > 0.0);
        assert!(res.download_mbps > 0.0);
        assert!(res.upload_mbps > 0.0);
        assert!(!res.ip.is_empty());
        assert!(!res.isp.is_empty());
        assert!(!res.server.is_empty());
    }
}
