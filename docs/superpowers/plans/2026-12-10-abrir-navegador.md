# Plan: abrir en el navegador (issue #65)

Spec: `docs/superpowers/specs/2026-12-10-abrir-navegador-design.md`.

Cada paso con TDD: el test primero, visto fallar por la razón correcta.

1. `domain::web`: `WebUrl::parse` y `Rejected`.
   - Feliz: `https://github.example/demo/bandeja/issues/16`; solo host; host con mayúsculas; ruta con `%2F`, query y fragmento.
   - Negativos con su motivo: vacía, larga, `HTTPS://`, `*`, espacio, control, `\`, no ASCII (IDN), `%zz`, `%00`, `http:`, `javascript:`, `file:`, `data:`, `https:x`, `user@`, `user:pass@`, `host@evil`, puerto (`:8443`, `:443`), sin host, sufijo, subdominio, punto final, host de otro servicio, `%` en el host, dos `#`.
2. `domain::web`: `WebHosts::with` y `url` por servicio.
3. `app::Context::web_hosts`; `demo::context()` con los hosts `.example`.
4. `app::detail::Link` y `Detail::link` en las cinco pestañas.
5. `app::browser`: `Opener`, `OpenFailed`, `Browser`.
6. `ui::browser::XdgOpen` y su comando.
7. Slint: pie del detalle con el botón y el aviso; `open-clicked` en `main.slint`; `tray` con `Browser`.
8. Guion `abrir.toml`; correr los siete guiones; revisar que no se abrió nada.
9. RAM: main ed21a10 contra la rama, mediana de 3, y `mise run ram`.
10. `mise run ci`.
