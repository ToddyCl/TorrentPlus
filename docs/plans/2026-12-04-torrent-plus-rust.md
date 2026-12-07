# Plan de reconstrucción — Torrent+ (Rust nativo, sin Chromium)

**Fecha:** 2026-12-04  
**Estado:** propuesta para aprobar o rechazar. No se ha modificado ningún archivo del proyecto.  
**Proyecto actual:** `C:\Users\isaia\Desktop\TorrentPlus+`  
**Nombre nuevo:** `Torrent+` (visible). Interno: `TorrentPlus`.

---

## 0. Decisiones confirmadas

| Tema | Decisión |
|---|---|
| Nombre | **Torrent+** en la interfaz, ventana, bandeja, README e instalador. `TorrentPlus.exe`, carpeta `TorrentPlus` y datos `TorrentPlus` solo donde el `+` puede romper rutas, URLs o scripts. |
| UI | **egui / eframe nativo**. Se reconstruye la interfaz Beta actual “tal cual” visualmente, sin React, sin Electron, sin WebView2, sin Chromium. |
| Motor | **aria2c.exe como sidecar**, controlado directamente por Rust. Se mantiene la buena velocidad de descarga actual. |
| Capas eliminadas | Electron, Node, `utilityProcess`, IPC, preload, Vite/React, WebTorrent del navegador y cualquier WebView2/Chromium. |
| Fondo | Se mantiene `palms-bg.jpg` (palmeras al atardecer). |
| Licencias | **Ed25519**: 2 licencias beta firmadas para 2 amigos, sin vencimiento. Archivo de desarrollador con la clave indicada. |
| Updates | **GitHub Releases**: canal stable y canal beta. |
| Limpieza | El respaldo y la app Electron vieja se borran **solo después de que apruebes la versión nueva funcionando**. La carpeta de descargas no se borra nunca. |
| Icono | Monograma **T+** con degradado atardecer; se muestran 2–3 variantes antes de elegir. |

### Hallazgo sobre “la música integrada”

No encontré música de fondo en el código ni archivos de audio en el proyecto. Lo único que reproduce audio es la **vista previa de archivos descargados** (`MediaPreviewModal`).

- No hay música que borrar.
- Si por “música integrada” te referís a esa vista previa de audio, se elimina y se conservan video/imágenes.
- Si te referís a otra cosa, decime dónde la ves antes de aprobar.

---

## 1. La decisión técnica que cambió el plan

Tauri y Electron usan motores web (WebView2/Chromium). Para cumplir “cero Chromium” de verdad, la interfaz se reescribe en **egui**, una toolkit nativa de Rust que dibuja con GPU y no carga ningún motor web.

**Consecuencia:** la Beta actual no se puede “copiar y pegar” porque está hecha en React/CSS. Se reconstruye con los mismos colores, medidas, paneles, tipografía y distribución, pero el render es nativo. Algunos efectos se aproximan:

- `backdrop-filter: blur(14px)` de CSS se reemplaza por un fondo pre-desenfocado + paneles translúcidos. Se ve muy parecido y consume menos.
- Animaciones CSS se recrean con interpolación de egui.
- Los textos y bordes pueden diferir 1–2 px por el renderizador nativo.
- No hay DOM, por lo que no hay “inspeccionar elemento”; habrá un panel de debug propio.

El objetivo es **paridad visual y funcional**, no copiar el código React.

---

## 2. Arquitectura objetivo

```
┌──────────────────────────────────────────────┐
│ UI nativa egui/eframe                        │
│ - Beta reconstruida (y Clásica v1.0)         │
│ - Tabla, sidebar, inspector, modales         │
│ - Fondo de palmeras y tema oscuro/claro      │
└──────────────────┬───────────────────────────┘
                   │ llamadas Rust directas (sin IPC)
┌──────────────────▼───────────────────────────┐
│ Núcleo Rust                                  │
│ - Estado, persistencia y configuración       │
│ - Licencias Ed25519 (stable/beta/dev)        │
│ - Tray, diálogos, updater, single instance   │
│ - Servidor local de media (solo si se queda) │
└──────────────────┬───────────────────────────┘
                   │ JSON-RPC en 127.0.0.1 (sin Node)
┌──────────────────▼───────────────────────────┐
│ aria2c.exe (C++ nativo)                      │
│ - TCP/DHT/trackers/webseeds                  │
│ - Escritura directa a disco                  │
└──────────────────────────────────────────────┘
```

