# Torrent+ 1.1.0

Primera versión pública del cliente BitTorrent nativo para Windows.

## Descargar

Archivo: `TorrentPlus-1.1.0-win64.zip`

1. Extraé el ZIP en una carpeta.
2. Ejecutá `Torrent+.exe`.
3. Si SmartScreen avisa, usá **Más información → Ejecutar de todas formas** solo si lo bajaste de este repositorio oficial.

## Incluye

- Interfaz Clásica y Beta con fondo de palmeras.
- Descargas BitTorrent con motor `aria2c` (incluido).
- Magnet, `.torrent`, enlaces directos.
- Pausa, reanudación, límites de velocidad, trackers, DHT, PEX.
- Inspector de archivos, peers y trackers.
- Test de velocidad y creador de `.torrent`.
- Persistencia de la cola y reanudación.
- Sin Electron, Node, Chromium ni telemetría.

## Notas

- El ejecutable **no está firmado digitalmente**. Por eso Windows y algunos antivirus pueden mostrar advertencias en la primera ejecución.
- No desactives tu antivirus. Si lo detecta, reportá el falso positivo con el hash del archivo.
- El modo desarrollador no está incluido. Las licencias Beta/Dev son tokens firmados y solo las genera el dueño de la clave privada.
- Requiere Windows 10/11 de 64 bits.

## Verificación

El release incluye `SHA256SUMS.txt`. Podés comprobar el archivo con:

```powershell
Get-FileHash .\Torrent+.exe -Algorithm SHA256
```
