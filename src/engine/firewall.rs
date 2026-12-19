//! Abre el firewall de Windows para aria2c. Sin esa regla no entran conexiones
//! y solo se puede bajar de los peers que sí las aceptan: menos velocidad.

use std::path::{Path, PathBuf};

use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use sha2::{Digest, Sha256};

#[cfg(windows)]
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        hwnd: *mut core::ffi::c_void,
        operation: *const u16,
        file: *const u16,
        parameters: *const u16,
        directory: *const u16,
        show: i32,
    ) -> isize;
}

/// netsh siempre desde System32: se ejecuta como administrador, así que nunca
/// una versión del PATH.
fn netsh_path() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot")?;
    Some(PathBuf::from(root).join("System32").join("netsh.exe"))
}

/// Una regla por programa: si aria2c cambia de carpeta, corresponde otra regla.
pub fn rule_name(bin_path: &Path) -> String {
    let digest = Sha256::digest(bin_path.to_string_lossy().to_ascii_lowercase().as_bytes());
    format!("Torrent+ aria2c {}", &hex::encode(digest)[..12])
}

fn find(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// netsh devuelve 0 aunque no encuentre la regla: hay que buscar el nombre.
pub fn rule_exists(name: &str) -> bool {
    rule_query(name).is_some_and(|output| find(&output, name.as_bytes()))
}

fn rule_query(name: &str) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        // Sin conhost: una consola oculta lanzada por la app es lo que Norton marcaba.
        const DETACHED_PROCESS: u32 = 0x00000008;
        let output = Command::new(netsh_path()?)
            .args(["advfirewall", "firewall", "show", "rule", &format!("name={name}")])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(DETACHED_PROCESS)
            .output()
            .ok()?;
        Some(output.stdout)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Pide permiso de administrador (UAC) y crea la regla. `true` si Windows la lanzó;
/// `false` si el usuario rechazó el aviso.
pub fn request_rule(bin_path: &Path, name: &str) -> bool {
    #[cfg(windows)]
    {
        let Some(netsh) = netsh_path() else {
            return false;
        };
        let parameters = format!(
            "advfirewall firewall add rule name=\"{name}\" dir=in action=allow program=\"{}\" enable=yes",
            bin_path.display()
        );
        let (operation, file, parameters) = (wide("runas"), wide(&netsh.to_string_lossy()), wide(&parameters));
        // SAFETY: los tres punteros apuntan a buffers vivos durante toda la llamada.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                file.as_ptr(),
                parameters.as_ptr(),
                std::ptr::null(),
                0,
            )
        };
        result > 32
    }
    #[cfg(not(windows))]
    {
        let _ = (bin_path, name);
        false
    }
}

/// La primera vez pregunta, pide permiso y recuerda la decisión para no volver a molestar.
pub fn allow_inbound(bin_path: &Path, data_dir: &Path) {
    if !bin_path.is_file() {
        return;
    }
    let name = rule_name(bin_path);
    let memory = data_dir.join("firewall.rule");
    let remembered = std::fs::read_to_string(&memory).is_ok_and(|saved| saved.trim() == name);
    if remembered || rule_exists(&name) {
        return;
    }

    let answer = MessageDialog::new()
        .set_title("Torrent+")
        .set_description(
            "Para descargar más rápido, Torrent+ tiene que permitir en el firewall de Windows las \
             conexiones que llegan a su motor de descargas (aria2c). Windows te va a pedir permiso \
             de administrador.\n\n¿Continuar?",
        )
        .set_buttons(MessageButtons::YesNo)
        .show();
    if answer == MessageDialogResult::Yes {
        request_rule(bin_path, &name);
    }
    let _ = std::fs::create_dir_all(data_dir);
    let _ = std::fs::write(&memory, &name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_name_is_stable_and_ignores_letter_case() {
        let first = rule_name(Path::new(r"C:\Apps\aria2c.exe"));
        assert_eq!(first, rule_name(Path::new(r"c:\APPS\ARIA2C.EXE")));
        assert_ne!(first, rule_name(Path::new(r"C:\Otro\aria2c.exe")));
        assert!(first.starts_with("Torrent+ aria2c "));
    }

    #[test]
    fn rule_is_found_only_when_its_name_is_printed() {
        let output = b"\r\nNombre de regla:                      Torrent+ aria2c abc123\r\n";
        assert!(find(output, b"Torrent+ aria2c abc123"));
        assert!(!find(output, b"Torrent+ aria2c zzz999"));
    }

    #[test]
    #[cfg(windows)]
    fn unknown_rule_is_reported_as_missing() {
        assert!(!rule_exists("Torrent+ regla que no existe 9b7c"));
    }
}