**Cuello de botella eliminado:** hoy el flujo es UI React → IPC → Electron main → `utilityProcess` Node → aria2. El nuevo es UI egui → Rust → aria2. Dos saltos menos y ningún proceso Chromium/Node.

---

## 3. Estructura nueva

```
TorrentPlus/
├─ Cargo.toml
├─ build.rs
├─ src/
│  ├─ main.rs
│  ├─ app.rs
│  ├─ config.rs
│  ├─ paths.rs
│  ├─ version.rs
│  ├─ license.rs
│  ├─ updater.rs
│  ├─ engine/
│  │  ├─ mod.rs
│  │  ├─ aria2.rs
│  │  ├─ state.rs
│  │  ├─ torrents.rs
│  │  ├─ trackers.rs
│  │  ├─ completed.rs
│  │  ├─ create_torrent.rs
│  │  └─ speedtest.rs
│  ├─ platform/
│  │  ├─ mod.rs
│  │  ├─ tray.rs
│  │  ├─ dialogs.rs
│  │  ├─ single_instance.rs
│  │  ├─ media_server.rs
│  │  └─ process.rs
│  └─ ui/
│     ├─ mod.rs
│     ├─ theme.rs             # tokens exactos de index.css
│     ├─ widgets/             # botones, filas, pills, barras, scroll
│     ├─ classic/
│     ├─ beta/
│     └─ views/               # descargas, archivos, peers, trackers, etc.
├─ resources/
│  ├─ aria2c.exe
│  ├─ defaultTrackers.json
│  ├─ palms-bg.jpg
│  ├─ palms-bg-blur.jpg       # fondo pre-desenfocado para el efecto glass
│  ├─ icon.ico
│  ├─ icon.png
│  └─ tray-*.png
├─ tests/
├─ docs/
│  ├─ specs/
│  └─ plans/
├─ scripts/
│  ├─ dev.ps1
│  ├─ build.ps1
│  ├─ package.ps1
│  └─ make-license.rs
├─ dist/
├─ release/
├─ .gitignore
└─ README.md
```

### Movimiento desde el proyecto actual

| Actual | Nuevo | Acción |
|---|---|---|
| `electron/bin/aria2c.exe` | `resources/aria2c.exe` | Copiar |
| `electron/defaultTrackers.json` | `resources/defaultTrackers.json` | Copiar |
| `src/assets/palms-bg.jpg` | `resources/palms-bg.jpg` | Copiar y generar versión blur |
| `electron/aria2Service.mjs` | `src/engine/*` | Portar a Rust |
| `electron/main.mjs` | `src/app.rs` + `src/platform/*` | Portar a Rust |
| `electron/preload.cjs` | — | Eliminar |
| `electron/updaterService.mjs` | `src/updater.rs` | Portar |
| `electron/speedtestService.mjs` | `src/engine/speedtest.rs` | Portar |
| `electron/torrentHelpers.mjs` | `src/engine/*` | Portar |
| `src/components/*` | `src/ui/*` | Referencia visual; reescribir en egui |
| `src/hooks/useTorrentEngine.ts` | `src/app.rs` + `src/engine/state.rs` | Referencia; reescribir |
| `src/utils/torrentFilters.mjs` | `src/engine/filters.rs` | Portar |
| `tests/core.test.mjs` | `tests/*.rs` | Portar casos |
| `docs/` | `docs/` | Copiar y actualizar |
| `DESIGN.md`, `PRODUCT.md`, `README.md` | `docs/` + `README.md` | Reescribir |
| `.impeccable/` | — | Archivar; no va al nuevo proyecto |
| `Torrent+PLUS-Descargas/` | Se queda | **No mover, no borrar** |

No se copian `node_modules`, `release`, `dist` ni descargas.

---

## 4. Nombre y renombrado

