use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

const PUBLIC_KEY_HEX: &str = include_str!("../resources/license-public-key.txt");
const TOKEN_PREFIX: &str = "TP1";
const MAX_FILE_BYTES: u64 = 8 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LicenseTier {
    #[default]
    Stable,
    Beta,
    Dev,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicensePayload {
    pub v: u8,
    pub tier: LicenseTier,
    pub id: String,
    pub name: String,
    pub issued_unix: i64,
    pub expires_unix: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenseDetection {
    pub tier: LicenseTier,
    pub license: Option<LicensePayload>,
    pub warnings: Vec<String>,
}

impl LicenseDetection {
    pub fn stable() -> Self {
        Self {
            tier: LicenseTier::Stable,
            license: None,
            warnings: Vec::new(),
        }
    }

    pub fn is_beta(&self) -> bool {
        self.tier >= LicenseTier::Beta
    }

    pub fn is_dev(&self) -> bool {
        self.tier == LicenseTier::Dev
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LicenseError {
    #[error("licencia vacía")]
    Empty,
    #[error("formato de licencia inválido")]
    InvalidFormat,
    #[error("firma inválida")]
    InvalidSignature,
    #[error("clave pública inválida")]
    InvalidPublicKey,
    #[error("licencia vencida")]
    Expired,
    #[error("versión de licencia no soportada")]
    UnsupportedVersion,
    #[error("json inválido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("base64 inválido")]
    Base64,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn parse_public_key(raw: &str) -> Result<VerifyingKey, LicenseError> {
    let bytes = hex::decode(raw.trim()).map_err(|_| LicenseError::InvalidPublicKey)?;
    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| LicenseError::InvalidPublicKey)?;
    VerifyingKey::from_bytes(&arr).map_err(|_| LicenseError::InvalidPublicKey)
}

pub fn embedded_public_key() -> Result<VerifyingKey, LicenseError> {
    parse_public_key(PUBLIC_KEY_HEX)
}

pub fn sign_token(
    signing_key: &SigningKey,
    payload: &LicensePayload,
) -> Result<String, LicenseError> {
    let payload_bytes = serde_json::to_vec(payload)?;
    let signature = signing_key.sign(&payload_bytes);
    Ok(format!(
        "{TOKEN_PREFIX}.{}.{}",
        URL_SAFE_NO_PAD.encode(&payload_bytes),
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    ))
}

pub fn verify_token(
    public_key: &VerifyingKey,
    token: &str,
) -> Result<LicensePayload, LicenseError> {
    let token = token.trim();
    if token.is_empty() {
        return Err(LicenseError::Empty);
    }

    let token = token.strip_prefix("CLAVE:").unwrap_or(token).trim();

    let mut parts = token.split('.');
    let prefix = parts.next().ok_or(LicenseError::InvalidFormat)?;
    let payload_b64 = parts.next().ok_or(LicenseError::InvalidFormat)?;
    let signature_b64 = parts.next().ok_or(LicenseError::InvalidFormat)?;
    if prefix != TOKEN_PREFIX || parts.next().is_some() {
        return Err(LicenseError::InvalidFormat);
    }

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| LicenseError::Base64)?;
    let signature_bytes = URL_SAFE_NO_PAD
        .decode(signature_b64)
        .map_err(|_| LicenseError::Base64)?;
    let signature =
        Signature::from_slice(&signature_bytes).map_err(|_| LicenseError::InvalidSignature)?;

    public_key
        .verify_strict(&payload_bytes, &signature)
        .map_err(|_| LicenseError::InvalidSignature)?;

    let payload: LicensePayload = serde_json::from_slice(&payload_bytes)?;
    if payload.v != 1 {
        return Err(LicenseError::UnsupportedVersion);
    }
    if let Some(expires) = payload.expires_unix {
        if expires < now_unix() {
            return Err(LicenseError::Expired);
        }
    }
    Ok(payload)
}

pub fn extract_token(content: &str) -> Option<&str> {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let candidate = line.strip_prefix("CLAVE:").unwrap_or(line).trim();
        if let Some(idx) = candidate.find("TP1.") {
            return Some(&candidate[idx..]);
        }
    }
    None
}

pub fn is_license_filename(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".txt") || !lower.contains('.')
}

fn read_text(path: &Path) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn detect_license_with_key(dir: &Path, public_key: Option<&VerifyingKey>) -> LicenseDetection {
    let mut result = LicenseDetection::stable();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            result
                .warnings
                .push(format!("No se pudo leer la carpeta del ejecutable: {err}"));
            return result;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_license_filename(name) {
            continue;
        }
        let Some(content) = read_text(&path) else {
            continue;
        };

        if let Some(token) = extract_token(&content) {
            let Some(key) = public_key else {
                result
                    .warnings
                    .push(format!("{name}: no hay clave pública configurada"));
                continue;
            };
            match verify_token(key, token) {
                Ok(payload) => {
                    if payload.tier > result.tier {
                        result.tier = payload.tier;
                        result.license = Some(payload);
                    } else if payload.tier == result.tier && result.license.is_none() {
                        result.license = Some(payload);
                    }
                }
                Err(err) => {
                    if content.to_lowercase().contains("clave") {
                        result.warnings.push(format!("{name}: {err}"));
                    }
                }
            }
        }
    }

    result
}

