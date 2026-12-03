---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Nombre y licencia: ubight-view, MIT OR Apache-2.0

## Contexto y problema

El repo es público y cualquiera debe poder usarlo y forkearlo. La política de marca de GitHub prohíbe usar su nombre "de forma que sugiera que el proyecto es de GitHub o que GitHub lo respalda". En cambio, permite describir la integración.

## Opciones consideradas

- **Nombre:** ubight-view, bandeja, atalaya, bitacora, o mantener github-view.
- **Licencia:** `MIT OR Apache-2.0`, GPL-3.0 o MIT.

## Decisión

- **Nombre:** `ubight-view`. La descripción dice "visor de escritorio para GitHub", sin el logo de GitHub como ícono.
- **Licencia:** `MIT OR Apache-2.0`, la convención de Rust. Si se elige Slint (ver 0001), se usa su licencia royalty-free 2.0 y se muestra `AboutSlint` en el "Acerca de".

### Consecuencias

- Buena: no usa la marca de GitHub, y es compatible con egui y con Slint.
- Mala: alguien puede cerrar un fork.
- Pendiente: no se revisó si el nombre choca en crates.io ni en AUR, por decisión del dueño.

### Confirmación

- `cargo deny check licenses` permite solo licencias compatibles.
- Están `LICENSE-MIT` y `LICENSE-APACHE` en la raíz.

## Pros y contras de las opciones

### `MIT OR Apache-2.0`

- Bueno: es el estándar de Rust y trae la cláusula de patentes de Apache.
- Malo: no obliga a los forks a quedar abiertos.

### GPL-3.0

- Bueno: los forks quedan abiertos.
- Malo: es menos compatible con el ecosistema.

### MIT

- Bueno: la más simple.
- Malo: sin cláusula de patentes.

### Mantener github-view

- Malo: usa la marca de GitHub en el nombre.

## Más información

- https://brand.github.com/foundations/logo
- https://docs.github.com/en/site-policy/content-removal-policies/github-trademark-policy
- https://rust-lang.github.io/api-guidelines/necessities.html#crate-and-its-dependencies-have-a-permissive-license-c-permissive
- https://github.com/slint-ui/slint/blob/master/FAQ.md

(revisado 2026-12-03)