- Visible: **Torrent+**
- Marca corta: **T+**
- Slug: `torrent-plus`
- Ejecutable: `TorrentPlus.exe`
- Carpeta: `TorrentPlus`
- Datos: `%APPDATA%\TorrentPlus`
- Instalador: `TorrentPlus-Setup-<version>.exe`
- Ventana: `Torrent+ — Cliente BitTorrent`
- Tray: `Torrent+`
- Versión estable: `Torrent+ v1.0`
- Versión beta: `Torrent+ v1.1 Beta`

**Por qué no `Torrent+.exe`:** el `+` es legal en Windows, pero rompe argumentos de línea de comandos, URLs, scripts de PowerShell, algunos instaladores y el actualizador. La regla será: **“Torrent+” donde lo ve el usuario; `TorrentPlus` donde lo usa el sistema.**

### Migración

Datos viejos en `%APPDATA%\Torrent+PLUS`:

- `settings.json`
- `aria2.session`
- `aria2-meta.json`
- `aria2-completed.json`
- `dht.dat`
- `torrents-cache/`

La app nueva los copia a `%APPDATA%\TorrentPlus` la primera vez. No borra los originales. También detecta la carpeta de descargas vieja `Torrent+PLUS-Descargas`.

---

## 5. Acceso: stable / beta / desarrollador

### Archivos junto al `.exe`

Se buscan únicamente en `current_exe().parent()`.

- Desarrollador: `Modo desarrollador.txt` (y `Modo desarrolador.txt` por compatibilidad).
- Beta: cualquier `.txt` con una licencia beta válida. Ejemplos: `X3W124.txt`, `K9P2M7.txt`.
- Se leen como máximo 8 KB por archivo.
- Se acepta `CLAVE: <token>` o el token solo.

### Niveles

| Archivo | Nivel | Interfaz | Updates | Extras |
|---|---|---|---|---|
| Ninguno | Stable | Clásica v1.0 | Stable | — |
| `X3W124.txt` válido | Beta | Beta v1.1 | Stable/Beta | — |
| `Modo desarrollador.txt` válido | Dev | Beta v1.1 | Stable/Beta/local | Panel dev, logs, build info |
| Inválido | Stable | Clásica v1.0 | Stable | Aviso discreto |

- Gana el nivel más alto: dev > beta > stable.
- Sin licencia, el botón Beta no aparece.
- Con licencia, se puede alternar Clásica/Beta.
- Stable arranca en Clásica; Dev arranca en Beta.

### Licencias Ed25519

