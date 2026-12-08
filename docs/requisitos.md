# Requisitos de ubight-view

Responde qué es ubight-view y por qué. El cómo está en `docs/decisiones/`.

## Qué es y para quién

Un tablero de escritorio para organizar el trabajo de un proyecto de software: tickets, código, CI y seguridad, vengan del servicio que vengan. No es un cliente git.

Muestra ordenados mis PRs abiertos, los de bots, los que esperan mi revisión, los tickets y el avance de cada agrupación (milestone, sprint u otra). Lo hice porque a veces llevo cinco cosas a la vez y el navegador me resulta lento. En algunos proyectos, además, los tickets viven en un servicio y el código en otro.

Es para mí, pero el repo es público y cualquiera con su cuenta debe poder usarlo igual. Es opinionado.

**Criterio de éxito:** si no queda más claro que abrir cada servicio en el navegador, no vale la pena.

## Restricciones

- Escritorio Linux (probado en Arch con Hyprland y Wayland), app con ventana. Ni terminal, ni web, ni celular. Un solo build.
- La mínima RAM posible. Pesa en cada decisión.
- Los nombres de mis repos y proyectos privados no salen de la máquina, salvo hacia el servicio que los aloja.

## Categorías

Lo que un proyecto de software tiene y sirve ver en la bandeja:

1. **Tickets:** ticket, estado, asignado, labels, padre e hijos.
2. **Agrupaciones:** milestone, sprint, epic, versión, cycle, module.
3. **Código:** repos y PRs, con revisión pedida, borrador y conflictos.
4. **CI y entrega:** checks de un PR y workflows fallidos.
5. **Seguridad:** alertas de dependencias, de code scanning y de secret scanning.
6. **Atención:** notificaciones de cada servicio.
7. **Métricas:** avance de una agrupación, tiempo abierto.
8. **Fuera del repo:** docs, observabilidad, errores e incidentes.
9. **Propias de la app:** vistas, orden manual, archivado, notas.

## Alcance

| Categoría | V1 | V2 | V3 |
|---|---|---|---|
| 1. Tickets | GitHub Issues, Jira Cloud | Plane | Linear |
| 2. Agrupaciones | milestones de GitHub; sprint, epic y versión de Jira | cycles y modules de Plane | las de Linear |
| 3. Código | GitHub | | GitLab |
| 4. CI y entrega | GitHub Actions | | GitLab CI |
| 5. Seguridad | Dependabot y GitHub Advanced Security | | Trivy |
| 6. Atención | — | — | — |
| 7. Métricas | calculadas por la app desde la agrupación | | LinearB |
| 8. Fuera del repo | — | Outline | Grafana, Datadog y Sentry |
| 9. Propias | vistas, orden manual, archivado | | notas y comentarios locales |

- **V1 a V3: solo leen.**
- **V4: escritura.** El código queda preparado desde la V1: cada credencial se separa por capacidad (leer, escribir).
- **Sin notificaciones de los servicios.** La bandeja se explica sola: lo que necesita atención se ve en "Te necesita" y en las pestañas.
- Plane es self-hosted; Jira es Cloud.

## Todo desacoplado

- Cada capacidad de cada servicio es un mod que se prende o apaga por separado.
- Ninguna pieza depende de otra para funcionar:
  - un ticket no necesita una agrupación;
  - GitHub Issues no depende de Jira;
  - la pestaña de PRs no depende de que haya tickets.
