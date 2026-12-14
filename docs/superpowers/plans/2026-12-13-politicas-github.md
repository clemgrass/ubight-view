# Plan: políticas de GitHub en `transport` (#37)

Spec: `docs/superpowers/specs/2026-12-13-politicas-github-design.md`. TDD: el test primero, verlo fallar por la razón correcta, después el código. `mise run check` al cerrar cada paso.

1. Query string por plantilla en `Policy`: `Param`, claves cerradas, sin repetidas, valores seguros, obligatorios exactos. Los tests del #36 que usan query declaran sus claves.
2. Regla de cuerpo `Body::GraphqlQuery`: lexer mínimo que exige `query` o `{` al inicio de cada definición, y lectura del JSON con `serde_json`.
3. `GithubApi`: plantillas, `get` y `graphql`, con los tests de 0012 y 0014 (incluida la URL de `rel="next"`).
4. `GithubLogin`: device flow sin credencial; no llega a `api.github.com`.
5. Quitar los `expect(dead_code, …(#14))` y poner al día la doc del crate.
6. `mise run ci`.
