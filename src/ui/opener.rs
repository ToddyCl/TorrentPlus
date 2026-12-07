use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::engine::is_risky_executable;

/// Resuelve la carpeta existente más cercana: la propia ruta si ya es un directorio,
/// o el primer ancestro existente si el archivo/subcarpeta aún no se creó en disco.
pub fn resolve_existing_folder(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        return Some(path.to_path_buf());
    }
    path.ancestors()
        .skip(1)
        .find(|ancestor| !ancestor.as_os_str().is_empty() && ancestor.is_dir())
        .map(Path::to_path_buf)
}

/// Abre la carpeta; si recibe un archivo o una ruta aún no creada, abre la carpeta existente más cercana.
pub fn open_folder(path: impl AsRef<Path>) {
    if let Some(target) = resolve_existing_folder(path.as_ref()) {
        let _ = open::that_detached(target);
    }
}

/// Abre un archivo no ejecutable con el handler del sistema (sin lanzar PowerShell oculto).
pub fn open_path(path: impl AsRef<OsStr>) {
    let as_path = Path::new(path.as_ref());
    if as_path.is_dir() {
        open_folder(as_path);
        return;
    }
    if is_risky_executable(&as_path.to_string_lossy()) {
        return;
    }
    let _ = open::that_detached(path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn resolve_existing_folder_handles_dir_file_and_missing_nested_paths() {
        let root = TempDir::new().expect("temp dir");
        let existing_dir = root.path().join("downloads");
        std::fs::create_dir_all(&existing_dir).expect("create downloads dir");

        assert_eq!(
            resolve_existing_folder(&existing_dir),
            Some(existing_dir.clone())
        );

        let file_inside = existing_dir.join("movie.mkv");
        std::fs::write(&file_inside, b"partial").expect("write file");
        assert_eq!(
            resolve_existing_folder(&file_inside),
            Some(existing_dir.clone())
        );

        let missing_nested = existing_dir
            .join("UbuntuISO")
            .join("subdir")
            .join("disk.iso");
        assert_eq!(resolve_existing_folder(&missing_nested), Some(existing_dir));
    }
}
