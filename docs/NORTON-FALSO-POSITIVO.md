# Torrent+ y el falso positivo de Norton

Norton marcaba las compilaciones anteriores como `IDP.HELU.PSD11`. **No es un virus**: es una detección conductual de Norton (motor de Avast/AVG / Gen Digital) que reacciona cuando un ejecutable **sin firma digital** lanza otro ejecutable de consola también sin firma (`resources\aria2c.exe`) y se comunica con él por RPC local.

## Qué se corrigió

1. `aria2c.exe` arranca con `DETACHED_PROCESS`, así que **no crea `conhost.exe`**.
2. Abrir carpetas/archivos usa `ShellExecuteW`, **sin `powershell.exe` oculto**.
3. Torrent+ **no ejecuta archivos descargados** (`.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`, etc.).
4. Empaquetado portable: el ejecutable vive junto a `resources\` y no depende de rutas de compilación.
5. Metadatos PE coherentes: `OriginalFilename` es `Torrent+.exe`, igual que el archivo real.
6. Perfil release sin `strip`, sin `conhost`, sin persistencia, sin elevación.

## Dónde está

- En este equipo, ejecutable visible: `C:\Users\isaia\Desktop\Torrent+.exe`
  - Sus recursos están en `C:\Users\isaia\Desktop\resources` (carpeta oculta), al lado del `.exe`.
- Release pública: `dist\TorrentPlus-1.1.0-win64.zip`
  - Dentro: `TorrentPlus-1.1.0\Torrent+.exe` + `resources\`.
- SHA-256 de `Torrent+.exe`: `7525E5814875770C8A6F7449AE5702CC7504A52B45FB33AF178ECF269D149044`

## Qué esperar en tu PC

- `Torrent+.exe` y `resources\aria2c.exe` siguen **sin firma Authenticode**. Norton puede seguir bloqueando por reglas viejas aunque el archivo sea nuevo.
- Si Norton lo bloquea, agregá la exclusión manual:
  1. Norton → Historial de seguridad → Cuarentena → restaurar `Torrent+.exe` / `aria2c.exe`.
  2. Norton → Seguridad → Análisis → Exclusiones → agregar `C:\Users\isaia\Desktop` (o solo el archivo y la carpeta `resources`).
  3. Norton → Configuración → Antivirus → **Elementos para excluir de Auto-Protect, SONAR y Download Intelligence** → agregar el `.exe` y `resources\aria2c.exe`.
  4. Norton → Data Protector → Exclusiones de proceso → agregar ambos.
- No desactives el antivirus completo.

## Reportar el falso positivo (gratis)

Paquete listo:

`C:\Users\isaia\Desktop\TorrentPlus\dist\TorrentPlus-Norton-FalsoPositivo.zip`

Pasos:

1. Entrá a `https://submissions.norton.com/`
2. Elegí **False positive** → **File**.
3. Completá:
   - Email.
   - Detection name: `IDP.HELU.PSD11`.
   - SHA-256: `7525E5814875770C8A6F7449AE5702CC7504A52B45FB33AF178ECF269D149044`.
   - Descripción: cliente BitTorrent propio en Rust; lanza `resources\aria2c.exe` para descargar; no tiene persistencia, no ejecuta archivos descargados, no pide admin. Falso positivo.
   - Archivo: el ZIP.
4. Enviar. Norton suele responder en ~48 h.

## Modo desarrollador

El binario público **no contiene ninguna clave de desarrollador**. El nivel Dev solo se activa con un token firmado con Ed25519 por el dueño de la clave privada. No hay clave estática en el código ni en el ZIP.

## Solución definitiva para el público

Sin un certificado de firma Authenticode de una CA reconocida, cada compilación nueva es un hash sin reputación y Norton/SmartScreen pueden alertar. Firmar el `.exe` (y `aria2c.exe`) es la única solución durable.