- La app lleva solo la clave pública.
- La clave privada se guarda fuera del proyecto: `C:\Users\isaia\.torrent-plus\keys\`.
- Cada licencia es un archivo `.txt` firmado.
- Sin la clave privada no se pueden fabricar licencias nuevas.
- Una licencia copiada funciona en otro PC. Para 2 amigos es aceptable.
- Si querés limitar por PC o revocar, se agrega HWID o activación online en otra fase.

### Entrega a amigos

Se generan 2 licencias beta:

- `X3W124.txt`
- `K9P2M7.txt`

Cada una con su token firmado. Instrucciones:

1. Descargar el ZIP portable de Torrent+.
2. Poner el `.txt` al lado de `TorrentPlus.exe`.
3. Abrir la app: aparece la Beta.
4. No borrar ni renombrar el `.txt`.

---

## 6. Updates beta

### Canales

- Stable: sin licencia.
- Beta: con licencia beta o dev.
- Dev: además puede usar un manifiesto local para probar builds.

### Manifiesto

```json
{
  "channel": "beta",
  "version": "1.1.0-beta.1",
  "url": "https://.../TorrentPlus-1.1.0-beta.1.zip",
  "sha256": "...",
  "notes": "Cambios de la beta",
  "published_at": "2026-12-04T00:00:00Z",
  "min_version": "1.0.0"
}
```

- Descarga, verifica SHA-256, extrae y aplica al reiniciar.
- Hash incorrecto = cancela.
- Guarda la versión anterior para rollback.
- No permite bajar de versión salvo en modo dev.

### GitHub Releases

- `v1.0.0` → stable
- `v1.1.0-beta.1` → beta/prerelease

**Pendiente:** nombre de usuario/repositorio de GitHub y si el repo será público (recomendado para que el updater no necesite token).

---

## 7. Paridad visual con la Beta actual

Se copian los tokens reales de `src/index.css` a `src/ui/theme.rs`.

### Tipografía

- Display/sans: `Segoe UI`, luego `Inter`, luego sistema.
- Mono: `JetBrains Mono`, luego `Consolas`.
- Números tabulares para velocidades, tamaños y tiempos.

### Colores oscuros (base)

| Token | Valor |
|---|---|
| Fondo app | `rgba(15, 13, 28, 0.58)` |
| Menubar | `rgba(18, 16, 34, 0.92)` |
| Toolbar | `rgba(23, 20, 42, 0.88)` |
| Sidebar | `rgba(20, 18, 38, 0.90)` |
| Panel | `rgba(22, 19, 40, 0.90)` |
| Panel sólido | `rgba(24, 21, 44, 0.96)` |
| Header | `rgba(32, 28, 58, 0.92)` |
| Fila alterna | `rgba(27, 23, 48, 0.58)` |
| Fila hover | `rgba(167, 139, 250, 0.15)` |
| Fila seleccionada | `rgba(124, 98, 218, 0.32)` |
| Texto primario | `#f5f3ff` |
| Texto secundario | `#d6cee8` |
| Texto muted | `#9e94ba` |
| Acento azul | `#9d8df7` |
| Acento coral | `#f4978e` |
| Verde | `#22c55e` |
| Beta pane | `rgba(13, 15, 28, 0.80)` |
| Beta pane strong | `rgba(16, 18, 34, 0.90)` |
| Beta borde | `rgba(255, 255, 255, 0.11)` |
| Beta borde fuerte | `rgba(244, 151, 142, 0.36)` |
| Beta nav activo | `#5140b8` |

### Colores claros (base)

Se copian los tokens de `html[data-theme="light"]`: fondos `rgba(252, 247, 255, ...)`, textos `#1f1b33`, acentos `#57519c`, coral `#df6c77`, verde `#157a3c`.

### Estructura visual Beta

- Fondo de palmeras cubriendo toda la ventana, con velo oscuro.
- Paneles flotantes redondeados (`rounded-2xl` ≈ 12–16 px), borde fino y sombra.
- Top bar: marca `T+ Torrent+`, `v1.1 Beta`, velocidades, botones `+ .torrent`, `Magnet / URL`, `Abrir carpeta`, `Cambiar ruta`, `Pausar/Reanudar todo`, selector `Beta/Clásica`, selector `Oscuro/Blanco`.
- Sidebar: buscador, grupo Descargas (Todos, Descargando, En cola, Completados, Sembrando, Activos, Pausados), grupo Herramientas (Proceso, Crear .torrent, Test de Velocidad, Trackers, Velocidad Máxima, Actualizar app, Guía, Versión), pie con motor/puerto/peers y “Con amor de toddycl”.
- Tabla central: nombre, tamaño, progreso, bajada, subida, ETA, estado, acciones por fila.
- Inspector inferior: pestañas Archivos, Info/Piezas, Peers, Trackers, Velocidad; barras de piezas; acciones Abrir/Ver/Carpeta.
- Modales: Agregar torrent, Confirmar eliminación, Vista previa, Actualizador.
- Vistas completas: Crear Torrent, Speedtest, Velocidad Máxima, Trackers, Ajustes, Versión, Léeme.
- Estados vacíos, avisos/toasts, drag & drop, atajos.
- Tema oscuro por defecto; claro disponible.

### Efecto glass

`backdrop-filter: blur(14px)` no existe en egui. Se implementa así:

1. Generar `palms-bg-blur.jpg` una vez (desenfoque gaussiano fuerte).
2. Dibujar el fondo normal.
3. En las zonas de panel, dibujar la versión blur recortada + relleno translúcido + borde.
4. Resultado: vidrio esmerilado creíble, sin costo de blur en tiempo real.

### Verificación visual

- Capturas de la Beta actual en oscuro y claro.
- Capturas de la nueva app en las mismas resoluciones.
- Comparación lado a lado: colores, espaciados, tamaños de fuente, bordes, alineación.
- Ajustar hasta que sea indistinguible a simple vista salvo por la nitidez nativa.

