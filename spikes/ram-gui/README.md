# Prueba de RAM: egui vs Slint (0001, #6)

La misma bandeja mínima en cuatro variantes: un panel redimensionable, una carpeta plegable y una barra de bloques.

| Variante | Framework | Renderer |
|---|---|---|
| `egui-glow` | eframe 0.37.0 | glow (OpenGL) |
| `egui-wgpu` | eframe 0.37.0 | wgpu |
| `slint-software` | Slint 1.19.1 | software |
| `slint-femtovg` | Slint 1.19.1 | femtovg (OpenGL) |

Todas usan solo Wayland, con accesibilidad (AccessKit) activa.

## Por qué está fuera del workspace

Es un workspace aparte. No entra al build, los tests ni el `cargo deny` del producto. Slint (GPL o royalty-free) y las fuentes de egui traen licencias que `deny.toml` no permite. El código queda versionado para repetir la medición.

## Cómo se mide

```
spikes/ram-gui/medir.sh
```

- Compila cada variante con dos perfiles: `release` (`opt-level = 3`) y `release-z` (`opt-level = "z"`). Ambos usan `lto`, `codegen-units = 1`, `panic = "abort"` y `strip`.
- Mide cada binario con `scripts/ram.sh` (lo mismo que `mise run ram`): 5 segundos en reposo y después RSS y PSS de `/proc/<pid>/smaps_rollup`.
- Allocator: glibc tal cual y glibc con `MALLOC_ARENA_MAX=2`. Ninguno suma un crate.
- 3 corridas por combinación. La tabla muestra la mediana.
- Abre una ventana por medición en la sesión actual, donde Hyprland la ponga.

Los resultados quedan en `.tmp/ram-gui/`. La tabla del 2026-12-07 y la decisión (Slint por software) están en la 0001.

## Excepción a la regla de 7 días (0005)

Toda build de GUI necesita `pin-project-lite`, por `tracing` vía winit y calloop. El 2026-12-07, de la 0.2.7 a la 0.2.18 estaban yanked. La 0.2.19 se publicó el 2026-12-02 a las 16:29 UTC; su CHANGELOG dice que corrige bugs de soundness.

- El dueño decidió el 2026-12-07 medir ya, sin esperar a que la 0.2.19 cumpla 7 días.
- El `Cargo.lock` de esta prueba se generó con la edad mínima en 4 días, solo para esa resolución.
- `edad-lock.sh` lista lo que quedó con menos de 7 días.
- Solo `pin-project-lite` 0.2.19 puede quedar así. Cualquier otro crate se bajó a una versión de más de 7 días.
- Las builds siguientes respetan la regla: Cargo conserva lo que ya está en el lock.
- El producto (`crates/`) no usa esta excepción.
