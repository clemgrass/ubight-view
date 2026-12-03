---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Datos desde GitHub: GraphQL a mano, ureq sin async y caché primero

## Contexto y problema

La app trae PRs propios, de bots y que esperan revisión, además de issues, milestones y notificaciones. Son menos de 200 puntos por hora, bajo un límite de 5.000. La meta es la mínima RAM y que la app abra al instante.

## Opciones consideradas

- **HTTP:** ureq bloqueante en un hilo de trabajo, o reqwest con tokio.
- **Consultas:** GraphQL escrito a mano con serde, cynic, o graphql_client.
- **Notificaciones:** REST. GraphQL no tiene notificaciones.

## Decisión

- GraphQL para PRs, issues y milestones, con alias para traer todo en pocas consultas. REST solo para `/notifications`, con `If-None-Match`, porque un 304 no gasta cuota.
- ureq 3.x en un hilo de trabajo, con canales hacia la UI. Sin runtime async.
- Consultas en archivos `.graphql` y structs serde con solo los campos usados.
- Al abrir se muestra la caché de `$XDG_STATE_HOME` y se refresca en segundo plano.
- El % del milestone lo calcula `domain` (cerrados sobre total). No se usa `progressPercentage` de GitHub.

### Consecuencias

- Buena: sin tokio ni codegen de schema, hay menos RAM y menos dependencias.
- Mala: un campo mal escrito se detecta en un test o en runtime, no al compilar.
- Mala: si un día hacen falta muchas consultas en paralelo, hay que revisar el modelo de hilos.

### Confirmación

- `deny.toml` permite `ureq` solo en `github` y `auth`.
- Tests de `github` con un fake del transporte y fixtures sintéticos. insta fija el parseo.
- El smoke manual corre las consultas reales.

## Pros y contras de las opciones

### ureq 3.5.2 (2026-11-12)

- Bueno: bloqueante, sin tokio, con rustls y gzip por defecto.
- Malo: sin paralelismo barato.

### reqwest 0.13.5 con tokio

- Bueno: es el estándar async y tiene más ecosistema.
- Malo: incluso en modo bloqueante levanta un hilo con tokio, así que gasta más RAM.

### GraphQL a mano con serde

- Bueno: sin schema de varios MB y sin crates casi abandonados.
- Malo: sin verificación contra el schema al compilar.

### cynic 3.14.0

- Bueno: tipos verificados contra el schema.
- Malo: hay que versionar el schema de GitHub y mantenerlo al día.

### graphql_client 0.16.1

- Malo: en mantenimiento pasivo desde el 2026-12-01, y también necesita el schema.

## Más información

- https://github.com/algesten/ureq
- https://github.com/seanmonstar/reqwest
- https://github.com/graphql-rust/graphql-client
- https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api

(revisado 2026-12-03)
