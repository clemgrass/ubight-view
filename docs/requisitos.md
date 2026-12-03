# Requisitos de ubight-view

Responde qué es ubight-view y por qué. El cómo está en `docs/decisiones/`.

## Qué es y para quién

Un tablero de escritorio para organizar el trabajo en GitHub. No es un cliente git.

Muestra ordenados mis PRs abiertos, los de bots, los que esperan mi revisión, los issues y el avance de cada milestone. Lo hice porque a veces llevo cinco cosas a la vez y el navegador me resulta lento.

Es para mí, pero el repo es público y cualquiera con su cuenta de GitHub debe poder usarlo igual. Es opinionado.

**Criterio de éxito:** si no queda más claro que GitHub en el navegador, no vale la pena.

## Restricciones

- Escritorio Linux (probado en Arch con Hyprland y Wayland), app con ventana. Ni terminal, ni web, ni celular. Un solo build.
- La mínima RAM posible. Pesa en cada decisión.
- Los nombres de mis repos privados no salen de la máquina, salvo hacia GitHub.

## Alcance

- **V1: solo lee.**
- **V2 (fuera de la V1):** quizá acciones como el merge. El código queda preparado: la autenticación se separa por capacidad (leer, notificaciones, escribir).

## La bandeja

Tres paneles. El prototipo vigente es "Prototipo · salvia, claro y oscuro" en un lienzo privado de claude.ai; los demás del lienzo son exploraciones descartadas. Sus valores se copian al repo en la tarea del tema.

- **Izquierda:** "Todo", "Te necesita" y mis vistas.
  - Una vista tiene un nombre libre y de 0 a n repos. Un repo puede estar en varias.
  - Se abre como carpeta y muestra sus repos.
  - Se crea, se renombra y se borra. Se le agregan y quitan repos.
  - El panel se pliega con un botón de menú.
- **Centro:** pestañas extensibles. Vienen PRs, Issues y Milestones; se pueden sumar Bots, Notificaciones, Releases y otras. Cada pestaña se quita y se agrega.
- **Derecha:** el detalle, que se oculta. En un PR o issue muestra cuánto sube el % de su milestone si se cierra.
- Los tres paneles cambian de ancho arrastrando el borde.

## Milestones

- El % lo calculamos nosotros: issues cerrados sobre el total.
- El avance se ve como una barra de bloques, uno por issue:
  - lleno: cerrado;
  - solo borde: abierto con un PR abierto;
  - gris: abierto.

## Bots

Un PR es de bot si su autor es de tipo `Bot` en GitHub o si su login está en una lista configurable. Hace falta la lista: un Renovate con PAT aparece como `User`.

## Colores

- Paleta salvia: verde salvia, arena claro, gris carbón y marrón suave.
- Modo claro y oscuro, con un botón. Al primer arranque sigue al sistema.
- Los valores exactos (23 colores por modo) están en el prototipo.
- El tema es un archivo de colores con nombre que se cambia sin recompilar.
- Contraste WCAG: texto 4,5:1 y elementos 3:1.

## Mods

Cada función extra es un módulo incluido en el build que se prende o apaga en la configuración. Lo apagado no pide nada a GitHub. En la V1 no hay scripts externos.

## Datos

- Al abrir se muestra la caché del disco y se refresca en segundo plano.
- La configuración (vistas, pestañas, mods, tema) es un archivo de texto en `$XDG_CONFIG_HOME`, nunca con el token.
- La caché y el estado van en `$XDG_STATE_HOME`.
- Nada de gists ni de sincronizar con servicios externos.

## Login

- Inicio de sesión con GitHub, sin client secret, con tokens que expiran.
- El token va en el llavero del sistema.
- Funciona con orgs que restringen las OAuth Apps, previa aprobación del owner de la org.

## Ideas para copiar

- Filtrar con la sintaxis de búsqueda de GitHub (gh-dash).
- Mostrar primero la caché (ghr).
- "Archivado" que vuelve solo con actividad nueva (Octobox).

## Lo que ya existe y por qué no basta

gh-dash es lo más cercano, pero no tiene vistas propias, ni orden manual, ni milestones con %.

## Preguntas abiertas

- ¿El token de una OAuth App sirve para `/notifications`? La documentación lo sugiere pero no lo garantiza. Se prueba con el smoke.
- ¿Se publica en AUR? Se decide después de la V1, cuando haya usuarios.