- Los vínculos entre piezas (un PR con su ticket, un ticket con su agrupación) se muestran si existen. Si una pieza está apagada, el vínculo no aparece y nada falla.
- Las APIs de cada servicio se comparan lado a lado antes de implementarlas (#12).

## La bandeja

Tres paneles. El prototipo vigente es "Prototipo · salvia, claro y oscuro" en un lienzo privado de claude.ai; los demás del lienzo son exploraciones descartadas. Sus valores ya están en el repo (#5): ver `docs/diseno/`.

- **Izquierda:** "Todo", "Te necesita" y mis vistas.
  - "Te necesita" reemplaza a las notificaciones. En la V1 junta: revisión pedida a mí, mi PR con CI fallido o con cambios pedidos, ticket asignado a mí en curso y alerta de seguridad nueva.
  - Una vista tiene un nombre libre y de 0 a n proyectos, de cualquier servicio: un repo de GitHub, un proyecto de Jira. Un proyecto puede estar en varias.
  - Se abre como carpeta y muestra sus proyectos.
  - Se crea, se renombra y se borra. Se le agregan y quitan proyectos.
  - El panel se pliega con un botón de menú.
- **Centro:** pestañas extensibles. Vienen Tickets, PRs, Agrupaciones, CI y Seguridad; se pueden sumar Bots, Releases y otras. Cada pestaña se quita y se agrega.
- **Derecha:** el detalle, que se oculta. En un PR o ticket muestra cuánto sube el % de su agrupación si se cierra.
- Los tres paneles cambian de ancho arrastrando el borde.

## Agrupaciones

- Un ticket puede estar en varias agrupaciones (en Jira, un sprint, un epic y una versión a la vez). La que llena la barra se elige por proyecto en la configuración.
- El % lo calculamos nosotros: tickets cerrados sobre el total. Un ticket descartado (en GitHub, "closed as not planned") cuenta como cerrado.
- El avance se ve como una barra de bloques, uno por ticket:
  - lleno: cerrado;
  - solo borde: abierto con un PR abierto;
  - una línea fina abajo: abierto.
- Los estados se distinguen por la forma, no solo por el color (0017).

## Bots

Un PR es de bot si su autor es de tipo `Bot` en GitHub o si su login está en una lista configurable. Hace falta la lista: un Renovate con PAT aparece como `User`.

## Colores

- Paleta salvia: verde salvia, arena claro, gris carbón y marrón suave.
- Modo claro y oscuro, con un botón. Al primer arranque sigue al sistema.
- Los valores exactos (23 colores por modo) están en `crates/ui/themes/salvia.toml`. La referencia visual está en `docs/diseno/`.
- El tema es un archivo de colores con nombre que se cambia sin recompilar.
- Contraste WCAG: texto 4,5:1 y elementos 3:1.

## Mods

Cada capacidad de cada servicio es un módulo incluido en el build que se prende o apaga en la configuración. Lo apagado no pide nada a ningún servicio. No hay scripts externos.

## Datos

- Al abrir se muestra la caché del disco y se refresca en segundo plano.
- La configuración (vistas, pestañas, mods, tema, servicios y la agrupación de cada proyecto) es un archivo de texto en `$XDG_CONFIG_HOME`, nunca con una credencial.
- La caché y el estado van en `$XDG_STATE_HOME`.
- Nada de gists ni de sincronizar con servicios externos.

## Configuración y alertas

- Se configura una vez y no se vuelve a tocar (#13). Las excepciones son pocas y la app avisa cuando puede:
  - renovar una credencial que vence, como el token de Jira;
  - volver a iniciar sesión en GitHub tras 6 meses sin uso;
  - instalar la GitHub App en una org nueva.
- La app avisa lo que importa: una credencial por vencer, un servicio que falla, una cuota agotada. Estas alertas son de la app, no notificaciones de los servicios.
- Conectar un servicio da el permiso, aunque cubra todo. Un repo o proyecto entra a la app solo si lo agrego.
- Las alertas se ven en un ícono con contador en la cabecera, que abre la pantalla de salud. Detalle en 0015.

## Login

- Cada servicio tiene su propio login y su propia credencial, siempre en el llavero del sistema.
- GitHub: una GitHub App de solo lectura, sin client secret, con tokens que expiran (0013). En una org la instala el owner; un miembro puede pedirla.
- Jira Cloud: un API token con scopes de solo lectura, que vence y se renueva a mano (0013).

## Ideas para copiar

- Filtrar con la sintaxis de búsqueda de cada servicio (gh-dash con GitHub).
- Mostrar primero la caché (ghr).
- "Archivado" que vuelve solo con actividad nueva (Octobox).

## Lo que ya existe y por qué no basta

gh-dash es lo más cercano, pero no tiene vistas propias, ni orden manual, ni milestones con %, y solo ve GitHub.

## Preguntas abiertas

- ¿Cómo se vincula un PR de GitHub con un ticket de Jira? Con la clave del ticket, en mayúsculas, en el título o la rama del PR, y sin llamar a Jira. Respondido en #12: `docs/fuentes/matriz.md`, sección 3.
- ¿Se publica en AUR? Se decide después de la V1, cuando haya usuarios.
