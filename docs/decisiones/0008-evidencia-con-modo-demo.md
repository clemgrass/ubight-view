---
status: "accepted"
date: 2026-12-03
decision-makers: dueño del repo
---

# Evidencia: modo demo y guion interno

## Contexto y problema

La IA debe recorrer la app de verdad y mostrar capturas. Esas capturas viajan al proveedor del modelo, y con datos reales llevarían los nombres de repos privados.

En la máquina hay `grim`, `wtype` y `hyprctl`, pero no `ydotool`, así que no se pueden simular clics.

## Opciones consideradas

- Guion interno en la app
- `grim` + `wtype` + `hyprctl`

## Decisión

- **Modo demo:** `--demo` carga fixtures sintéticos, sin token ni red. Todo recorrido de la IA usa este modo.
- **Guion interno:** una feature de cargo `evidence`, fuera del release, que con `--script pasos.toml` hace clics, arrastra bordes y pliega paneles, y guarda una captura por paso desde la propia app.
- **Dónde corre:** si se puede, en un monitor headless de Hyprland, para no tomar la pantalla del dueño (no verificado).
- **Capturas:** en `.tmp/evidencia/`. Se muestran en la sesión y se borran al cerrar la tarea.
- **Prueba de una persona:** el dueño prueba a mano, con datos reales, lo que cambió en cada PR. Queda en la sección "Prueba manual".

### Consecuencias

- Buena: no se roba el foco ni el teclado, cubre el mouse y no expone datos reales.
- Mala: hay código extra, y las acciones son eventos internos, no input real.

### Confirmación

- `mise run ci` compila el release sin la feature `evidence`.
- El modo demo no abre conexiones de red (test).

## Pros y contras de las opciones

### Guion interno

- Bueno: es determinista y cubre clics y arrastres.
- Malo: no prueba el input real del compositor.

### `grim` + `wtype` + `hyprctl`

- Bueno: sin código extra, con teclado real.
- Malo: roba el foco y no hace clics sin `ydotool`.

## Más información

- https://wiki.hypr.land (salidas headless: no verificado)

(revisado 2026-12-03)
