---
status: "proposed"
date: 2026-12-03
decision-makers: dueño del repo
---

# Framework de GUI: egui o Slint

## Contexto y problema

ubight-view es una app de escritorio para Linux cuya meta central es la mínima RAM. El diseño pide tres paneles redimensionables arrastrando el borde, un panel plegable, carpetas que se abren y una barra de bloques por milestone.

La RAM publicada es anecdótica: egui con GPU ronda los 135 a 200 MB, y Slint con renderer por software, los 30 a 45 MB. Hace falta medir en la máquina real.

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

Pendiente. Se recomienda egui por lo que pide el diseño. Se decide con una prueba de medio día:

- La misma bandeja mínima en egui y en Slint: un panel redimensionable, una carpeta plegable y una barra de bloques.
- Variantes: egui con `glow` y con `wgpu`; Slint con renderer por software y con femtovg.
- Build de release con `lto = true`, `codegen-units = 1`, `panic = "abort"` y `strip = true`. Se comparan `opt-level` y el allocator.
- Se miden RSS y PSS en reposo con `mise run ram` en Hyprland.

El resultado fija también el presupuesto de RAM, que queda escrito aquí al aceptar.

### Consecuencias

- Buena: el framework queda encerrado en el crate `ui` (ver 0004), así que cambiarlo después no toca el resto.
- Mala: hasta decidir, el trabajo de `ui` no avanza.

### Confirmación

- `deny.toml` permite el framework elegido solo en `ui`.
- `mise run ram` queda bajo el presupuesto en cada PR que toca la UI o las dependencias, y antes de cada release.

## Pros y contras de las opciones

### egui/eframe 0.38.0 (2026-12-01)

- Bueno: paneles redimensionables, plegables y arrastre ya incluidos.
- Bueno: `egui_kittest` prueba la UI vía AccessKit, sin GPU.
- Bueno: MIT/Apache-2.0.
- Malo: con GPU, la RAM anecdótica es 3 a 5 veces la de Slint.
- Malo: la 0.38.0 no cumple los 7 días hasta el 2026-12-08; la prueba usa la 0.37.x.

### Slint 1.19.1 (2026-11-24)

- Bueno: la menor RAM anecdótica entre las GUI, si dibuja por software.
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

- https://github.com/emilk/egui/releases (revisado 2026-12-03)
- https://github.com/slint-ui/slint/releases y https://github.com/slint-ui/slint/blob/master/FAQ.md (revisado 2026-12-03)
