//! La página de una pieza en su servicio, y qué URL se puede abrir en el
//! navegador (#65).
//!
//! La URL viene del servicio, que no es confiable (AGENTS.md, "Token"). Aquí
//! se decide si se abre, con reglas estrictas y sin crates: lo dudoso se
//! rechaza. Spec: `docs/superpowers/specs/2026-12-10-abrir-navegador-design.md`.

use crate::common::ServiceId;

/// El largo máximo de una URL que se abre, en bytes (decisión de la IA).
pub const MAX_URL_LEN: usize = 2048;

/// Una URL que pasó `WebUrl::parse`: `https`, sin credenciales ni puerto y
/// con un host permitido. No tiene otro constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebUrl(String);

/// Por qué una URL no se abre. La primera regla que falla da el motivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    Empty,
    TooLong,
    /// Un carácter fuera de la lista blanca (`is_url_byte`), o un segundo `#`.
    Character,
    /// Un `%` sin dos dígitos hex, o que codifica un carácter de control.
    Escape,
    /// No empieza con `https://`, exacto y en minúsculas.
    Scheme,
    /// Trae usuario o contraseña: un `@` en la autoridad.
    Credentials,
    /// Trae puerto: un `:` en la autoridad.
    Port,
    NoHost,
    /// El host no es uno de los permitidos.
    Host,
}

