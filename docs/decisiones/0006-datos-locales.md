---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Datos locales: config en XDG_CONFIG, caché y estado en XDG_STATE, nada afuera

## Contexto y problema

La app guarda vistas, pestañas, mods y tema, además de una caché con títulos y nombres de repos, incluidos los privados. Esos nombres no pueden salir de la máquina.

## Opciones consideradas

- Archivos locales XDG
- Sincronizar la config con un gist
- SQLite para la caché (no discutida)

## Decisión

- **Config:** un archivo TOML en `$XDG_CONFIG_HOME/ubight-view/`, con vistas, pestañas, mods, tema, `client_id` y la lista de bots. Nunca lleva el token.
- **Caché y estado:** en `$XDG_STATE_HOME/ubight-view/`, con permisos 0700 en la carpeta y 0600 en los archivos.
- **Rutas:** con `directories` 6.x.
- **Versión de la config:** lleva un campo `version` y se migra hacia adelante. Nunca rompe una config vieja.
- **Versión de la caché:** si cambia, la caché se borra y se recarga.
- **Tema:** un archivo de colores con nombre que se cambia sin recompilar.
- **Nada de gists** ni de sincronizar con servicios externos.

### Consecuencias

- Buena: los datos privados no salen de la máquina, y la caché nunca bloquea una actualización.
- Mala: la config no viaja sola entre máquinas.

### Confirmación

- Tests de `store` para migrar una config vieja, descartar una caché de otra versión y crear con los permisos correctos.
- El test de 0002 comprueba que no hay token en la config ni en la caché.

## Pros y contras de las opciones

### Archivos locales XDG

- Bueno: es el estándar de Linux y se edita a mano.
- Malo: la sincronización entre máquinas corre por cuenta del usuario.

### Gist

- Malo: saca de la máquina los nombres de los repos privados.

### SQLite para la caché (no discutida)

- Bueno: consultas y escritura parcial.
- Malo: una dependencia en C y más RAM, para una caché chica que se reescribe entera.

## Más información

- https://specifications.freedesktop.org/basedir-spec/latest/
- https://docs.rs/directories/6.0.0

(revisado 2026-12-03)
