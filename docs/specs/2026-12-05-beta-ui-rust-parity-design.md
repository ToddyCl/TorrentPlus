# Diseño: Torrent+ (Rust nativo) — Réplica Exacta de Interfaz v1.1 Beta y Nuevo Logo

**Fecha:** 2026-12-05  
**Proyecto:** `C:\Users\isaia\Desktop\TorrentPlus` (Rust + `eframe/egui` nativo, sin Chromium)  
**Referencia visual:** `C:\Users\isaia\Desktop\TorrentPlus+` (`DESIGN.md`, `src/components/beta/*`, `src/components/*`)

---

## 1. Alcance y Decisiones Confirmadas

1. **Solo interfaz Beta (`v1.1 Beta`):** Se elimina por completo el modo Clásica (`v1.0`), `UiMode::Classic` y el botón `Clásica` de la cabecera. Toda la aplicación usa únicamente la interfaz Beta moderna y limpia.
2. **Acceso directo para todos:** La interfaz Beta queda visible para todos los usuarios por defecto, sin ocultarse detrás de `license.is_beta()`. Se conserva `src/license.rs` intacto para `--license-check`, canales de actualización y compatibilidad con `Modo desarrollador.txt`.
3. **Nuevo logotipo (sin bloque `T+`):** Reemplazo completo de `resources/icon-source.png` (y regeneración de `icon.ico`, `icon.png`, `tray-dark.png`, `tray-light.png` vía `icon-gen`) por un emblema P2P moderno: **flecha de flujo descendente estilizada dentro de una órbita geométrica incompleta**, con degradado crepuscular (índigo nocturno → coral atardecer → verde esmeralda en nodo activo), renderizado también en la barra superior de `egui` junto al nombre **`Torrent+`**.
4. **Fidelidad estética sin Chromium:** Se replican colores, tipografía, radios redondeados, márgenes flotantes (`10px`), atmósfera de palmeras (`palms-bg.jpg` + textura suavizada para paneles de vidrio ahumado oscuro), barra superior minimalista, barra lateral completa listada y buscable, cola ordenable con columnas tabulares y panel inferior enfocado primero en **`Archivos`**.
5. **Paridad de motor y vistas en Rust:**
   - Se completan los datos que el motor Rust hoy deja vacíos (`bitfield` → `piece_segments`, `aria2.getPeers` para el torrent seleccionado → `peers` + `availability_segments`, `reannounce`, `move_queue` con `aria2.changePosition`, `test_all_trackers`, `remove_tracker`, `reset_trackers`, `refresh_best_trackers` y fases de progreso en `speedtest`).
   - Se divide `src/ui/app.rs` (actualmente >1100 líneas monolíticas) en módulos limpios (`theme.rs`, `widgets.rs`, `topbar.rs`, `sidebar.rs`, `torrents_panel.rs`, `inspector.rs`, `views.rs`, `modals.rs`).

---

## 2. Arquitectura Visual (Glass Costero Nocturno en `egui`)

### Fondo y Paneles Flotantes
- **Canvas raíz (`CentralPanel` sin borde ni relleno sólido):** Dibuja `palms-bg.jpg` centrado en modo `cover` + velo suave (`rgba(8, 10, 20, 92)` en oscuro / `rgba(252, 247, 255, 56)` en claro) para que las palmeras se distingan con claridad entre separaciones.
- **Separación entre paneles (`10px`):** Marco contenedor con `margin = 10px` y espaciado `10px` entre barra superior, columna lateral, cola central e inspector inferior.
- **Paneles translúcidos redondeados (`corner_radius = 16`, borde `1px` `rgba(255, 255, 255, 28)` en oscuro / `rgba(94, 78, 142, 56)` en claro):**
  - Se genera en memoria (una sola vez al cargar textura, sin costo por frame) `palms_bg_blur` mediante downsample/blur rápido con la librería `image` ya presente en `Cargo.toml`. Cada panel puede mostrar el tinte ahumado (`rgba(13, 15, 28, 208)` oscuro / `rgba(255, 252, 255, 228)` claro) sobre el fondo suavizado en sus rectángulos exactos para simular `backdrop-filter: blur(14px)` nativamente a 60 FPS y cero RAM extra.
- **Tema por defecto:** `Theme::Dark` normal por defecto (con interruptor `Oscuro / Blanco` en cabecera).

