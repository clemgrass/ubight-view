---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Zonas del código: workspace de seis crates con cargo-deny

## Contexto y problema

Hay reglas que no pueden depender de la memoria de la IA en una sesión larga:

- El token se toca solo en `auth` y `github`.
- La lógica del dominio no hace IO.
- El framework de GUI no se cuela fuera de la UI, porque egui o Slint todavía no está decidido.

## Opciones consideradas

- Workspace de crates con cargo-deny.
- Un crate con módulos.

## Decisión

Workspace con estos crates en `crates/`:

- `domain`: tipos y reglas puras (PR, issue, milestone, vista, % e impacto, regla de bots). Sin IO.
- `auth`: device flow, llavero y tipos por capacidad.
- `github`: consultas, parseo, ETag y límites.
- `store`: config, caché y estado en disco.
- `app`: estado de la bandeja, ciclo de refresco y mods. Sin GUI.
- `ui`: binario. Es el único con el framework de GUI.

Dependencias permitidas: `ui → app → {github, store} → domain`, y `github → auth`.

`deny.toml` usa `[bans]` con `wrappers`:

- `ureq` solo en `github` y `auth`;
- `keyring` solo en `auth`;
- el framework de GUI solo en `ui`.

### Consecuencias

- Buena: el compilador impide importar lo que no está en el `Cargo.toml` de cada crate, y cargo-deny impide agregarlo.
- Buena: cambiar de framework de GUI toca solo `ui`.
- Mala: hay más `Cargo.toml` que mantener.
- Mala: `wrappers` no se puede combinar con `deny-multiple-versions` en la misma entrada.

### Confirmación

`cargo deny check` corre en `mise run ci` y en la CI.

## Pros y contras de las opciones

### Workspace con cargo-deny

- Bueno: las reglas las hace cumplir una máquina.
- Malo: más estructura al arrancar.

### Un crate con módulos

- Bueno: es más simple de arrancar.
- Malo: cualquier módulo puede importar a cualquiera, y solo la revisión lo frena.

## Más información

- https://github.com/EmbarkStudios/cargo-deny (0.22.3 del 2026-12-03; se usa la anterior por la regla de 7 días)

(revisado 2026-12-03)