impl WebUrl {
    /// Valida `raw` contra los hosts permitidos `hosts`. La URL queda tal
    /// cual llegó, sin normalizar.
    pub fn parse(raw: &str, hosts: &[&str]) -> Result<Self, Rejected> {
        if raw.is_empty() {
            return Err(Rejected::Empty);
        }
        if raw.len() > MAX_URL_LEN {
            return Err(Rejected::TooLong);
        }
        // Desde aquí todo es ASCII: cortar por bytes no parte un carácter.
        if !raw.bytes().all(is_url_byte) {
            return Err(Rejected::Character);
        }
        check_escapes(raw)?;
        let Some(rest) = raw.strip_prefix(SCHEME) else {
            return Err(Rejected::Scheme);
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, tail) = rest.split_at(end);
        if host.contains('@') {
            return Err(Rejected::Credentials);
        }
        if host.contains(':') {
            return Err(Rejected::Port);
        }
        if host.is_empty() {
            return Err(Rejected::NoHost);
        }
        let host_ok = host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
        if !host_ok || !hosts.iter().any(|h| h.eq_ignore_ascii_case(host)) {
            return Err(Rejected::Host);
        }
        // El fragmento no lleva otro `#` (RFC 3986 §3.5).
        if tail.matches('#').count() > 1 {
            return Err(Rejected::Character);
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Los hosts donde cada servicio tiene sus páginas. Llegan de afuera: en
/// `--demo`, los `.example`; con servicios reales, de la config (#32).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebHosts {
    hosts: Vec<(ServiceId, String)>,
}

impl WebHosts {
    /// Suma `host` a los de `service`.
    pub fn with(mut self, service: ServiceId, host: impl Into<String>) -> Self {
        self.hosts.push((service, host.into()));
        self
    }

    /// `raw` validada con los hosts de `service`. `None` si no pasa.
    pub fn url(&self, service: &ServiceId, raw: &str) -> Option<WebUrl> {
        let hosts: Vec<&str> = self
            .hosts
            .iter()
            .filter(|(s, _)| s == service)
            .map(|(_, host)| host.as_str())
            .collect();
        WebUrl::parse(raw, &hosts).ok()
    }
}

/// El esquema, exacto y en minúsculas. RFC 3986 §3.1 lo deja sin distinguir
/// mayúsculas, pero la URL se abre sin normalizar y `xdg-open` busca el
/// navegador con `x-scheme-handler/HTTPS`, que sí las distingue: con
/// `HTTPS://` cae en `$BROWSER` o en su lista interna (ADR 0020).
const SCHEME: &str = "https://";

/// Un byte que puede ir en la URL: los no reservados, los reservados de RFC
/// 3986 sin `[`, `]` (solo sirven para un host IPv6) ni `*`, y `%`. `*` queda
/// fuera porque `xdg-open`, con un `$BROWSER` que lleva `%s`, expande globs
/// sin comillas (ADR 0020). Fuera quedan también los espacios, los de
/// control, `\`, `"`, `<`, `>`, `` ` ``, `{`, `}`, `|`, `^` y todo byte no
/// ASCII.
fn is_url_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"-._~:/?#@!$&'()+,;=%".contains(&b)
}

/// Cada `%` va con dos dígitos hex y no codifica un carácter de control.
fn check_escapes(raw: &str) -> Result<(), Rejected> {
    let bytes = raw.as_bytes();
    for (i, _) in raw.match_indices('%') {
        let digit = |at: usize| bytes.get(at).and_then(|&b| char::from(b).to_digit(16));
        let (Some(high), Some(low)) = (digit(i + 1), digit(i + 2)) else {
            return Err(Rejected::Escape);
        };
        let value = high * 16 + low;
        if value < 0x20 || value == 0x7f {
            return Err(Rejected::Escape);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GITHUB: &[&str] = &["github.example"];

    fn parse(raw: &str) -> Result<WebUrl, Rejected> {
        WebUrl::parse(raw, GITHUB)
    }

    fn accepted(raw: &str) {
        assert_eq!(
            parse(raw).map(|u| u.as_str().to_owned()),
            Ok(raw.to_owned()),
            "{raw}"
        );
    }

    fn rejected(raw: &str, why: Rejected) {
        assert_eq!(parse(raw), Err(why), "{raw:?}");
    }

    // --- Feliz ---

    #[test]
    fn https_with_an_allowed_host_opens_as_it_came() {
        accepted("https://github.example/demo/bandeja/issues/16");
        accepted("https://github.example");
        accepted("https://github.example/");
    }

    // --- Borde ---

    #[test]
    fn host_ignores_case() {
        accepted("https://GitHub.Example/demo/bandeja/pull/40");
        accepted("https://GITHUB.EXAMPLE");
    }

    #[test]
    fn path_query_and_fragment_pass_with_their_escapes() {
        accepted("https://github.example/demo/a%20b%2Fc?q=is%3Aopen&x=1#issuecomment-7");
        accepted("https://github.example?x=1");
        accepted("https://github.example#top");
        accepted("https://github.example/a:b@c/~d_e.f!$&'()+,;=");
    }

    #[test]
    fn one_of_several_allowed_hosts_passes() {
        let hosts = &["github.example", "jira.example"];

        assert!(WebUrl::parse("https://jira.example/browse/DEMO-11", hosts).is_ok());
    }

    #[test]
    fn longest_allowed_url_passes_and_one_more_byte_does_not() {
        let base = "https://github.example/";
        let fill = "a".repeat(MAX_URL_LEN - base.len());
        let max = format!("{base}{fill}");

        // Sin el texto en el mensaje: son 2 KB de "a".
        assert!(parse(&max).is_ok());
        assert_eq!(parse(&format!("{max}a")).err(), Some(Rejected::TooLong));
    }

    // --- Negativos ---

    #[test]
    fn empty_is_rejected() {
        rejected("", Rejected::Empty);
    }

    #[test]
    fn other_schemes_are_rejected() {
        for raw in [
            "http://github.example/demo",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/plain,hola",
            "ftp://github.example/",
            "https:github.example",
            "https:/github.example",
            "//github.example/demo",
            "github.example/demo",
            "httpsx://github.example",
        ] {
            rejected(raw, Rejected::Scheme);
        }
    }

    #[test]
    fn scheme_in_capitals_is_rejected() {
        // Se abre sin normalizar, y xdg-open busca el navegador con
        // x-scheme-handler/HTTPS, que distingue mayúsculas: caería en
        // $BROWSER o en su lista interna.
        for raw in [
            "HTTPS://github.example/demo/bandeja/pull/40",
            "Https://github.example/",
            "hTTPs://github.example/",
        ] {
            rejected(raw, Rejected::Scheme);
        }
    }

    #[test]
    fn asterisk_is_rejected() {
        // Con un $BROWSER que lleva %s, xdg-open expande globs sin comillas.
        rejected("https://github.example/*", Rejected::Character);
        rejected("https://github.example/demo?q=*.rs", Rejected::Character);
    }

    #[test]
    fn credentials_are_rejected() {
        rejected("https://ana@github.example/", Rejected::Credentials);
        rejected("https://ana:clave@github.example/", Rejected::Credentials);
        // El host real es evil.test: lo de antes de @ es el usuario.
        rejected("https://github.example@evil.test/", Rejected::Credentials);
        rejected("https://@github.example/", Rejected::Credentials);
    }

    #[test]
    fn any_port_is_rejected() {
        rejected("https://github.example:8443/", Rejected::Port);
        rejected("https://github.example:443/", Rejected::Port);
        rejected("https://github.example:/", Rejected::Port);
    }

    #[test]
    fn missing_host_is_rejected() {
        rejected("https://", Rejected::NoHost);
        rejected("https:///demo/bandeja", Rejected::NoHost);
        rejected("https://?x=1", Rejected::NoHost);
    }

    #[test]
    fn host_must_be_exactly_an_allowed_one() {
        for raw in [
            "https://github.example.evil.test/",
            "https://evil.test/github.example",
            "https://api.github.example/",
            "https://evilgithub.example/",
            "https://github.example./",
            "https://github.exampl/",
            "https://jira.example/browse/DEMO-11",
            "https://xn--gthub-zsa.example/",
            "https://%67ithub.example/",
            "https://github%2eexample/",
        ] {
            rejected(raw, Rejected::Host);
        }
    }

    #[test]
    fn characters_outside_rfc_3986_are_rejected() {
        for raw in [
            "https://github.example/a b",
            " https://github.example/",
            "https://github.example/\n",
            "https://github.example/\u{0}",
            "https://github.example/\t",
            "https://github.example/\u{7f}",
            "https://evil.test\\@github.example/",
            "https://github.example\\evil.test",
            "https://gíthub.example/",
            "https://github.example/ñ",
            "https://github.example/\u{202e}",
            "https://github.example/\"",
            "https://github.example/<script>",
            "https://github.example/{x}|^`",
            "https://[::1]/",
            "https://github.example/#a#b",
        ] {
            rejected(raw, Rejected::Character);
        }
    }

    #[test]
    fn bad_or_control_escapes_are_rejected() {
        for raw in [
            "https://github.example/%",
            "https://github.example/%2",
            "https://github.example/%zz",
            "https://github.example/%00",
            "https://github.example/%0a",
            "https://github.example/%1F",
            "https://github.example/%7f",
        ] {
            rejected(raw, Rejected::Escape);
        }
    }

    #[test]
    fn no_allowed_hosts_opens_nothing() {
        assert_eq!(
            WebUrl::parse("https://github.example/", &[]),
            Err(Rejected::Host)
        );
    }

    // --- Hosts por servicio ---

    fn hosts() -> WebHosts {
        WebHosts::default()
            .with(ServiceId::new("github"), "github.example")
            .with(ServiceId::new("jira"), "jira.example")
    }

    #[test]
    fn service_url_uses_its_own_hosts() {
        let github = ServiceId::new("github");
        let url = hosts().url(&github, "https://github.example/demo/bandeja/issues/16");

        assert_eq!(
            url.as_ref().map(WebUrl::as_str),
            Some("https://github.example/demo/bandeja/issues/16")
        );
    }

    #[test]
    fn service_with_two_hosts_accepts_both() {
        let jira = ServiceId::new("jira");
        let hosts = hosts().with(jira.clone(), "otro.example");

        assert!(
            hosts
                .url(&jira, "https://jira.example/browse/DEMO-1")
                .is_some()
        );
        assert!(
            hosts
                .url(&jira, "https://otro.example/browse/DEMO-1")
                .is_some()
        );
    }

    #[test]
    fn host_of_another_service_or_unknown_service_is_rejected() {
        let github = ServiceId::new("github");
        let plane = ServiceId::new("plane");

        assert_eq!(
            hosts().url(&github, "https://jira.example/browse/DEMO-1"),
            None
        );
        assert_eq!(hosts().url(&plane, "https://github.example/"), None);
        assert_eq!(
            WebHosts::default().url(&github, "https://github.example/"),
            None
        );
    }
}
