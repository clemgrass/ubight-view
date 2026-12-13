# Alerta vista al abrir su detalle (issue #74)

Diseño corto. Lo escribe la IA en modo orquestador (0019). Lo revisa el dueño en el PR.

## Intención

En "Te necesita", una alerta de seguridad es "nueva" si está abierta y no la has visto. Hoy es "abierta y creada en los últimos 7 días" (#31, decisión del dueño del 2026-12-08 en #33), porque nada guardaba qué alertas viste. El dueño decidió el 2026-12-11 que una alerta cuenta como vista al abrir su detalle: es la señal más clara, alerta por alerta.

Lo visto cambia solo con el uso, así que va al estado (`$XDG_STATE_HOME`, 0006 y 0015), no a la config.

## Metas y no metas

- Meta: elegir una alerta en la lista, de modo que se abra su detalle, la marca como vista y lo guarda en `state.json`.
- Meta: la regla de `domain` deja el límite de 7 días y recibe el conjunto de vistas desde `app`.
- Meta: la cuenta de "Te necesita" y la de Seguridad con ese filtro bajan al ver una alerta.
- Meta: la lógica en `app` y `domain`, con tests; `ui` solo traduce (0017). Guion en `--demo`.
- No meta: marcar como no vista, o "marcar todas como vistas".
- Antimeta: un crate nuevo, una versión nueva del estado, escribir la config, escribir al abrir.

## La regla

- `domain::alert_needs(alert, seen)`: `NewAlert` si la alerta está abierta y su id no está en `seen`.
- Una cerrada nunca es nueva.
- El id compara servicio e id: el mismo id en otro servicio es otra alerta.
- `app` arma `seen` con lo guardado. `Context::since` y `NEW_ALERT_DAYS` se van: el reloj ya no decide.

### Primer arranque

- Sin nada visto, todas las alertas abiertas son nuevas, como sugiere el issue. No se encontró una razón fuerte en contra.
- Pasa lo mismo si el estado falta o se descarta (otra versión, dañado): es desechable (0015).
- Contra: la primera vez, "Te necesita" puede traer muchas alertas viejas. Se van una por una al abrirlas. "Marcar todas como vistas" queda fuera; se pide en un issue si hace falta.
- `--demo` es como un primer arranque: no lee el estado, así que sus cuatro alertas abiertas son nuevas. "Te necesita" del demo pasa de 8 a 9. Los datos del demo no cambian.

### Qué no cambia (decisiones de la IA)

- Lo visto va por id, sin fecha. Una alerta que se cierra y se reabre con el mismo id sigue vista. El modelo neutral no trae una fecha de actividad de la alerta (como en #35).
- Una alerta vista que deja de llegar sale del estado con la poda. Si vuelve a aparecer, es nueva otra vez.

## Al elegir

- Elegir una fila de Seguridad, con clic o con las flechas de #66, marca esa alerta como vista. Solo si no lo estaba: si ya estaba vista, no se escribe.
- **Flechas (decisión de la IA, la que sugirió el orquestador):** recorrer con ↓ marca como vistas todas las que pasa. Abrir el detalle es la señal que decidió el dueño, y las flechas lo abren. Es lo más simple y no pide una espera.
- Elegir una fila de otra pestaña no marca nada.

### La alerta no se va bajo el cursor (decisión de la IA)

- Con "Te necesita", al ver una alerta nueva, esa alerta queda **retenida**: sigue en la lista y elegida, con su detalle, hasta que eliges otra fila (de cualquier pestaña).
- La retenida ya cuenta como vista:
  - las cuentas de "Te necesita" y de Seguridad bajan al tiro;
  - pierde el chip "Alerta nueva" y el detalle ya no dice "Te necesita".
- Así se ve que la marca tomó, sin que la fila desaparezca.
- Recorrer "Te necesita" con ↓ funciona: la siguiente se elige sobre la lista con la retenida, y después la anterior se va.
- Solo se retiene la que se vio con esa elección. Una alerta que ya estaba vista, elegida en "Todo", no aparece en "Te necesita".
- La retenida es de la sesión: no se guarda.
- La retenida entra en la lista solo mientras además sea la elegida de Seguridad. Así no queda pegada si la pestaña olvida su elegida por otro camino, como al cerrar Seguridad y volver a agregarla (hallazgo de la revisión).
- Contra: mientras está retenida, la lista tiene una fila más que la cuenta de su pestaña.

## Estado en `store`

`State` suma `seen_alerts` con `#[serde(default)]` y sin escribirlo vacío. No pide versión nueva (#33). Los ids van como texto (`service`, `id`), como en #35: `store` no depende de `domain`. En el archivo la clave es `seen-alerts`, en kebab-case como `pull-requests` del orden (decisión de la IA).

```json
{"version":1,"data":{"seen-alerts":[{"service":"github","id":"demo/bandeja/dependabot/1"}]}}
```

## Guardado

Reusa `app::arrange` de #35, sin duplicarlo:

- `Arrangement` suma las alertas vistas (`seen`) y la retenida (`held`, solo en memoria).
- `StateFile::save_seen(id, snapshot)`: un cambio puntual pendiente más, releído bajo el lock con `store::update_state`, que escribe solo si cambia.
- La poda al guardar también quita de lo visto las alertas que no están en el snapshot cargado. Así el conjunto no crece sin límite.
  - Con un refresco parcial (#39), eso podría borrar lo visto de un proyecto que no llegó. Ya está anotado en #39 como criterio: un refresco parcial no poda lo que no se refrescó.
  - Si el adaptador de GitHub pide solo las alertas abiertas, una alerta que se cierra sale del snapshot y se poda. Si se reabre, vuelve a ser nueva. Lo tiene que decidir #39.
- `--demo` y sin HOME: en memoria. Abrir nunca escribe.
- El aviso de un guardado que falla nombra lo visto: "No se pudo guardar el orden, el archivado y las alertas vistas. El cambio dura hasta que cierres la app." (decisión de la IA).
- Guardar el estado no toca la config (0015).

## Diseño en `app`

- `arrange::Arrangement`: `seen()`, `holds(id)`, `choose(id, alert)` (marca y retiene, o suelta la retenida), `prune` también sobre lo visto, y la conversión desde y hacia `store::State`.
- `needs::of_alert(arrangement, alert)`.
- `list`:
  - `alerts(s, arrangement, filter, chosen)`: con "Te necesita" entran las nuevas y la retenida, si es `chosen`.
  - `List::arranged(…, chosen)` recibe la elegida y la marca.
  - `count` de Seguridad con "Te necesita": solo las nuevas, sin la retenida (cuenta sin elegida).
  - `List::of` sigue sin estado: nada visto.
  - `choose(tab, snapshot, arrangement, id)`: lo que pide la UI al elegir una fila.
- `detail::Detail::arranged(…)`: como `Detail::of`, pero con lo visto y la retenida. `Detail::of` sigue sin estado.
- `start::open`: sin `--demo`, lo visto llega con el estado que ya se leía.

## Diseño en `ui`

- `Tray::choose_row` y `Tray::step_row`: eligen en `Tabs`, llaman a `app::list::choose` y, si marcó, guardan con `save_seen`.
- Sin cambios en Slint.

## Pruebas

- `domain`: abierta y no vista es nueva; vista no; cerrada no; sin nada visto, nueva; el mismo id en otro servicio no cuenta como visto.
- `store`: `seen_alerts` de ida y vuelta; vacío no se escribe; la lista fija de claves.
- `app::arrange`: `choose` marca una vez y retiene; elegir otra suelta; una que no es alerta no marca; la poda saca lo visto que no está; conversión de ida y vuelta; dos instancias no se pisan lo visto; en memoria no escribe.
- `app::list` y `needs`: con "Te necesita" la retenida sigue en las filas, sin chip, y las cuentas bajan; al elegir otra se va; la retenida que ya no es la elegida se va; en "Todo" una vista sigue.
- `app::detail`: el detalle de la retenida sale, sin "Te necesita".
- `app::start`: sin demo lee lo visto y no escribe al abrir.
- `ui::tray`: elegir una alerta escribe `state.json` y no cambia la config, byte a byte; las flechas marcan; en demo no se escribe; cerrar Seguridad y volver a agregarla no deja pegada la retenida.
- Guion `alerta-vista.toml`: "Te necesita" con su cuenta, elegir una alerta, la cuenta que baja y, al elegir otra, la vista ya no está.