---

## 8. Fases paso a paso

### Fase 0 — Respaldo, baseline y seguridad

- [ ] Revisar `git status`; hay cambios sin commitear.
- [ ] Crear rama `pre-rust` y commit del estado actual.
- [ ] Tag `legacy-electron-v1.1`.
- [ ] Copiar solo el código fuente (sin `node_modules`, `release`, `dist`, descargas) a un ZIP de respaldo.
- [ ] Respaldar `%APPDATA%\Torrent+PLUS`.
- [ ] Medir baseline: tamaño release (372 MB), `node_modules` (555 MB), RAM en reposo, RAM con 10 torrents, arranque, velocidad de descarga, CPU.
- [ ] **No tocar** `Torrent+PLUS-Descargas`.

**Entregable:** respaldo + tabla de métricas.  
**Criterio:** la app vieja sigue funcionando igual.

### Fase 1 — Aprobación del diseño

- [ ] Aprobar este plan.
- [ ] Confirmar el tema de “música integrada” (ver hallazgo).
- [ ] Confirmar repo de GitHub para updates.
- [ ] Escribir el documento de diseño final en `docs/superpowers/specs/`.
- [ ] Aprobación explícita antes de escribir código.

### Fase 2 — Proyecto Rust y estructura

- [ ] Crear `C:\Users\isaia\Desktop\TorrentPlus`.
- [ ] Inicializar Cargo y git.
- [ ] Crear carpetas de la sección 3.
- [ ] Copiar `aria2c.exe`, trackers y palmeras.
- [ ] Generar `palms-bg-blur.jpg`.
- [ ] Configurar dependencias: `eframe`, `egui`, `serde`, `serde_json`, `reqwest`, `tokio`, `tray-icon`, `rfd`, `single-instance`, `ed25519-dalek`, `sha2`, `hex`, `zip`, `tempfile`, `bencode`, `walkdir`, `sha1`.
- [ ] Configurar `build.rs` para icono y recursos.
- [ ] README y `.gitignore`.

**Entregable:** ventana nativa vacía.  
**Criterio:** `cargo run` abre sin Electron, sin Node y sin Chromium.

### Fase 3 — Núcleo Rust sin UI

- [ ] Rutas portable y `%APPDATA%\TorrentPlus`.
- [ ] Migración desde `%APPDATA%\Torrent+PLUS`.
- [ ] Instancia única y CLI (`--theme`, magnet, `.torrent`, `--smoke-test`).
- [ ] Lanzar/detener `aria2c.exe` con puerto aleatorio, secret, sesión, DHT y tuning actual.
- [ ] Cliente JSON-RPC de aria2.
- [ ] Modelo de estado equivalente a `TorrentItem`/`GlobalMetrics`.
- [ ] Agregar magnet/URL/archivo, pausar, reanudar, quitar, mover cola, reanunciar.
- [ ] Persistencia: `settings.json`, `aria2.session`, `aria2-meta.json`, `aria2-completed.json`.
- [ ] Historial de completados y fin de siembra por defecto.
- [ ] Trackers: lista, agregar, activar/desactivar, borrar, resetear, test.
- [ ] Crear `.torrent`.
- [ ] Speedtest.
- [ ] Updater base.
- [ ] Servidor local de media (solo si se conserva la vista previa).
- [ ] Tests unitarios y de integración.

**Entregable:** motor funcional por CLI/tests.  
**Criterio:** descargar, pausar, reanudar, cerrar y reabrir conserva la cola; tests pasan.

### Fase 4 — UI Clásica

- [ ] Shell, tema oscuro/claro, fondo de palmeras.
- [ ] Tabla de descargas y acciones.
- [ ] Toolbar y sidebar.
- [ ] Inspector: Archivos, Info/Piezas, Peers, Trackers, Velocidad.
- [ ] Modales.
- [ ] Vistas de herramientas.
- [ ] Drag & drop, atajos, portapapeles.
- [ ] Abrir carpeta/archivo y confirmación de ejecutables.
- [ ] Tray y menú.

**Entregable:** app usable en Clásica.  
**Criterio:** flujo completo sin abrir la app vieja.

