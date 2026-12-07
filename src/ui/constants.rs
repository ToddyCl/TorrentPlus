pub const APP_NAME: &str = "Torrent+";
pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub struct PresetTorrent {
    pub id: &'static str,
    pub label: &'static str,
    pub size_label: &'static str,
    pub magnet_uri: &'static str,
    pub info_hash: &'static str,
}

pub const HIGH_SPEED_TEST_TORRENTS: &[PresetTorrent] = &[
    PresetTorrent {
        id: "ubuntu-24-04",
        label: "Ubuntu 24.04.4 Desktop ISO (Oficial)",
        size_label: "6.2 GB",
        info_hash: "ubuntu-24-04-4-desktop-amd64",
        magnet_uri: "https://releases.ubuntu.com/24.04/ubuntu-24.04.4-desktop-amd64.iso.torrent",
    },
    PresetTorrent {
        id: "big-buck-bunny",
        label: "Big Buck Bunny (1080p MP4)",
        size_label: "276 MB",
        info_hash: "dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c",
        magnet_uri: "magnet:?xt=urn:btih:dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c&dn=Big+Buck+Bunny&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce&tr=udp%3A%2F%2Fopen.stealth.si%3A80%2Fannounce&tr=udp%3A%2F%2Ftracker.torrent.eu.org%3A451%2Fannounce&ws=https%3A%2F%2Fwebtorrent.io%2Ftorrents%2F&xs=https%3A%2F%2Fwebtorrent.io%2Ftorrents%2Fbig-buck-bunny.torrent",
    },
    PresetTorrent {
        id: "sintel",
        label: "Sintel (Blender Open Movie)",
        size_label: "129 MB",
        info_hash: "08ada5a7a6183aae1e09d831df6748d566095a10",
        magnet_uri: "magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10&dn=Sintel&tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337%2Fannounce&tr=udp%3A%2F%2Fopen.stealth.si%3A80%2Fannounce&tr=udp%3A%2F%2Ftracker.torrent.eu.org%3A451%2Fannounce&ws=https%3A%2F%2Fwebtorrent.io%2Ftorrents%2F&xs=https%3A%2F%2Fwebtorrent.io%2Ftorrents%2Fsintel.torrent",
    },
];

pub struct VersionRelease {
    pub version: &'static str,
    pub date: &'static str,
    pub title: &'static str,
    pub changes: &'static [&'static str],
}

pub const VERSION_HISTORY: &[VersionRelease] = &[
    VersionRelease {
        version: "v1.1 Beta",
        date: "Actual",
        title: "Interfaz Beta translúcida nativa en Rust, nuevo logotipo y cero Chromium",
        changes: &[
            "Reconstrucción nativa completa en Rust (egui/eframe) sin Electron, Node ni Chromium (~95 MB de RAM).",
            "Réplica visual de la interfaz v1.1 Beta con vidrio oscuro ahumado sobre el fondo de palmeras al atardecer y modo oscuro por defecto.",
            "Nuevo logotipo vectorial P2P atardecer en ventana, cabecera y ejecutable sin dependencias externas.",
            "Paridad completa del motor aria2: mapa real de 180 segmentos de piezas y disponibilidad, tabla de peers en vivo, re-anuncio, prioridades de cola y herramientas de trackers/velocidad.",
        ],
    },
    VersionRelease {
        version: "v1.0",
        date: "Anterior",
        title: "Motor Gigabit: más conexiones, WebSeeds multicanal y control de velocidad",
        changes: &[
            "Persistencia automática de descargas completadas sin re-descargar ni saturar el disco al reiniciar.",
            "Sockets TCP optimizados, 250–400 conexiones simultáneas (o Sin límite) y manejo amplio de archivos.",
        ],
    },
    VersionRelease {
        version: "v0.9",
        date: "Anterior",
        title: "Rediseño visual Atardecer Palmeras con paneles translúcidos",
        changes: &[
            "Fondo panorámico de palmeras al atardecer con paneles translúcidos en modo Oscuro y Blanco.",
            "Paleta crepuscular armonizada con acentos lavanda, coral y verde esmeralda.",
        ],
    },
    VersionRelease {
        version: "v0.8",
        date: "Anterior",
        title: "Carpeta dedicada automática para cada descarga",
        changes: &[
            "Las descargas de un solo archivo (.iso, .mp4, .zip) se organizan dentro de su propia subcarpeta dedicada en Torrent+PLUS-Descargas.",
        ],
    },
    VersionRelease {
        version: "v0.6",
        date: "Anterior",
        title: "Aceleración Gigabit por TCP nativo y estabilidad en Windows",
        changes: &[
            "Cierre seguro de descriptores al eliminar archivos de disco y medidor de velocidad integrado.",
        ],
    },
    VersionRelease {
        version: "v0.4",
        date: "Anterior",
        title: "Empaquetador Crear .torrent y Test de Velocidad",
        changes: &[
            "Creación de archivos .torrent desde carpetas o archivos con cálculo SHA-1 y generación automática de enlace Magnet.",
        ],
    },
    VersionRelease {
        version: "v0.1",
        date: "Inicial",
        title: "Lanzamiento inicial del cliente BitTorrent T+ Torrent Plus",
        changes: &[
            "Soporte de enlaces Magnet y archivos .torrent con trackers de alta velocidad predeterminados.",
        ],
    },
];
