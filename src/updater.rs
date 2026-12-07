use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::engine::EngineError;

/// Repositorio de GitHub en formato `"usuario/repositorio"` (ej. `"toddycl/TorrentPlus"`).
/// Cuando esté vacío, la comprobación automática no muestra el botón de actualización.
/// OpenCode solo debe asignar aquí el repositorio (o pasar `TORRENT_PLUS_GITHUB_REPO` al compilar).
pub const GITHUB_REPO: &str = match option_env!("TORRENT_PLUS_GITHUB_REPO") {
    Some(value) => value,
    None => "ToddyCl/TorrentPlus",
};

/// Archivo de la actualización que se instala sin descomprimir nada.
pub fn is_exe_asset(url: &str) -> bool {
    url.split('?')
        .next()
        .unwrap_or(url)
        .trim_end_matches('/')
        .to_ascii_lowercase()
        .ends_with(".exe")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateManifest {
    pub channel: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub notes: String,
    pub published_at: String,
    pub min_version: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct GitHubRelease {
    tag_name: String,
    name: String,
    body: String,
    html_url: String,
    published_at: String,
    draft: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

pub fn configured_github_repo() -> String {
    if let Ok(env_val) = std::env::var("TORRENT_PLUS_GITHUB_REPO") {
        let trimmed = env_val.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    GITHUB_REPO.trim().to_string()
}

pub fn current_app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let numeric = trimmed.split(['-', '+', ' ']).next()?.trim();
    if numeric.is_empty() {
        return None;
    }
    let mut parts = numeric.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts
        .next()
        .map(|s| s.parse::<u64>())
        .transpose()
        .ok()?
        .unwrap_or(0);
    let patch = parts
        .next()
        .map(|s| s.parse::<u64>())
        .transpose()
        .ok()?
        .unwrap_or(0);
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

fn valid_sha256(digest: Option<&str>) -> Option<String> {
    let sha = digest?
        .trim()
        .trim_start_matches("sha256:")
        .to_ascii_lowercase();
    (sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
}

fn select_github_asset(release: &GitHubRelease) -> Option<&GitHubAsset> {
    release
        .assets
        .iter()
        .filter(|a| a.browser_download_url.starts_with("https://"))
        // Sin digest de GitHub no hay forma de verificar: no se ofrece.
        .filter(|a| valid_sha256(a.digest.as_deref()).is_some())
        .filter(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".exe") || lower.ends_with(".zip")
        })
        .max_by_key(|a| {
            let lower = a.name.to_ascii_lowercase();
            let mut score = 0i32;
            // El .exe suelto se instala sin descomprimir: es el formato preferido.
            if lower.ends_with(".exe") {
                score += 30;
            } else if lower.ends_with(".zip") {
                score += 10;
            }
            if lower.contains("portable") {
                score += 8;
            }
            if lower.contains("torrent") {
                score += 4;
            }
            if lower.contains("norton") {
                score -= 40;
            }
            score
        })
}

pub fn parse_github_release(
    json: &str,
    current_version: &str,
) -> Result<Option<UpdateManifest>, EngineError> {
    let release: GitHubRelease =
        serde_json::from_str(json).map_err(|error| EngineError::InvalidInput(error.to_string()))?;
    if release.draft || release.tag_name.trim().is_empty() {
        return Ok(None);
    }
    if !is_newer_version(current_version, &release.tag_name) {
        return Ok(None);
    }
    let (url, sha256) = match select_github_asset(&release) {
        Some(asset) => (
            asset.browser_download_url.clone(),
            valid_sha256(asset.digest.as_deref()).unwrap_or_default(),
        ),
        None => (release.html_url.clone(), String::new()),
    };
    if !url.starts_with("https://") {
        return Err(EngineError::InvalidInput(
            "La URL de actualización debe usar HTTPS.".to_string(),
        ));
    }
    let notes = if !release.body.trim().is_empty() {
        release.body.clone()
    } else {
        release.name.clone()
    };
    Ok(Some(UpdateManifest {
        channel: "github".to_string(),
        version: release.tag_name,
        url,
        sha256,
        notes,
        published_at: release.published_at,
        min_version: String::new(),
    }))
}

pub fn check_github_release(
    repo: &str,
    current_version: &str,
) -> Result<Option<UpdateManifest>, EngineError> {
    let repo = repo.trim().trim_matches('/');
    if repo.is_empty() || !repo.contains('/') {
        return Ok(None);
    }
    let api_url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let client = Client::builder().timeout(Duration::from_secs(10)).build()?;
    let text = client
        .get(&api_url)
        .header(
            reqwest::header::USER_AGENT,
            format!("TorrentPlus/{current_version}"),
        )
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()?
        .error_for_status()?
        .text()?;
    parse_github_release(&text, current_version)
}

pub fn parse_manifest(text: &str) -> Result<UpdateManifest, EngineError> {
    let manifest: UpdateManifest =
        serde_json::from_str(text).map_err(|error| EngineError::InvalidInput(error.to_string()))?;
    if manifest.channel.trim().is_empty()
        || manifest.version.trim().is_empty()
        || manifest.url.trim().is_empty()
        || manifest.sha256.trim().is_empty()
    {
        return Err(EngineError::InvalidInput(
            "Manifiesto de actualización incompleto.".to_string(),
        ));
    }
    if !manifest.url.starts_with("https://") {
        return Err(EngineError::InvalidInput(
            "La URL de actualización debe usar HTTPS.".to_string(),
        ));
    }
    Ok(manifest)
}

pub fn check_for_update(manifest_url: &str) -> Result<UpdateManifest, EngineError> {
    let url = manifest_url.trim();
    if !url.starts_with("https://") {
        return Err(EngineError::InvalidInput(
            "La URL del manifiesto debe usar HTTPS.".to_string(),
        ));
    }
    let client = Client::builder().timeout(Duration::from_secs(15)).build()?;
    let text = client.get(url).send()?.error_for_status()?.text()?;
    parse_manifest(&text)
}

pub fn download_and_verify(
    manifest: &UpdateManifest,
    target_dir: &Path,
) -> Result<PathBuf, EngineError> {
    if !manifest.url.starts_with("https://") && !manifest.url.starts_with("http://127.0.0.1") {
        return Err(EngineError::InvalidInput(
            "La descarga de actualización debe usar HTTPS.".to_string(),
        ));
    }
    let client = Client::builder()
        .timeout(Duration::from_secs(300))
        .build()?;
    let mut response = client.get(&manifest.url).send()?.error_for_status()?;
    let mut bytes = Vec::new();
    response.read_to_end(&mut bytes)?;
    let expected_hash = manifest.sha256.trim();
    if expected_hash.len() != 64 || !expected_hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(EngineError::InvalidInput(
            "La actualización no trae un SHA-256 válido; se cancela.".to_string(),
        ));
    }
    let actual = hex::encode(Sha256::digest(&bytes));
    if !actual.eq_ignore_ascii_case(expected_hash) {
        return Err(EngineError::InvalidInput(format!(
            "SHA-256 no coincide. Esperado {}, recibido {actual}.",
            manifest.sha256
        )));
    }
    std::fs::create_dir_all(target_dir)?;
    let raw_name = manifest
        .url
        .split('?')
        .next()
        .unwrap_or(&manifest.url)
        .rsplit('/')
        .next()
        .unwrap_or("");
    let file_name = raw_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    let file_name =
        if file_name.is_empty() || file_name.len() >= 120 || file_name.chars().all(|c| c == '.') {
            "TorrentPlus-update.zip".to_string()
        } else {
            file_name
        };
    let output = target_dir.join(format!(
        "{}-{}",
        manifest
            .version
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"),
        file_name
    ));
    std::fs::write(&output, bytes)?;
    Ok(output)
}

/// Descarga la actualización en segundo plano; el receptor entrega la ruta o el error.
pub fn spawn_download(manifest: UpdateManifest) -> Receiver<Result<PathBuf, String>> {
    let (tx, rx) = mpsc::channel();
    let portable_root =
        crate::paths::detect_portable_root().or_else(|| Some(crate::paths::exe_dir()));
    let target_dir =
        crate::paths::default_download_dir(portable_root.as_deref()).join("Actualizaciones");
    std::thread::spawn(move || {
        let _ =
            tx.send(download_and_verify(&manifest, &target_dir).map_err(|error| error.to_string()));
    });
    rx
}

/// Reemplaza el `.exe` en ejecución. Windows permite renombrar un ejecutable
/// abierto, así que se renombra el actual y se copia el nuevo encima; si la
/// copia falla, se restaura el original.
pub fn swap_binary(current: &Path, downloaded: &Path) -> Result<(), EngineError> {
    let backup = current.with_extension("old.exe");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(current, &backup)?;
    if let Err(error) = std::fs::copy(downloaded, current) {
        let _ = std::fs::rename(&backup, current);
        return Err(error.into());
    }
    Ok(())
}

/// Instala la actualización y arranca la versión nueva; quien llama debe cerrar
/// la app después.
pub fn install_update(downloaded: &Path) -> Result<PathBuf, EngineError> {
    if !downloaded
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        return Err(EngineError::InvalidInput(
            "La actualización descargada no es un ejecutable .exe.".to_string(),
        ));
    }
    let exe = std::env::current_exe()?;
    swap_binary(&exe, downloaded)?;
    launch_after_update(&exe)?;
    Ok(exe)
}

/// El proceso viejo todavía tiene tomado el lock de instancia única: el nuevo
/// recibe `--after-update` y `main` espera a que se libere.
#[cfg(windows)]
fn launch_after_update(exe: &Path) -> Result<(), EngineError> {
    use std::os::windows::process::CommandExt;
    // DETACHED_PROCESS: sin consola ni conhost, igual que aria2c.
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    std::process::Command::new(exe)
        .arg("--after-update")
        .creation_flags(DETACHED_PROCESS)
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
fn launch_after_update(_exe: &Path) -> Result<(), EngineError> {
    Ok(())
}

/// Borra el `.old.exe` que dejó la última actualización.
pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old.exe"));
    }
}