### Fase 5 — UI Beta reconstruida

- [ ] Tokens exactos de `index.css` en `theme.rs`.
- [ ] Fondo de palmeras + velo + glass aproximado.
- [ ] Top bar, sidebar, tabla e inspector Beta.
- [ ] Selector Clásica/Beta.
- [ ] Todos los modales y vistas con el estilo Beta.
- [ ] Animaciones y estados.
- [ ] Comparación visual contra capturas de la Beta actual.
- [ ] Ajustes de espaciado, tipografía y colores.

**Entregable:** Beta nativa visualmente equivalente.  
**Criterio:** lado a lado se ve la misma interfaz; no hay Chromium.

### Fase 6 — Licencias y modo desarrollador

- [ ] Módulo Ed25519.
- [ ] Escaneo de archivos junto al `.exe`.
- [ ] Matriz stable/beta/dev.
- [ ] Panel dev: build, logs, licencia, canal de updates, abrir datos, forzar chequeo.
- [ ] Generador de licencias.
- [ ] Generar 2 licencias beta + archivo dev.
- [ ] `INSTRUCCIONES-BETA.txt`.
- [ ] Tests de gate: sin archivo, beta, dev, inválido, otra carpeta, firma alterada.

**Entregable:** beta privada funcionando.  
**Criterio:** sin archivo = Clásica; beta = Beta; dev = Beta + panel; clave falsa = nada.

### Fase 7 — Icono, empaquetado y updates

- [ ] 3 conceptos de icono T+.
- [ ] Elegir y exportar `.ico` (16–256), `.png` 1024, tray claro/oscuro.
- [ ] Incrustar en `.exe`, ventana, bandeja, instalador y acceso directo.
- [ ] Build portable.
- [ ] Instalador opcional.
- [ ] Manifiestos stable/beta.
- [ ] SHA-256 y rollback.
- [ ] Migración de datos y descargas.
- [ ] Renombrar todo lo que diga `Torrent+PLUS`.

**Entregable:** `TorrentPlus.exe` portable y actualizaciones.  
**Criterio:** instalación limpia, update stable, update beta y rollback funcionan.

### Fase 8 — Validación y rendimiento

- [ ] Comparar viejo vs nuevo: tamaño, RAM, arranque, CPU, velocidad, congelamientos.
- [ ] Torrent de 200 GB con miles de archivos.
- [ ] 24 h en segundo plano.
- [ ] Magnet, `.torrent`, trackers UDP/HTTP, DHT, webseeds.
- [ ] Matar aria2 y recuperación.
- [ ] Cierre forzado y reanudación.
- [ ] Licencias y updates.
- [ ] SmartScreen/antivirus.
- [ ] Contraste, teclado y textos.
- [ ] Verificar que no exista ningún proceso Chromium/WebView2/Node/Electron.

**Entregable:** informe de métricas y bugs.  
**Criterio:** menos RAM, arranque más rápido, sin congelamientos, descarga igual o mejor.

### Fase 9 — Limpieza final (solo con tu aprobación)

- [ ] Confirmar que la versión nueva funciona y que te gusta.
- [ ] Borrar el respaldo ZIP.
- [ ] Borrar la app Electron vieja, `node_modules`, `release`, `dist`, `electron/`, `src/` React y `.impeccable/`.
- [ ] Borrar `%APPDATA%\Torrent+PLUS` viejo después de migrar.
- [ ] **Conservar siempre** `Torrent+PLUS-Descargas` y todo su contenido.
- [ ] Conservar el nuevo `TorrentPlus` y sus datos.
- [ ] Actualizar accesos directos.

**Entregable:** solo queda Torrent+ nuevo + carpeta de descargas.  
**Criterio:** no se perdió ninguna descarga.

---

## 9. Icono

Concepto elegido: **monograma T+**.

- Cuadrado redondeado con degradado índigo → lavanda → coral.
- “T” blanca gruesa, “+” coral.
- Versión simplificada para 16 px.
- Tray monocromo claro/oscuro.

Se generan 3 variantes antes de exportar:

1. T+ sólido con degradado.
2. T+ con una ola sutil al fondo.
3. T+ con flecha de descarga integrada en la T.

