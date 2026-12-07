# Torrent+ 1.2.1

Arreglos de seguridad y velocidad detectados en una auditoría interna.

## Descargar

Archivo: `TorrentPlus-1.2.1-win64.zip`

1. Extraé el ZIP en una carpeta.
2. Ejecutá `Torrent+.exe`.
3. Si SmartScreen avisa, usá **Más información → Ejecutar de todas formas** solo si lo bajaste de este repositorio oficial.

Si ya tenés la 1.2.0, no hace falta bajar nada: el botón azul de arriba aparece solo y se actualiza con un clic.

## Arreglos

- **La carpeta de descargas elegida ya no se pierde** al reiniciar la app.
- **"Eliminar con archivos" ya no borra la carpeta completa** de un torrent sembrado: solo borra los archivos de ese torrent. Era el único camino real a perder datos.
- **La actualización exige SHA-256 válido**: si GitHub no publica el hash, no se descarga ni se instala.
- **Nombre de archivo saneado** al guardar la actualización (no puede escribir fuera de su carpeta).
- **Si aria2 se cae, la app lo detecta** y el botón de reintentar ahora sí reinicia el motor (antes quedaba "descargando" congelado).
- **Si falla un reinicio del motor**, queda como error reintentable en vez de inservible hasta cerrar.
- **Ajustes a prueba de corte**: se guardan de forma atómica y un JSON roto se conserva como `.bad` en vez de perderse.
- **Versión visible correcta** en las propiedades del `.exe` (antes decía 1.1.0).

## Velocidad

- Límite de peers por torrent: 200 en vez de "sin límite" (evita miles de conexiones que no suman velocidad).
- Se quitó el tope fijo de 1 MB del buffer de recepción: Windows vuelve a ajustarlo solo.
- Trackers muertos se descartan antes (timeout 5/10 s en vez de 10/15).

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
