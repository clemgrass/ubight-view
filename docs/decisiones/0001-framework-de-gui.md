---
status: "accepted"
date: 2026-12-07
decision-makers: dueño del repo
---

# Framework de GUI: Slint con renderer por software

## Contexto y problema

ubight-view es una app de escritorio para Linux cuya meta central es la mínima RAM. El diseño pide tres paneles redimensionables arrastrando el borde, un panel plegable, carpetas que se abren y una barra de bloques por milestone.

La RAM publicada es anecdótica: egui con GPU ronda los 135 a 200 MB, y Slint con renderer por software, los 30 a 45 MB. Hacía falta medir en la máquina real (#6).

## Factores de decisión

- RAM en reposo (RSS y PSS) en Hyprland y Wayland.
- Lo que el diseño pide ya viene resuelto: paneles, plegado, arrastre.
- Licencia compatible con `MIT OR Apache-2.0` (ver 0010).
- Testing de UI sin GPU en la CI.

## Opciones consideradas

- egui/eframe
- Slint
- GTK4 con gtk-rs o relm4 (no discutida)
- iced (no discutida)

## Decisión

**Slint con renderer por software.** El dueño lo eligió el 2026-12-07 al ver la medición: usa de 4 a 5 veces menos RAM que cualquier variante con GPU.

### La medición

El 2026-12-07 se midió la misma bandeja mínima en cuatro variantes: un panel redimensionable, una carpeta plegable y una barra de bloques. El código está en `spikes/ram-gui/` y se repite con `spikes/ram-gui/medir.sh`.

- egui 0.37.0 (la 0.38.0 no cumplía 7 días) y Slint 1.19.1. Solo Wayland, con AccessKit.
- Hyprland 0.56.2, monitor de 3200x1800 con escala 2.
- Perfil `release` con `lto = true`, `codegen-units = 1`, `panic = "abort"` y `strip = true`. Se comparó `opt-level` 3 con `"z"`.
- `mise run ram`: 5 segundos en reposo y después RSS y PSS de `/proc/<pid>/smaps_rollup`. Mediana de 3 corridas.

| Variante | RSS `opt-level = 3` | RSS `"z"` | PSS `"z"` | Binario `"z"` |
|---|---:|---:|---:|---:|
| egui con `glow` | 94.1 MiB | 92.4 MiB | 83.3 MiB | 7.1 MiB |
| egui con `wgpu` | 104.2 MiB | 101.1 MiB | 92.9 MiB | 9.6 MiB |
| **Slint por software** | **23.1 MiB** | **20.7 MiB** | **12.5 MiB** | 9.5 MiB |
| Slint con femtovg | 103.7 MiB | 101.6 MiB | 88.8 MiB | 9.6 MiB |

- Lo que cuesta es usar la GPU: unos 80 MiB más, con egui o con Slint. Esa RAM va al contexto de OpenGL o Vulkan, no al framework.
- `opt-level = "z"` ahorra de 2 a 3 MiB.
- `MALLOC_ARENA_MAX=2` no cambió nada (±0.2 MiB). Se queda el allocator de glibc.
- El renderer por software guarda los píxeles de la ventana: con una ventana más grande, la RAM sube.

### Build

Perfil `release` del workspace: `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"` y `strip = true`.

### Sin presupuesto de RAM

El dueño decidió no fijar un límite de RAM. En su experiencia, un umbral fijo falla seguido sin que haya un problema real.

- Cada PR que toca la UI o las dependencias muestra la salida de `mise run ram`.
- Si salta mucho respecto de la medición anterior, se analiza por qué antes de seguir.
- Al final se mide más a fondo en la máquina del dueño, con muchos procesos corriendo. La app tiene que andar bien así.

### Consecuencias

- Buena: la base de la UI usa unos 21 MiB de RSS, y queda RAM para los datos y los mods.
- Buena: el framework queda encerrado en el crate `ui` (ver 0004), así que cambiarlo después no toca el resto.
- Buena: sin GPU, la app no depende del driver de OpenGL o Vulkan.
- Mala: el panel arrastrable y la carpeta plegable son código propio. En la prueba fueron unas 15 líneas de `.slint`.
- Mala: el backend de testing de Slint es una API preliminar y un crate interno.
- Mala: la licencia royalty-free 2.0 obliga a mostrar `AboutSlint` en el "Acerca de" (0010), y `deny.toml` tiene que permitirla.
- Mala: con `panic = "abort"`, un panic en el hilo de trabajo cierra la app entera, en vez de llegar a la UI como error. Lo mitiga que clippy prohíbe `unwrap`, `expect` y `panic` fuera de los tests. No se midió si `abort` ahorra RAM frente a `unwind`.
- Mala: sin presupuesto, una subida lenta de RAM, PR a PR, se nota recién al comparar con mediciones viejas.
- Mala: el `Cargo.lock` de `spikes/ram-gui/` trae `pin-project-lite` 0.2.19 con menos de 7 días, una excepción a 0005 que el dueño aprobó solo para la prueba. Ver `spikes/ram-gui/README.md`.

### Confirmación

- El PR que agrega Slint a `ui`:
  - completa `deny.toml` con el grafo real: `slint` solo en `ui`, y los crates internos (`i-slint-*`) solo detrás de `slint`. Antes no se puede, porque `scripts/check-wrappers.sh` exige que cada wrapper esté en `Cargo.lock`;
  - permite `LicenseRef-Slint-Royalty-free-2.0` en `deny.toml`;
  - activa los features medidos, sin los de Slint por defecto: `std`, `compat-1-2`, `backend-winit-wayland`, `accessibility` y `renderer-software`. Ningún renderer con GPU (femtovg, skia).
- Cada PR que toca la UI o las dependencias lleva la salida de `mise run ram` en su cuerpo.

## Pros y contras de las opciones

### egui/eframe 0.37.0 (2026-10-15)

- Bueno: paneles redimensionables, plegables y arrastre ya incluidos.
- Bueno: `egui_kittest` prueba la UI vía AccessKit, sin GPU.
- Bueno: MIT/Apache-2.0.
- Malo: solo dibuja con GPU. Midió de 92 a 104 MiB de RSS.

### Slint 1.19.1 (2026-11-24)

- Bueno: con renderer por software midió 21 MiB de RSS, de 4 a 5 veces menos que egui.
- Bueno: su licencia royalty-free 2.0 permite una app MIT/Apache si se muestra `AboutSlint` en el "Acerca de".
- Malo: su backend de testing es una API preliminar y crate interno.
- Malo: más trabajo propio para paneles arrastrables y plegables.

### GTK4 con gtk-rs o relm4 (no discutida)

- Bueno: nativo en Linux, con widgets maduros.
- Malo: arrastra GTK completo. RAM no medida.

### iced (no discutida)

- Bueno: Rust puro, arquitectura Elm.
- Malo: RAM no medida, y los paneles redimensionables no vienen hechos (no verificado).

## Más información

- Issue #6 y `spikes/ram-gui/README.md`.
- https://github.com/emilk/egui/releases (revisado 2026-12-03)
- https://github.com/slint-ui/slint/releases y https://github.com/slint-ui/slint/blob/master/FAQ.md (revisado 2026-12-03)
- https://crates.io/crates/slint/1.19.1: licencia `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` (revisado 2026-12-07)
