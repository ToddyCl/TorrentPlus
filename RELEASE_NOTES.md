# Torrent+ 1.2.2

Versión enfocada en los cuelgues que reportaron varios usuarios: la app se quedaba
trabada, no abría o el diálogo de archivos no aparecía.

## Descargar

Archivo: `TorrentPlus-1.2.2-win64.zip`

1. Extraé el ZIP en una carpeta.
2. Ejecutá `Torrent+.exe`.
3. Si SmartScreen avisa, usá **Más información → Ejecutar de todas formas** solo si lo bajaste de este repositorio oficial.

Si ya tenés la 1.2.x, el botón azul de arriba se actualiza solo con un clic.

## Qué se congelaba y cómo se arregló

- **Diálogo de archivos sin ventana padre**: podía abrirse detrás de la app y parecer que se colgó. Ahora el diálogo tiene a Torrent+ como dueño y siempre aparece al frente.
- **Escaneo de licencia en cada frame**: leer la carpeta del ejecutable 60 veces por segundo con el modal abierto causaba tirones. Ahora se hace una sola vez.
- **Vista previa de imágenes**: una foto grande se decodificaba en el hilo de la interfaz y bloqueaba segundos. Ahora se decodifica aparte y muestra "Cargando...".
- **Crear `.torrent`**: hashear cientos de GB bloqueaba toda la app varios minutos. Ahora corre en segundo plano y avisa cuando termina.
- **Probar trackers**: podía bloquear el motor decenas de segundos por un tracker muerto. Ahora los tiempos de espera son cortos.
- **Motor lento**: cada consulta a aria2 podía esperar 15 s y se encadenaban. Ahora el sondeo corta a los 3 s y un fallo aislado no marca el motor como caído.
- **Borrar con archivos**: el borrado de miles de archivos y su deduplicación bloqueaban el motor. Ahora usa un índice y borra en segundo plano.
- **Cerrar a la bandeja**: si el icono de bandeja no se creaba, la ventana no volvía. Ahora, sin bandeja, la X cierra la app.
- **Segundo doble clic**: la app salía en silencio cuando creía que ya estaba abierta. Ahora, si no puede traer la ventana al frente, avisa con un mensaje.
- **Arranque en disco de red**: ya no se sondea ni se crea la carpeta de descargas antes de mostrar la ventana.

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