### TopBar (`54px` aprox., `rounding = 16`)
- **Izquierda:** Nuevo icono vectorial/PNG (`28x28` redondeado) + **`Torrent+`** (`14px bold`) + badge **`v1.1 Beta`** (`11px mono` pill) + cápsula de velocidad global en vivo (**`↓`** verde `#4ade80`/`#166534` y **`↑`** lavanda `#9d8df7`/`#57519c`, `tabular_nums` Consolas). Sin input de Magnet en el centro y sin barra `Archivo | Opciones | Ayuda`.
- **Derecha:** `+ .torrent` (botón primario esmeralda `#15803d` texto blanco), `Magnet / URL` (abre modal), grupo `Carpeta | Cambiar`, `Pausar todo` / `Reanudar todo` (visible cuando aplica actividad o pausa), e interruptor segmentado `Oscuro / Blanco`.

### Sidebar (`256px` fijo, `rounding = 16`)
- **Buscador superior (`rounding = 12`):** Filtrado instantáneo insensible a mayúsculas y tildes (`Máxima` coincide con `maxima`), con botón `×` limpiar.
- **Grupo `Descargas`:** Listado completo de las 7 categorías con icono + etiqueta + contador alineado a la derecha (`Todos`, `Descargando`, `En cola`, `Completados`, `Sembrando`, `Activos`, `Pausados`). Ítem activo resaltado en píldora completa `#5140b8` texto blanco.
- **Grupo `Herramientas`:** Listado completo de las 8 herramientas (`Proceso en tiempo real`, `Crear .torrent`, `Test de Velocidad`, `Trackers` + badge cantidad, `Velocidad Máxima`, `Actualizar app`, `Guía (Léeme)`, `Versión` + badge `v1.1 Beta`).
- **Pie compacto:** Indicador verde/ámbar `Motor aria2 C++`, puerto en escucha, peers totales y firma `Con amor de toddycl`.

### Cola de Descargas + Inspector Inferior
- **Cola central (`TorrentsPanel`, `rounding = 16`):**
  - Cabecera con título dinámico de categoría + contador + buscador por nombre o hash.
  - Barra de ordenamiento con los 8 criterios (`Cola`, `Nombre`, `Tamaño`, `Progreso`, `Bajada`, `Subida`, `ETA`, `Peers`) + flecha Asc/Desc + cabecera de columnas derechas alineadas.
  - **Estado vacío enriquecido:** Título `"No hay descargas en la cola"`, subtítulo explicativo de arrastrar `.torrent` o usar cabecera, botones **`+ Abrir .torrent`** y **`Pegar Magnet o URL`**, separador y 3 presets de prueba (`Ubuntu 24.04.4 Desktop ISO 6.2 GB`, `Big Buck Bunny 276 MB`, `Sintel 129 MB`).
  - **Filas en tarjeta redondeada (`rounding = 12`):** Nombre + pill de estado (`Metadatos`, `Descargando`, `En cola`, `Pausado`, `Sembrando`, `Completado`, `Error`) + barra de progreso redondeada con porcentaje + métricas tabulares alineadas + acciones por fila (`Subir/Bajar en cola` cuando está `En cola`, `Pausar`/`Reanudar`/`Reintentar` omitido en `Completado`, `Abrir carpeta`, `Eliminar`).
- **Inspector inferior (`rounding = 16`, siempre visible):**
  - Pestaño superior con 5 pestañas en píldoras (`Archivos` primera y por defecto, `Info`, `Peers`, `Trackers`, `Velocidad`) + botones rápidos `Re-anunciar` y `Copiar Magnet` + botón colapsar/expandir (`^ / v`).
  - Cuando no hay descarga seleccionada, ocupa una franja compacta sin robar espacio; al seleccionar una descarga se expande a `~250px`:
    - `Archivos`: tabla alineada con barra individual, tamaño, descargado, `%`, `Abrir` y `Carpeta`.
    - `Info`: componente **`PieceVisualBars`** (180 segmentos verticales reales de `Descargado` + `Disponibilidad`) y cuadrícula de 3 columnas (`Tiempo`, `Descargado`, `Vel. bajada`, `Vel. subida`, `Piezas`, `ETA`, `Hash`, `Trackers`, `Carpeta`).
    - `Peers`: tabla con IP/Peer, Tipo, `%`, Vel. Bajada, Vel. Subida, Descargado.
    - `Trackers`: lista + botón `Actualizar Tracker`.
    - `Velocidad`: gráfico lineal dual de 60 segundos (`Bajada` esmeralda con área suave + `Subida` violeta + grilla horizontal y escala pico).

