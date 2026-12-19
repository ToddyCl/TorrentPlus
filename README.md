<p align="center">
  <img src="resources/icon.png" width="112" alt="Torrent+">
</p>

<h1 align="center">Torrent+</h1>

<p align="center">
  Cliente BitTorrent nativo para Windows. Liviano, sin anuncios y sin Electron.
</p>

---

## Descargar

### Instalador (un clic)

Descargá [`instalador.cmd`](instalador.cmd), guardalo en una carpeta y hacé doble clic.
El instalador descarga la última versión de Torrent+ en `%LOCALAPPDATA%\TorrentPlus`,
verifica su **SHA-256** contra GitHub y abre la app.

Para autorizar de antemano la descarga de aria2 en una instalación por script:

```cmd
set TP_CHOICE=install
instalador.cmd
```

Usá `TP_CHOICE=skip` para omitir la descarga durante esa ejecución.

### Manual

1. Entrá a la sección **Releases** de este repositorio (barra lateral derecha).
2. Descargá el archivo:
   **`TorrentPlus-1.3.3-win64.zip`** o el ejecutable de la misma versión.
3. Guardá el archivo en una carpeta cualquiera.
4. Si descargaste el ZIP, hacé clic derecho y elegí **Extraer todo**.
5. Hacé doble clic en el ejecutable.
6. Si Windows muestra **"Windows protegió tu PC"**:
   - Clic en **Más información**.
   - Clic en **Ejecutar de todas formas** (solo si descargaste el archivo desde este repositorio oficial).
   - Esto aparece porque el `.exe` todavía no está firmado digitalmente, no porque tenga un virus.
7. Pegá un magnet o arrastrá un `.torrent` a la ventana.
8. Listo. Las descargas van a `Torrent+PLUS-Descargas` dentro de la carpeta de la app; podés cambiarla con **Cambiar ruta**.

### Verificar que la descarga es la oficial (opcional)

En PowerShell, dentro de la carpeta donde está el `.exe`:

```powershell
Get-FileHash .\Torrent+.exe -Algorithm SHA256
```

El resultado tiene que coincidir con el hash publicado en la Release y en `SHA256SUMS.txt`.

---

## Requisitos

- Windows 10 u 11, 64 bits.
- ~150 MB de RAM libre.
- Conexión a Internet.
- La primera vez, Torrent+ pide permiso de administrador para permitir en el firewall de Windows las conexiones entrantes de aria2c; sin eso descarga más lento. Si rechazás el aviso, no vuelve a preguntar.
- Torrent+ usa el `aria2c.exe` que ya tengas: en `resources\`, junto al `.exe`, en `%APPDATA%\TorrentPlus\bin`,
  en Descargas, en `%LOCALAPPDATA%\TorrentPlus` (o su `resources\`) o en el `PATH`. Si lo encuentra, no pregunta nada.
  Si falta, pregunta al abrir si querés descargar la versión oficial de aria2 (1.37.0).
  Si aceptás, verifica el ZIP por SHA-256 y guarda el motor en `%APPDATA%\TorrentPlus\bin`, sin permisos de administrador.
  Si elegís **No**, podés abrir la app y volver a decidir la próxima vez. Las descargas requieren el motor.

---

## Qué incluye

- Interfaz **Clásica** y **Beta** con el fondo de palmeras.
- Tabla de descargas con progreso, velocidad, ETA, seeds y peers.
- Inspector de archivos, peers, trackers e información del torrent.
- Agregar magnet, `.torrent` o enlace directo.
- Pausar, reanudar y eliminar descargas (con o sin archivos).
- Límites de velocidad, puerto de escucha, DHT, PEX y trackers.
- Test de velocidad.
- Creador de `.torrent` real (bencode + SHA-1).
- Persistencia de la cola y reanudación al abrir.
- Tema oscuro y claro.
- Una sola instancia: si ya está abierta, la enfoca.
- **Actualización automática** desde GitHub Releases: al abrir, si hay versión nueva la descarga, verifica el SHA-256, se reinicia y se reemplaza sola, sin tocar nada.
- **30 descargas simultáneas como mínimo**, sin tope: en **Velocidad Máxima** podés subir el valor todo lo que quieras y guardarlo con el motor en marcha. El único límite real es lo que aguanta tu PC y tu conexión.
- **Puerto de escucha estable** (se guarda entre sesiones) para poder abrirlo en el router y recibir conexiones entrantes.

Motor: `aria2c.exe` controlado por Rust vía JSON-RPC local.
Interfaz: `egui`/`eframe` con renderer OpenGL. Sin Chromium, Electron ni Node.

---

## Privacidad

- No tiene telemetría, cuentas, anuncios ni compras.
- No escribe claves de registro de inicio automático.
- No ejecuta archivos descargados: si hacés clic en un `.exe` descargado, te avisa y no lo abre.
- Los datos de la app viven en `%APPDATA%\TorrentPlus`.
- Las descargas quedan en la carpeta que elijas.

---

## Licencias (Stable / Beta / Dev)

- **Stable**: sin archivo. Funciones base.
- **Beta**: archivo `.txt` firmado con Ed25519, colocado al lado de `Torrent+.exe`.
- **Dev**: igual que Beta, pero con un token firmado con el nivel `dev`.

**El modo desarrollador no viene incluido en este repositorio ni en el ZIP público.** No hay ninguna clave estática en el código. Solo el dueño de la clave privada puede generar tokens Dev; si te pasaron uno, funciona, pero no podés generar más.

---

## Compilar desde el código

Necesitás Rust estable (el repo fija `1.98.1` en `rust-toolchain.toml`) y el toolchain MSVC.

```powershell
cargo build --release
cargo test
```

El `.exe` queda en `target\release\torrent-plus.exe`. Para probar la descarga opcional en una
instalación limpia, ejecutalo desde una carpeta fuera del repositorio en una cuenta sin aria2 instalado.

Para generar una licencia (solo el dueño de la clave privada):

```powershell
cargo run --release --bin license-gen -- issue beta X3W124 "Nombre" X3W124.txt
cargo run --release --bin license-gen -- issue dev dev "Desarrollador" "Modo desarrollador.txt"
```

La clave privada se lee de `%USERPROFILE%\.torrent-plus\keys\private.key` y **nunca** se sube al repositorio.

---

## Antivirus y SmartScreen

El `.exe` está **sin firma digital**. Eso hace que Windows SmartScreen y algunos antivirus (sobre todo Norton) muestren advertencias en binarios nuevos, especialmente en clientes P2P. No es un virus.

- No desactives tu antivirus.
- Si tu antivirus lo pone en cuarentena, reportá el falso positivo al fabricante con el hash del archivo.
- La solución definitiva es firmar el ejecutable con un certificado de code signing.

Más detalles en [`docs/NORTON-FALSO-POSITIVO.md`](docs/NORTON-FALSO-POSITIVO.md).

---

## Estado del proyecto

Versión **1.3.0**. Funciona en Windows. Pendientes conocidos:

- Firma digital del ejecutable.
- Pruebas de estrés de 24 h y torrents de 200 GB.
- Rollback automático si una actualización no arranca.

---

## Licencia

Código bajo **GPL-3.0-only**. Ver [`LICENSE`](LICENSE).

Incluye `aria2c.exe` (GPLv2 o posterior). Ver [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).
