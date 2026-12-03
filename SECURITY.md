# Seguridad

## Cómo reportar una vulnerabilidad

No abras un issue público. Usa el [reporte privado de GitHub](https://github.com/clemgrass/ubight-view/security/advisories/new).

Cuenta qué encontraste, cómo reproducirlo y qué versión usas.

## Versiones con arreglos

Solo la última versión 0.x recibe arreglos de seguridad.

## Qué cuida el proyecto

- El token de GitHub vive solo en el llavero del sistema (Secret Service). Nunca se guarda en archivos, logs ni caché.
- La V1 no escribe en GitHub. Solo lee.
- El contenido que viene de GitHub se muestra como texto, sin HTML ni imágenes remotas.