### Vistas Secundarias de Herramientas y Modales
- **`Actualizar app` (Modal centrado):** Al hacer clic en `Actualizar app` en la barra lateral, abre un modal centrado estilo `UpdaterModal` (sin reemplazar la vista principal) usando la lógica segura existente en `src/updater.rs` (manifiesto JSON HTTPS, verificación SHA-256 y canal según licencia `src/license.rs`, con botón directo para abrir la carpeta donde se guardó el paquete verificado). No se agrega scraping de MediaFire ni auto-reemplazo sin repositorio configurado.
- **`Proceso en tiempo real` / `Crear .torrent` / `Test de Velocidad` / `Trackers` / `Velocidad Máxima` / `Guía (Léeme)` / `Versión`:** Vistas completas en el panel central estilizadas con tarjetas ahumadas y controles alineados:
  - `Proceso en tiempo real`: Tabla de colas + resumen en vivo + `PieceVisualBars` amplio + cuadrícula de verificación.
  - `Crear .torrent`: Selección múltiple de archivos/carpeta, ruta de salida, tamaño de pieza, trackers predeterminados editables, casilla sembrar al crear y tarjeta verde con InfoHash + botón `Copiar Magnet` al completar.
  - `Test de Velocidad`: Velocímetro semicircular dibujado con `egui::Painter`, tarjetas de Ping / Jitter / Descarga / Subida (Mbps y MB/s) / ISP / IP / Nodo y botón de ajuste automático recomendado.
  - `Trackers`: Botones `Probar todos`, `Importar Top Trackers`, `Restaurar`, agregar/quitar/activar trackers con insignia de estado y latencia en `ms`, y ajuste de conexiones máximas (`150 / 250 / 400 / Sin límite`).
  - `Velocidad Máxima`: Tarjetas visuales con botones rápidos de límite de bajada/subida, peers máximos, descargas simultáneas, puerto de escucha editable, carpeta de descargas y toggle de modo secuencial.
  - `Guía (Léeme)` y `Versión`: Tarjetas limpias alineadas al sistema visual (`v0.1` → `v1.0` → `v1.1 Beta`).
- **Modales y seguridad en `Archivos`:**
  - Modal centrado `Agregar Magnet / URL` (con soporte multi-enlace + presets) y `Confirmar eliminación` (con diálogo seguro).
  - En la pestaña `Archivos`: botón `Abrir`, botón `Carpeta`, botón `Ver` nativo en app para imágenes (`.png`, `.jpg`, `.jpeg`) usando la crate `image` ya presente (video/audio abren en el reproductor externo de Windows con `Abrir`, manteniendo ~95 MB RAM sin dependencias C de `ffmpeg`/`libmpv`), y diálogo de **confirmación previa** antes de ejecutar archivos riesgosos (`.exe`, `.msi`, `.bat`, `.cmd`, `.ps1`, `.vbs`, `.js`, `.scr`, `.com`, `.lnk`, `.reg`).

## 3. Alcance Fuera de Este Hito

- **Bandeja del sistema (Tray) y segundo plano:** No se agrega `tray-icon`/`muda` ni reenvío IPC en este hito; cerrar la ventana apaga limpiamente `aria2c.exe`. `icon-gen.rs` regenera igualmente los archivos `tray-dark.png` y `tray-light.png` en disco desde el nuevo `icon-source.png`.
- **Modo Clásico (`v1.0`):** Eliminado por completo por pedido del usuario (`UiMode::Classic` e interruptor `Clásica`).

## 4. Criterios de Verificación

1. `cargo test` pasa con todas las pruebas unitarias y de integración existentes más nuevas pruebas para filtros con tildes, mapeo de bitfield/peers, ordenamiento de cola, guardia de ejecutables y comandos de motor (`reannounce`, `move_queue`, `trackers`).
2. `cargo build --release` compila sin warnings críticos ni dependencias WebView/Chromium.
3. Captura real y revisión visual de la ventana compilada en modo **Oscuro** (predeterminado) y **Blanco**, verificando:
   - Nuevo logotipo en cabecera, icono de ventana/exe y archivos `resources/icon.*`.
   - Cero restos de interfaz Clásica ni texto bloque `T+` en icono.
   - Legibilidad, palmeras visibles entre paneles, contraste correcto y paridad funcional completa.