pub fn detect_license(dir: &Path) -> LicenseDetection {
    match embedded_public_key() {
        Ok(key) => detect_license_with_key(dir, Some(&key)),
        Err(err) => {
            let mut result = detect_license_with_key(dir, None);
            result
                .warnings
                .push(format!("Clave pública no configurada: {err}"));
            result
        }
    }
}

/// Escanear la carpeta del exe cuesta I/O (y con antivirus, mucho más):
/// se hace una vez por proceso en vez de en cada frame.
pub fn cached_license() -> LicenseDetection {
    static CACHE: std::sync::OnceLock<LicenseDetection> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| detect_license(&crate::paths::license_dir()))
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32])
    }

    fn payload(tier: LicenseTier, expires_unix: Option<i64>) -> LicensePayload {
        LicensePayload {
            v: 1,
            tier,
            id: "X3W124".to_string(),
            name: "Amigo 1".to_string(),
            issued_unix: now_unix(),
            expires_unix,
        }
    }

    fn temp_dir() -> TempDir {
        tempfile::tempdir().expect("temp dir")
    }

    fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, content).expect("write license file");
        path
    }

    #[test]
    fn embedded_public_key_is_valid() {
        assert!(embedded_public_key().is_ok());
    }

    #[test]
    fn sign_and_verify_roundtrip() {
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        let decoded = verify_token(&key.verifying_key(), &token).expect("verify");
        assert_eq!(decoded.tier, LicenseTier::Beta);
        assert_eq!(decoded.id, "X3W124");
    }

    #[test]
    fn verify_accepts_clave_prefix() {
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        let decoded =
            verify_token(&key.verifying_key(), &format!("CLAVE: {token}")).expect("verify");
        assert_eq!(decoded.tier, LicenseTier::Beta);
    }

    #[test]
    fn tampered_token_is_rejected() {
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        let mut parts: Vec<&str> = token.split('.').collect();
        let mut payload_b64 = parts[1].to_string();
        payload_b64.replace_range(
            0..1,
            if payload_b64.starts_with('A') {
                "B"
            } else {
                "A"
            },
        );
        parts[1] = &payload_b64;
        let tampered = parts.join(".");
        assert!(verify_token(&key.verifying_key(), &tampered).is_err());
    }

    #[test]
    fn wrong_key_is_rejected() {
        let key = test_key();
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        assert!(verify_token(&other.verifying_key(), &token).is_err());
    }

    #[test]
    fn expired_license_is_rejected() {
        let key = test_key();
        let token =
            sign_token(&key, &payload(LicenseTier::Beta, Some(now_unix() - 60))).expect("sign");
        assert!(matches!(
            verify_token(&key.verifying_key(), &token),
            Err(LicenseError::Expired)
        ));
    }

    #[test]
    fn no_file_means_stable() {
        let dir = temp_dir();
        let detection = detect_license_with_key(dir.path(), Some(&test_key().verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Stable);
        assert!(detection.license.is_none());
    }

    #[test]
    fn beta_file_unlocks_beta() {
        let dir = temp_dir();
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        write(dir.path(), "X3W124.txt", &format!("CLAVE: {token}\n"));
        let detection = detect_license_with_key(dir.path(), Some(&key.verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Beta);
        assert_eq!(detection.license.expect("license").id, "X3W124");
    }

    #[test]
    fn signed_dev_token_unlocks_dev() {
        let dir = temp_dir();
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Dev, None)).expect("sign");
        write(
            dir.path(),
            "Modo desarrollador.txt",
            &format!("CLAVE: {token}\n"),
        );
        let detection = detect_license_with_key(dir.path(), Some(&key.verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Dev);
    }

    #[test]
    fn highest_tier_wins() {
        let dir = temp_dir();
        let key = test_key();
        let beta = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        let dev = sign_token(&key, &payload(LicenseTier::Dev, None)).expect("sign");
        write(dir.path(), "X3W124.txt", &format!("CLAVE: {beta}\n"));
        write(
            dir.path(),
            "Modo desarrollador.txt",
            &format!("CLAVE: {dev}\n"),
        );
        let detection = detect_license_with_key(dir.path(), Some(&key.verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Dev);
    }

    #[test]
    fn invalid_license_stays_stable() {
        let dir = temp_dir();
        write(dir.path(), "notas.txt", "CLAVE: TP1.invalido.invalido\n");
        let detection = detect_license_with_key(dir.path(), Some(&test_key().verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Stable);
        assert!(!detection.warnings.is_empty());
    }

    #[test]
    fn file_in_other_folder_is_ignored() {
        let parent = temp_dir();
        let child = parent.path().join("otra");
        fs::create_dir(&child).expect("create child");
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        write(&child, "X3W124.txt", &format!("CLAVE: {token}\n"));
        let detection = detect_license_with_key(parent.path(), Some(&key.verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Stable);
    }

    #[test]
    fn extensionless_license_file_is_accepted() {
        let dir = temp_dir();
        let key = test_key();
        let token = sign_token(&key, &payload(LicenseTier::Beta, None)).expect("sign");
        write(dir.path(), "X3W124", &format!("CLAVE: {token}\n"));
        let detection = detect_license_with_key(dir.path(), Some(&key.verifying_key()));
        assert_eq!(detection.tier, LicenseTier::Beta);
    }

    #[test]
    fn extract_token_finds_token_after_text() {
        let content = "esto es una nota\nCLAVE: TP1.abc.def\n";
        assert_eq!(extract_token(content), Some("TP1.abc.def"));
    }
}
