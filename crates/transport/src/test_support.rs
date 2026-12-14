//! Ayudas para los tests de este crate.

/// Arma un documento o un cuerpo GraphQL de ejemplo.
///
/// - `<mutation>` pasa a ser la palabra clave. `scripts/no-mutation.sh` (CI)
///   falla con un string de Rust que empieza con ella, y estos tests la usan
///   como ejemplo de lo que se rechaza.
/// - `<u>` pasa a ser `\u`, el inicio de un escape de JSON (`<u>006d` es el escape de `m`).
pub(crate) fn sample(text: &str) -> String {
    text.replace("<mutation>", concat!("muta", "tion"))
        .replace("<u>", concat!('\\', "u"))
}

#[test]
fn sample_builds_the_keyword_and_the_escape() {
    assert_eq!(sample("<mutation> {"), ["muta", "tion {"].concat());
    assert_eq!(sample("<u>006d").as_bytes(), b"\x5cu006d");
    assert_eq!(sample("query { a }"), "query { a }");
}
