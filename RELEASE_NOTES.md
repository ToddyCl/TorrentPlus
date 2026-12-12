# Torrent+ 1.3.0

Actualización automática, mejores valores por defecto y más velocidad.

## Descargar

Archivo: `TorrentPlus-1.3.0-win64.zip`

1. Extraé el ZIP en una carpeta.
2. Ejecutá `Torrent+.exe`.
3. Si SmartScreen avisa, usá **Más información → Ejecutar de todas formas** solo si lo bajaste de este repositorio oficial.

Si ya tenés la 1.2.x, no hace falta bajar nada: se actualiza sola al abrir.

## Novedades

### Actualización automática
Al abrir, la app consulta GitHub y, si hay una versión nueva, la descarga, verifica el SHA-256, se reinicia y se reemplaza sola. Ya no hay que pulsar el botón ni volver a bajar el ZIP.

### Listo para descargar sin configurar nada
- **400 peers** por torrent por defecto.
- **12 descargas activas** en paralelo por defecto.
- Todo sigue siendo configurable en Ajustes.

### Más velocidad
- **Puerto de escucha fijo**: antes cambiaba en cada arranque, así que era imposible abrirlo en el router. Ahora se elige una vez, se guarda y se mantiene; si está ocupado, busca otro. Con el puerto abierto (TCP y UDP) recibís conexiones entrantes y bajás más rápido en torrents con pocas semillas.
- **DHT sobre IPv6** activado (más peers si tu conexión tiene IPv6).
- El test de velocidad ahora recomienda **subida sin límite** y 400 peers. Capar la subida no protege los ACKs y reduce la reciprocidad con otros peers, lo que puede frenar la bajada.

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
