//! El cuerpo de un POST a GraphQL, solo de lectura (0012).
//!
//! Lista blanca, sin parser completo: con las llaves y los paréntesis en
//! cero, el primer token de cada definición tiene que ser `query` o `{`.
//! Todo lo demás (`mutation`, `subscription`, `fragment`, descripciones,
//! definiciones de tipos) se rechaza. Los strings y los comentarios se saltan,
//! así que una llave o un `mutation` adentro no cuentan. Ver la spec del #37.

use serde::Deserialize;
use serde::de::IgnoredAny;

/// El cuerpo JSON que acepta GitHub. Una clave repetida o ajena es error de
/// serde: así no pasan dos `query` ni un `operationName`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GraphqlBody {
    query: String,
    #[serde(default, rename = "variables")]
    _variables: Option<IgnoredAny>,
}

/// Si el cuerpo es un JSON con un documento GraphQL de solo lectura. Los
/// escapes de JSON (`\u006d`) ya vienen decodificados al mirar el documento.
pub(crate) fn is_read_only_body(body: &[u8]) -> bool {
    serde_json::from_slice::<GraphqlBody>(body).is_ok_and(|body| is_read_only(&body.query))
}

/// Si cada definición del documento es una `query` (con la palabra o con
/// `{`). Solo acepta ASCII imprimible, tab, LF y CR: así ningún espacio o
/// salto de línea Unicode se lee distinto aquí y en GitHub.
fn is_read_only(document: &str) -> bool {
    let bytes = document.as_bytes();
    if !bytes
        .iter()
        .all(|&byte| matches!(byte, b'\t' | b'\n' | b'\r' | b' '..=b'~'))
    {
        return false;
    }
    let mut braces = 0_usize;
    let mut parens = 0_usize;
    let mut open = false;
    let mut definitions = 0_usize;
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' | b',' => {
                i += 1;
                continue;
            }
            b'#' => {
                i = skip_comment(bytes, i);
                continue;
            }
            _ => {}
        }
        if !open {
            let starts_query = byte == b'{' || word(bytes, i) == b"query";
            if !starts_query {
                return false;
            }
            open = true;
            definitions += 1;
        }
        i = match byte {
            b'"' => match skip_string(bytes, i) {
                Some(next) => next,
                None => return false,
            },
            b'{' => {
                braces += 1;
                i + 1
            }
            b'}' => {
                let Some(left) = braces.checked_sub(1) else {
                    return false;
                };
                braces = left;
                if braces == 0 && parens == 0 {
                    open = false;
                }
                i + 1
            }
            b'(' => {
                parens += 1;
                i + 1
            }
            b')' => {
                let Some(left) = parens.checked_sub(1) else {
                    return false;
                };
                parens = left;
                i + 1
            }
            _ if is_name_byte(byte) => i + word(bytes, i).len(),
            _ => i + 1,
        };
    }
    !open && definitions > 0
}

/// Un comentario va de `#` hasta LF o CR, sin incluirlo.
fn skip_comment(bytes: &[u8], start: usize) -> usize {
    bytes
        .iter()
        .skip(start)
        .position(|&byte| byte == b'\n' || byte == b'\r')
        .map_or(bytes.len(), |offset| start + offset)
}

/// La palabra (`[A-Za-z0-9_]*`) que empieza en `start`. Vacía si no hay.
fn word(bytes: &[u8], start: usize) -> &[u8] {
    let rest = bytes.get(start..).unwrap_or_default();
    let len = rest
        .iter()
        .position(|&byte| !is_name_byte(byte))
        .unwrap_or(rest.len());
    rest.get(..len).unwrap_or_default()
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Salta el string que empieza en `start` y devuelve dónde sigue. `None` si
/// no termina o trae un escape inválido. Un string normal no cruza líneas y
/// escapa con `\` (ver [`escape_len`]); un block string (`"""`) termina en el
/// primer `"""` que no sea `\"""`.
fn skip_string(bytes: &[u8], start: usize) -> Option<usize> {
    let rest = bytes.get(start..)?;
    if rest.starts_with(b"\"\"\"") {
        let mut j = start + 3;
        loop {
            let tail = bytes.get(j..)?;
            if tail.is_empty() {
                return None;
            }
            if tail.starts_with(b"\\\"\"\"") {
                j += 4;
            } else if tail.starts_with(b"\"\"\"") {
                return Some(j + 3);
            } else {
                j += 1;
            }
        }
    }
    let mut j = start + 1;
    loop {
        match bytes.get(j)? {
            b'"' => return Some(j + 1),
            b'\\' => j += escape_len(bytes.get(j + 1..)?)?,
            b'\n' | b'\r' => return None,
            _ => j += 1,
        }
    }
}

/// El largo de un escape de un string normal, contando el `\`, con `after`
/// lo que viene después del `\`. Valen `" \ / b f n r t` y `u` con cuatro
/// dígitos hexadecimales. Cualquier otro (un salto de línea incluido) es
/// `None`: el string no es válido.
fn escape_len(after: &[u8]) -> Option<usize> {
    match after.first()? {
        b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => Some(2),
        b'u' => {
            let digits = after.get(1..5)?;
            digits.iter().all(u8::is_ascii_hexdigit).then_some(6)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
