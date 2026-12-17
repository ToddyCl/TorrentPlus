use std::env;
use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use sha2::{Digest, Sha256};

const ZIP_URL: &str = "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip";
const ZIP_ENTRY: &str = "aria2-1.37.0-win-64bit-build1/aria2c.exe";
const ZIP_SHA256: &str = "67d015301eef0b612191212d564c5bb0a14b5b9c4796b76454276a4d28d9b288";
const EXE_SHA256: &str = "be2099c214f63a3cb4954b09a0becd6e2e34660b886d4c898d260febfe9d70c2";
const MAX_ARTIFACT_BYTES: u64 = 8 * 1024 * 1024;

pub(crate) fn prepare_binary(portable: PathBuf, exe_dir: &Path, data_dir: &Path) -> PathBuf {
    let cached = data_dir.join("bin").join("aria2c.exe");
    let search_path = env::var_os("PATH").unwrap_or_default();
    // Ya descargado: junto al .exe, en resources\, en la caché, en Descargas/Escritorio o en el PATH.
    let local_install = dirs::data_local_dir().map(|dir| dir.join("TorrentPlus"));
    let known_dirs = [
        Some(exe_dir.to_path_buf()),
        dirs::download_dir(),
        dirs::desktop_dir(),
        local_install.clone(),
        local_install.map(|dir| dir.join("resources")),
    ];
    let path_candidates = known_dirs
        .into_iter()
        .flatten()
        .chain(env::split_paths(&search_path).filter(|dir| dir.is_absolute()))
        .map(|dir| dir.join("aria2c.exe"));
    if let Some(existing) = find_binary(&portable, &cached, path_candidates) {
        return existing;
    }

    let choice = env::var("TP_CHOICE").map(|value| value.to_ascii_lowercase());
    let download = match choice.as_deref() {
        Ok("install") => true,
        Ok("skip") => false,
        _ => MessageDialog::new()
            .set_title("Torrent+")
            .set_description(
                "Falta aria2c, el motor de descargas de Torrent+. ¿Quieres descargarlo e instalarlo ahora? \
                 Si eliges No, podrás abrir la app y volver a decidir la próxima vez.",
            )
            .set_buttons(MessageButtons::YesNo)
            .show()
            == MessageDialogResult::Yes,
    };

    if download {
        match download_binary(&cached) {
            Ok(()) => return cached,
            Err(error) => {
                MessageDialog::new()
                    .set_title("Torrent+")
                    .set_level(MessageLevel::Error)
                    .set_description(format!(
                        "No se pudo instalar aria2c. Puedes volver a intentarlo al abrir Torrent+ de nuevo.\n\n{error:#}"
                    ))
                    .show();
            }
        }
    }
    portable
}

fn find_binary(
    portable: &Path,
    cached: &Path,
    path_candidates: impl Iterator<Item = PathBuf>,
) -> Option<PathBuf> {
    if portable.is_file() {
        return Some(portable.to_path_buf());
    }
    if let Ok(file) = fs::File::open(cached) {
        let mut bytes = Vec::new();
        if file
            .take(MAX_ARTIFACT_BYTES + 1)
            .read_to_end(&mut bytes)
            .is_ok()
            && hex::encode(Sha256::digest(&bytes)) == EXE_SHA256
        {
            return Some(cached.to_path_buf());
        }
    }
    path_candidates.into_iter().find(|path| path.is_file())
}

fn download_binary(destination: &Path) -> Result<()> {
    let response = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()?
        .get(ZIP_URL)
        .send()
        .context("No se pudo descargar el ZIP oficial")?
        .error_for_status()?;
    let mut bytes = Vec::new();
    response
        .take(MAX_ARTIFACT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_ARTIFACT_BYTES,
        "El ZIP supera el tamaño esperado."
    );
    install_zip(bytes, destination)
}

fn install_zip(bytes: Vec<u8>, destination: &Path) -> Result<()> {
    ensure!(
        hex::encode(Sha256::digest(&bytes)) == ZIP_SHA256,
        "El SHA-256 del ZIP no coincide con la versión oficial."
    );
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut executable = archive.by_name(ZIP_ENTRY)?;
    let directory = destination
        .parent()
        .context("Falta la carpeta de instalación")?;
    fs::create_dir_all(directory)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    io::copy(&mut executable, temporary.as_file_mut())?;
    temporary.persist(destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reuses_a_portable_binary_before_the_cache_or_path() {
        let portable = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/aria2c.exe");
        assert_eq!(
            find_binary(&portable, &portable, std::iter::empty()),
            Some(portable)
        );
    }

    #[test]
    fn finds_aria2c_beside_the_exe_without_asking() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let portable = dir.path().join("resources").join("aria2c.exe");
        let cached = dir.path().join("bin").join("aria2c.exe");
        let beside = dir.path().join("aria2c.exe");
        fs::write(&beside, b"stub")?;
        assert_eq!(
            find_binary(&portable, &cached, std::iter::once(beside.clone())),
            Some(beside)
        );
        Ok(())
    }

    #[test]
    fn reuses_verified_cache_and_falls_back_to_path_for_corrupt_cache() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let portable = dir.path().join("missing.exe");
        let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/aria2c.exe");
        let cached = dir.path().join("aria2c.exe");
        assert_eq!(
            find_binary(&portable, &known, std::iter::empty()),
            Some(known.clone())
        );
        fs::write(&cached, b"partial download")?;
        assert_eq!(find_binary(&portable, &cached, std::iter::empty()), None);
        assert_eq!(
            find_binary(&portable, &cached, std::iter::once(known.clone())),
            Some(known)
        );
        Ok(())
    }

    #[test]
    fn invalid_zip_leaves_destination_untouched() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let destination = dir.path().join("aria2c.exe");
        fs::write(&destination, b"existing")?;
        assert!(install_zip(b"invalid archive".to_vec(), &destination).is_err());
        assert_eq!(fs::read(destination)?, b"existing");
        Ok(())
    }
}