Se aplican a `.exe`, ventana, bandeja, instalador, acceso directo y README.

---

## 10. Pruebas y criterios

### Funcionales

- Magnet, `.torrent`, drag & drop.
- Pausar, reanudar, quitar, borrar archivos, mover cola.
- Persistencia de cola y completados.
- Archivos internos, abrir carpeta, vista previa.
- Trackers, DHT, webseeds.
- Crear torrent.
- Speedtest.
- Updates stable/beta.
- Tray y segundo plano.
- Migración desde la app vieja.

### Licencias

- Sin archivo → Clásica.
- `X3W124.txt` válido → Beta.
- `Modo desarrollador.txt` válido → Beta + dev.
- Clave incorrecta → Clásica.
- Archivo en otra carpeta → ignorado.
- Firma alterada → rechazada.

### Rendimiento

| Métrica | Viejo (medir) | Objetivo |
|---|---|---|
| Tamaño release | 372 MB | < 60 MB |
| RAM reposo | medir | < 120 MB |
| RAM 10 torrents | medir | < 250 MB |
| Arranque | medir | < 1.5 s |
| Velocidad descarga | baseline | igual o mejor |
| Congelamientos | — | 0 en 200 GB |

### Cero Chromium

- [ ] No existe `electron.exe` ni `Torrentplus.exe` basado en Electron.
- [ ] No existe `msedgewebview2.exe` lanzado por la app.
- [ ] No hay `node.exe` ni `utilityProcess`.
- [ ] No hay dependencias `electron`, `react`, `vite`, `webtorrent` en el build final.
- [ ] El árbol de procesos solo tiene `TorrentPlus.exe`, `aria2c.exe` y los procesos del sistema.

---

## 11. Riesgos

| Riesgo | Impacto | Mitigación |
|---|---|---|
| Reconstruir toda la UI es mucho trabajo | Alto | Fases 4A/4B; clásica primero, beta después; no borrar la vieja |
| El glass no queda idéntico | Medio | Fondo pre-desenfocado + paneles translúcidos; comparación visual |
| La vista previa de video nativa es difícil | Medio | v1 abre reproductor de Windows; luego evaluar `libmpv` |
| `librqbit` no iguala a aria2 | Medio | Mantener aria2c; probar librqbit solo después |
| Las licencias se pueden copiar | Medio | Ed25519 evita falsificar; aceptar para 2 amigos |
| SmartScreen/antivirus | Medio | Firmar el `.exe` (opcional) o documentar el aviso |
| Migración de datos | Alto | Copiar, no borrar; tests |
| Mover 214 GB de descargas | Alto | No mover; la app nueva apunta a la carpeta existente |
| Actualizaciones mal firmadas | Alto | SHA-256 + rollback + pruebas |
| Pérdida de funciones | Alto | Checklist de paridad antes de release |

---

## 12. Lo que NO se toca

- `Torrent+PLUS-Descargas` ni su contenido.
- La app Electron vieja hasta que apruebes la nueva.
- Los datos de `%APPDATA%\Torrent+PLUS` (solo se copian/migran).
- El fondo de palmeras actual.

---

## 13. Pendientes para aprobar

1. **“Música integrada”:** no existe música de fondo en el código. ¿Querés que elimine también la vista previa de audio de archivos descargados, o solo la música de fondo (que no existe)?
2. **GitHub:** usuario/repositorio para los releases. ¿Repo público o privado?
3. **Vista previa de video:** ¿la mantenemos integrada desde el inicio con `libmpv`, o en la v1 abre el reproductor de Windows?
4. **Aprobación:** “Apruebo el plan” o “Rechazo y cambio X”.

---

## 14. Próximo paso

Si aprobás:

1. Se escribe el documento de diseño final.
2. Se crea el proyecto Rust nuevo.
3. Se empieza por la Fase 0 (respaldo y métricas) y la Fase 3 (motor), sin tocar la app vieja.
4. La limpieza y el borrado del respaldo se hacen recién en la Fase 9, con tu confirmación.

**No se ha modificado nada dentro de `C:\Users\isaia\Desktop\TorrentPlus+`.**
