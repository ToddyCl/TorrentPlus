# Torrent+ 1.3.3

- Las descargas simultáneas arrancan en 30 y ya no tienen tope: podés subir el valor en **Velocidad Máxima** y aplicarlo sin reiniciar. El límite real es tu PC y tu conexión.
- La primera vez que se abre, Torrent+ pide permiso de administrador y habilita en el firewall de Windows las conexiones entrantes de aria2c, para descargar más rápido.
- Los enlaces en espera que aún no tienen tamaño aparecen en la cola y se cuentan como pendientes.
- La lista reutiliza los datos del motor al redibujarse y el historial se guarda en una sola operación cuando varias descargas terminan juntas.

# Torrent+ 1.3.2

- Al abrir, Torrent+ reutiliza aria2c si ya está disponible.
- Si falta, ofrece descargar la versión oficial, verifica el SHA-256 del ZIP y guarda el motor en `%APPDATA%\TorrentPlus\bin`.
- Si se omite la descarga, Torrent+ abre y vuelve a ofrecerla la próxima vez.

# Torrent+ 1.3.1

Un solo archivo: `Torrent+.exe` ya no necesita la carpeta `resources`.

## Descargar

Archivo: `TorrentPlus-1.3.1-win64.zip` (o el `Torrent+.exe` suelto)

1. Extraé el ZIP en una carpeta.
2. Ejecutá `Torrent+.exe`.
3. Si SmartScreen avisa, usá **Más información → Ejecutar de todas formas** solo si lo bajaste de este repositorio oficial.

Si ya tenés la 1.3.0, no hace falta bajar nada: se actualiza sola al abrir.

## Novedades

### aria2c va dentro del ejecutable
- `aria2c.exe` ahora está embebido en `Torrent+.exe` y se extrae a `%APPDATA%\TorrentPlus\bin` la primera vez que abrís la app.
- Podés copiar **solo** `Torrent+.exe` a otra PC o carpeta y funciona igual.
- Si el archivo extraído se borra o queda a medias, se vuelve a escribir solo al abrir.
- Si existe `resources\aria2c.exe` al lado del `.exe` (instalaciones viejas), se sigue usando ese.

### Actualizaciones más simples
- El actualizador ya prefería el `.exe` suelto; ahora ese único archivo trae todo, así que actualizar no deja nada pendiente.

## Notas

- El ejecutable **no está firmado digitalmente**. Por eso Windows y algunos antivirus pueden mostrar advertencias en la primera ejecución.
- La extracción de `aria2c.exe` desde el propio `.exe` puede parecer sospechosa a antivirus heurísticos. Es la misma `aria2c` oficial de siempre, solo que guardada dentro del ejecutable. Si tu antivirus la bloquea, agregá una exclusión para `%APPDATA%\TorrentPlus`.
- No desactives tu antivirus. Si lo detecta, reportá el falso positivo con el hash del archivo.
- El modo desarrollador no está incluido. Las licencias Beta/Dev son tokens firmados y solo las genera el dueño de la clave privada.
- Requiere Windows 10/11 de 64 bits.

## Verificación

El release incluye `SHA256SUMS.txt`. Podés comprobar el archivo con:

```powershell
Get-FileHash .\Torrent+.exe -Algorithm SHA256
```
