---
paths:
  - "crates/auth/**"
  - "crates/github/**"
  - "crates/jira/**"
  - "crates/transport/**"
  - "crates/app/**"
  - "crates/ui/**"
---

# Credenciales en este crate (0012, 0013)

Este crate toca credenciales. Además de "Token (cuidado alto)" de AGENTS.md:

- El valor de un `Secret` lo leen solo `transport` (cabecera y refresh de GitHub) y `auth` (llavero). `app`, `github` y `jira` lo mueven sin leerlo.
- El token de Jira pegado entra como texto en `ui`, pasa a `app` en el mismo evento y el campo se borra. Nunca se persiste ni se loguea.
- Ningún tipo con un `Secret` adentro implementa `Debug`, `Display` ni `Serialize`.
- Los errores no llevan el valor. Tampoco la URL completa si trae credenciales.
- Los tests usan valores inventados y verifican que el valor no aparece en `Debug`, en logs ni en mensajes de error.
- Una ruta o método HTTP nuevo pasa por la política cerrada de `transport` (0012, 0014). No se abre un host entero.
