# Seguridad

## Cómo reportar una vulnerabilidad

No abras un issue público. Usa el [reporte privado de GitHub](https://github.com/clemgrass/ubight-view/security/advisories/new).

Cuenta qué encontraste, cómo reproducirlo y qué versión usas.

## Versiones con arreglos

Solo la última versión 0.x recibe arreglos de seguridad.

## Qué cuida el proyecto

- Las credenciales de cada servicio (GitHub, Jira) viven solo en el llavero del sistema (Secret Service). Nunca se guardan en archivos, logs ni caché.
- Hasta la V3 no escribe en ningún servicio. La app lo impide en su capa de red, que solo deja pasar una lista cerrada de llamadas de lectura por servicio y, en GraphQL, solo consultas. Donde el servicio lo permite, la credencial además pide solo lectura.
- El contenido que viene de los servicios se muestra como texto, sin HTML ni imágenes remotas.
