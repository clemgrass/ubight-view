---
status: "accepted"
date: 2026-12-04
decision-makers: dueño del repo
---

# Parámetros de consulta obligatorios en las políticas de `transport`

Amplía 0012 ("Transporte"): una plantilla puede exigir parámetros de consulta. El resto de 0012 sigue igual.

## Contexto y problema

0012 define cada política de `transport` como métodos y plantillas de ruta. El query string no se mira.

El listado de alertas de secret scanning de GitHub (`GET /repos/{owner}/{repo}/secret-scanning/alerts`) devuelve el secreto filtrado en claro, en el campo `secret`, salvo que se pida `hide_secret=true`. El valor por defecto es `false` (https://docs.github.com/en/rest/secret-scanning/secret-scanning, leída 2026-12-04; detalle en `docs/fuentes/github.md`).

Si el crate `github` olvida el parámetro, el secreto entra a la memoria de la app y podría llegar a la caché. La regla depende hoy de un solo crate.

## Opciones consideradas

- **A.** `transport` exige el parámetro: la plantilla declara pares `clave=valor` obligatorios y rechaza la llamada sin ellos.
- **B.** Solo el crate `github` lo manda, con un test.
- **C.** `transport` agrega el parámetro si falta (no discutida).

## Decisión

Opción A. La recomendó la IA y el dueño la eligió el 2026-12-04 ("lo más completo y seguro"). El dueño la confirmó el 2026-12-04, al revisar el PR del #12.

- Una plantilla puede llevar parámetros obligatorios con valor fijo. En la V1, solo `GET /repos/{owner}/{repo}/secret-scanning/alerts` exige `hide_secret=true`.
- Sin ese par exacto, `transport` rechaza la llamada antes de enviarla. Un valor distinto (`false`, vacío o repetido) también se rechaza.
- Las claves se comparan decodificadas: `hide%5Fsecret=false` cuenta como otro `hide_secret` y se rechaza. El par obligatorio tiene que venir sin codificar.
- Al seguir el `Link` `rel="next"`, la URL siguiente pasa por la misma regla.
- Los scripts de sondeo (`scripts/sondas/`) aplican la misma regla, porque guardan el cuerpo en `.tmp/` mientras corren.

### Consecuencias

- Buena: el secreto no puede entrar a la app aunque `github` tenga un error.
- Buena: la regla vive en el mismo lugar que la de solo lectura.
- Mala: `transport` tiene que parsear el query string, que hasta ahora ignoraba.
- Mala: un endpoint nuevo con datos sensibles en la respuesta necesita que alguien lo note y lo declare.

### Confirmación

- Tests de `transport`: un GET a secret scanning sin `hide_secret`, con `hide_secret=false`, con `hide_secret=true&hide_secret=false` o con `hide_secret=true&hide%5Fsecret=false` se rechaza; con `hide_secret=true` pasa, también con un cursor codificado (`after=abc%3D`). La URL de `rel="next"` sin el parámetro se rechaza.
- Test de `scripts/sondas/`: la misma regla, sin red (`sondas_exige_hide_secret`).

## Pros y contras de las opciones

### A. `transport` exige el parámetro

- Bueno: segunda barrera, igual que la de solo lectura.
- Malo: más código en `transport`.

### B. Solo el crate `github`

- Bueno: no cambia `transport`.
- Malo: un solo descuido expone el secreto.

### C. `transport` agrega el parámetro (no discutida)

- Bueno: el crate `github` no tiene que acordarse.
- Malo: `transport` cambiaría las peticiones en silencio, y eso esconde errores del crate.

## Más información

- https://docs.github.com/en/rest/secret-scanning/secret-scanning (leída 2026-12-04)
- `docs/fuentes/github.md`, secciones 7 y 8.

(revisado 2026-12-04)
