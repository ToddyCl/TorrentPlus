use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn parse_u64(value: &str) -> u64 {
    value.parse::<u64>().unwrap_or(0)
}

pub fn bytes_to_mbps(bytes_per_sec: u64) -> f64 {
    (bytes_per_sec as f64 * 8.0) / 1_000_000.0
}

pub fn format_aria2_speed_limit(bytes_per_sec: i64) -> String {
    if bytes_per_sec <= 0 {
        "0".to_string()
    } else {
        bytes_per_sec.max(1024).to_string()
    }
}

pub fn format_aria2_error_message(code: &str, raw_message: &str, save_path: &str) -> String {
    let raw = if raw_message.trim().is_empty() {
        format!("Error código {code}")
    } else {
        raw_message.trim().to_string()
    };
    let lower = raw.to_lowercase();
    if code == "9" || lower.contains("not enough disk space") || lower.contains("enospc") {
        return "Espacio insuficiente en disco. Libera espacio o cambia la carpeta de descargas y pulsa Reintentar.".to_string();
    }
    if code == "16"
        || code == "17"
        || lower.contains("permission")
        || lower.contains("access denied")
        || lower.contains("eperm")
        || lower.contains("eacces")
    {
        return format!(
            "Permiso denegado al escribir en {save_path}. Revisa permisos o antivirus. ({raw})"
        );
    }
    if lower.contains("name too long") || lower.contains("enametoolong") {
        return format!(
            "Ruta demasiado larga en Windows. Cambia la carpeta de descargas a una ruta más corta. ({raw})"
        );
    }
    if code == "2" || lower.contains("timeout") {
        return format!(
            "Tiempo de espera agotado al conectar con peers o servidor ({raw}). Pulsa Reintentar."
        );
    }
    raw
}

pub fn sanitize_folder_name(raw_name: &str) -> String {
    let mut cleaned = String::with_capacity(raw_name.len());
    for ch in raw_name.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push(' ');
        } else {
            cleaned.push(ch);
        }
    }
    let collapsed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_end_matches(['.', ' ']).trim().to_string();
    if trimmed.is_empty() {
        "Descarga".to_string()
    } else {
        trimmed
    }
}

pub fn get_single_file_folder_name(file_path: &str) -> String {
    let base = Path::new(file_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(file_path);
    let stem = Path::new(base)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(base);
    sanitize_folder_name(stem)
}

pub fn is_single_root_file_torrent(paths: &[String]) -> bool {
    if paths.len() != 1 {
        return false;
    }
    let path = &paths[0];
    !path.contains('/') && !path.contains('\\')
}

/// Normalizes Spanish text for case- and diacritic-insensitive matching.
pub fn normalize_es_text(value: &str) -> String {
    value
        .chars()
        .flat_map(|ch| match ch {
            'á' | 'à' | 'ä' | 'â' | 'Á' | 'À' | 'Ä' | 'Â' => ['a'].into_iter().take(1),
            'é' | 'è' | 'ë' | 'ê' | 'É' | 'È' | 'Ë' | 'Ê' => ['e'].into_iter().take(1),
            'í' | 'ì' | 'ï' | 'î' | 'Í' | 'Ì' | 'Ï' | 'Î' => ['i'].into_iter().take(1),
            'ó' | 'ò' | 'ö' | 'ô' | 'Ó' | 'Ò' | 'Ö' | 'Ô' => ['o'].into_iter().take(1),
            'ú' | 'ù' | 'ü' | 'û' | 'Ú' | 'Ù' | 'Ü' | 'Û' => ['u'].into_iter().take(1),
            'ñ' | 'Ñ' => ['n'].into_iter().take(1),
            other => [other].into_iter().take(1),
        })
        .collect::<String>()
        .to_lowercase()
        .trim()
        .to_string()
}

/// Returns true if launching this file on Windows executes code or scripts.
pub fn is_risky_executable(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase());
    matches!(
        ext.as_deref(),
        Some(
            "exe"
                | "msi"
                | "bat"
                | "cmd"
                | "ps1"
                | "vbs"
                | "vbe"
                | "js"
                | "jse"
                | "wsf"
                | "scr"
                | "com"
                | "lnk"
                | "reg"
                | "hta"
                | "pif"
                | "wsh"
                | "cpl"
                | "msc"
                | "jar"
                | "inf"
        )
    )
}

/// Returns true if the file is an image format supported natively by `image` (`png`, `jpg`, `jpeg`).
pub fn is_previewable_image(path: &str) -> bool {
    let ext = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase());
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg"))
}

fn base32_to_hex(raw: &str) -> Option<String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let clean = raw.trim_end_matches('=').to_uppercase();
    let mut bits = 0u32;
    let mut value = 0u32;
    let mut output = Vec::new();

    for ch in clean.bytes() {
        let idx = ALPHABET.iter().position(|candidate| *candidate == ch)?;
        value = (value << 5) | idx as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            output.push(((value >> bits) & 0xff) as u8);
        }
    }
    if output.len() == 20 {
        Some(hex::encode(output))
    } else {
        None
    }
}

pub fn extract_info_hash(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let lower = trimmed.to_lowercase();
    let marker = "xt=urn:btih:";
    if let Some(start) = lower.find(marker) {
        let raw = &trimmed[start + marker.len()..];
        let end = raw.find('&').unwrap_or(raw.len()).min(raw.len());
        let hash = &raw[..end];
        if hash.len() == 32 {
            return base32_to_hex(hash).or_else(|| Some(hash.to_lowercase()));
        }
        if hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Some(hash.to_lowercase());
        }
    }
    if trimmed.len() == 40 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(lower);
    }
    None
}

pub fn get_display_name_from_input(input: &str) -> String {
    let trimmed = input.trim();
    let lower = trimmed.to_lowercase();
    if let Some(start) = lower.find("dn=") {
        let raw = &trimmed[start + 3..];
        let end = raw.find('&').unwrap_or(raw.len());
        let encoded = raw[..end].replace('+', " ");
        if let Ok(decoded) = urlencoding::decode(&encoded) {
            if !decoded.trim().is_empty() {
                return decoded.into_owned();
            }
        }
    }
    if let Some(hash) = extract_info_hash(trimmed) {
        return format!("Torrent {}...", &hash[..10]);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let without_query = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
        if let Some(name) = without_query.rsplit('/').next() {
            if !name.is_empty() {
                return name.strip_suffix(".torrent").unwrap_or(name).to_string();
            }
        }
    }
    if lower.ends_with(".torrent") {
        return Path::new(trimmed)
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Descarga Torrent")
            .to_string();
    }
    "Obteniendo metadatos...".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_windows_safe() {
        assert_eq!(
            get_single_file_folder_name("Ubuntu 24.04.iso"),
            "Ubuntu 24.04"
        );
        assert_eq!(sanitize_folder_name("a<b>:c?"), "a b c");
        assert_eq!(sanitize_folder_name("..."), "Descarga");
    }

    #[test]
    fn detects_single_root_file() {
        assert!(is_single_root_file_torrent(&["file.iso".to_string()]));
        assert!(!is_single_root_file_torrent(&["dir/file.iso".to_string()]));
    }

    #[test]
    fn blocks_extended_windows_executable_types() {
        for risky in [
            "app.exe",
            "setup.msi",
            "run.bat",
            "script.ps1",
            "bad.hta",
            "link.lnk",
            "mod.jar",
        ] {
            assert!(is_risky_executable(risky), "expected risky: {risky}");
        }
        assert!(!is_risky_executable("movie.mkv"));
        assert!(!is_risky_executable("readme.txt"));
    }
}
