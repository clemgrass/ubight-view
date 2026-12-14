//! Tests de la base de políticas (0012) con una política de ejemplo sobre
//! `FakeSender`. Los valores son inventados.

use std::sync::Arc;

use super::{Body, Param, Policy, Route};
use crate::test_support::sample;
use crate::{Error, FakeSender, Method, Response, Secret};

const HOST: &str = "api.example.test";
const TOKEN: &str = "valor-inventado-123";

static ROUTES: &[Route] = &[
    Route::get("/repos/{owner}/{repo}/actions/runs")
        .query(&[Param::optional("per_page"), Param::optional("after")]),
    Route::get("/repos/{owner}/{repo}/secrets")
        .query(&[Param::required("hide", "true"), Param::optional("after")]),
    Route::get("/user/installations"),
    Route::post("/graphql"),
    Route::post("/solo-lectura").body(Body::GraphqlQuery),
];

const READ_ONLY: &str = "https://api.example.test/solo-lectura";

const RUNS: &str = "https://api.example.test/repos/ana-demo/bandeja/actions/runs";
const SECRETS: &str = "https://api.example.test/repos/ana-demo/bandeja/secrets";
const INSTALLATIONS: &str = "https://api.example.test/user/installations";
const GRAPHQL: &str = "https://api.example.test/graphql";

fn setup(bearer: Option<&str>) -> (Arc<FakeSender>, Policy) {
    let fake = Arc::new(FakeSender::new());
    let policy = Policy::new(
        fake.clone(),
        HOST,
        ROUTES,
        bearer.map(|value| Secret::new(value.to_owned())),
    );
    (fake, policy)
}

fn ok() -> Response {
    Response::new(200, Vec::new(), b"{}".to_vec())
}

fn redirect(status: u16, location: &str) -> Response {
    Response::new(
        status,
        vec![("Location".to_owned(), location.to_owned())],
        Vec::new(),
    )
}

/// Envía un GET con una respuesta 200 preparada.
fn get(url: &str) -> (Result<Response, Error>, Arc<FakeSender>) {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(ok());
    (policy.send(Method::Get, url, None), fake)
}

fn assert_rejected(url: &str, want: Error) {
    let (result, fake) = get(url);
    assert_eq!(result.err(), Some(want), "{url}");
    assert!(fake.calls().is_empty(), "se envió {url}");
}

fn urls(fake: &FakeSender) -> Vec<String> {
    fake.calls().into_iter().map(|call| call.url).collect()
}

// Rutas

#[test]
fn template_with_variables_passes() {
    let (result, fake) = get(RUNS);
    assert_eq!(result.map(|r| r.status()), Ok(200));
    assert_eq!(urls(&fake), [RUNS]);
}

#[test]
fn fixed_template_passes() {
    let (result, fake) = get(INSTALLATIONS);
    assert!(result.is_ok());
    assert_eq!(urls(&fake), [INSTALLATIONS]);
}

#[test]
fn query_string_is_not_part_of_the_template() {
    let url = format!("{RUNS}?per_page=50&after=abc%3D");
    let (result, fake) = get(&url);
    assert!(result.is_ok());
    assert_eq!(urls(&fake), [url]);
}

#[test]
fn encoded_slash_in_query_passes() {
    let (result, _) = get(&format!("{RUNS}?after=a%2Fb"));
    assert!(result.is_ok());
}

// Query string (0014): claves cerradas por ruta, sin repetir, con valores
// seguros, y los obligatorios exactos.

#[test]
fn listed_keys_pass_in_any_order() {
    for query in [
        "after=abc%3D&per_page=50",
        "per_page=50",
        "after=Ab-1_2.x~3",
    ] {
        let url = format!("{RUNS}?{query}");
        let (result, fake) = get(&url);
        assert!(result.is_ok(), "{query}");
        assert_eq!(urls(&fake), [url]);
    }
}

#[test]
fn empty_value_passes() {
    let (result, _) = get(&format!("{RUNS}?after=&per_page=50"));
    assert!(result.is_ok());
}

#[test]
fn route_without_keys_rejects_any_query() {
    assert_rejected(&format!("{INSTALLATIONS}?per_page=1"), Error::NotAllowed);
    let (fake, policy) = setup(Some(TOKEN));
    let result = policy.send(Method::Post, &format!("{GRAPHQL}?x=1"), Some(b"{}"));
    assert_eq!(result.err(), Some(Error::NotAllowed));
    assert!(fake.calls().is_empty());
}

#[test]
fn malformed_query_is_rejected() {
    for query in [
        "status=failure",
        "after=a&after=b",
        "per%5Fpage=1",
        "PER_PAGE=1",
        "after",
        "after=a&per_page",
        "",
        "&",
        "after=a&",
        "&after=a",
        "after=a&&per_page=1",
        "=a",
    ] {
        assert_rejected(&format!("{RUNS}?{query}"), Error::NotAllowed);
    }
}

#[test]
fn unsafe_values_are_not_sent() {
    for value in [
        "%0d%0a", "%0D%0A", "%0a", "%00", "%1f", "%7F", "%09", "%G1", "%2", "%", "a+b", "a/b",
        "a=b", "a,b", "a;b", "a:b", "a@b", "a!b", "a$b", "a'b", "a(b)", "a*b", "a?b", "a\"b",
        "a{b}", "a|b", "a\\b", "a^b", "a`b", "a b", "a\r\nb", "á",
    ] {
        let url = format!("{RUNS}?after={value}");
        let (result, fake) = get(&url);
        assert!(result.is_err(), "pasó {value:?}");
        assert!(fake.calls().is_empty(), "se envió {value:?}");
    }
}

#[test]
fn unsafe_value_that_parses_is_not_allowed() {
    for value in ["%0d%0a", "%00", "%G1", "a+b", "a/b", "a=b", "a?b"] {
        assert_rejected(&format!("{RUNS}?after={value}"), Error::NotAllowed);
    }
}

#[test]
fn required_param_passes_with_its_exact_value() {
    for query in ["hide=true", "after=abc%3D&hide=true", "hide=true&after="] {
        let url = format!("{SECRETS}?{query}");
        let (result, fake) = get(&url);
        assert!(result.is_ok(), "{query}");
        assert_eq!(urls(&fake), [url]);
    }
}

#[test]
fn required_param_missing_or_different_is_rejected() {
    for url in [
        SECRETS.to_owned(),
        format!("{SECRETS}?after=abc%3D"),
        format!("{SECRETS}?hide=false"),
        format!("{SECRETS}?hide="),
        format!("{SECRETS}?hide"),
        format!("{SECRETS}?hide=TRUE"),
        format!("{SECRETS}?hide=%74rue"),
        format!("{SECRETS}?hide=true&hide=true"),
        format!("{SECRETS}?hide=true&hide=false"),
        format!("{SECRETS}?hide=true&h%69de=false"),
        format!("{SECRETS}?h%69de=true"),
    ] {
        assert_rejected(&url, Error::NotAllowed);
    }
}

#[test]
fn redirect_must_keep_the_required_param() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(redirect(302, "/repos/ana-demo/bandeja/secrets?after=x"));
    fake.respond(ok());
    let url = format!("{SECRETS}?hide=true");
    let result = policy.send(Method::Get, &url, None);
    assert_eq!(result.err(), Some(Error::NotAllowed));
    assert_eq!(urls(&fake), [url]);
}

#[test]
fn redirect_with_the_required_param_is_followed() {
    let (fake, policy) = setup(Some(TOKEN));
    let next = format!("{SECRETS}?hide=true&after=x");
    fake.respond(redirect(302, &next));
    fake.respond(ok());
    let url = format!("{SECRETS}?hide=true");
    assert!(policy.send(Method::Get, &url, None).is_ok());
    assert_eq!(urls(&fake), [url, next]);
}

#[test]
fn post_to_its_route_passes() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(ok());
    let result = policy.send(Method::Post, GRAPHQL, Some(b"{}"));
    assert!(result.is_ok());
    assert_eq!(fake.calls()[0].method, Method::Post);
}

#[test]
fn method_outside_the_policy_is_rejected() {
    assert_rejected(GRAPHQL, Error::NotAllowed);
    let (fake, policy) = setup(Some(TOKEN));
    let result = policy.send(Method::Post, RUNS, Some(b"{}"));
    assert_eq!(result.err(), Some(Error::NotAllowed));
    assert!(fake.calls().is_empty());
}

#[test]
fn path_outside_the_templates_is_rejected() {
    for path in [
        "/repos/ana-demo/bandeja/contents/x",
        "/repos/ana-demo/bandeja/actions/runs/1",
        "/repos/ana-demo/bandeja/actions/runs/",
        "/repos/ana-demo/actions/runs",
        "/repos//bandeja/actions/runs",
        "/repos/./bandeja/actions/runs",
        "/Repos/ana-demo/bandeja/actions/runs",
        "/",
        "",
    ] {
        assert_rejected(&format!("https://{HOST}{path}"), Error::NotAllowed);
    }
}

#[test]
fn other_host_is_rejected() {
    for host in [
        "api.example.org",
        "evil.api.example.test",
        "api.example.test.evil",
        "API.EXAMPLE.TEST",
    ] {
        assert_rejected(
            &format!("https://{host}/user/installations"),
            Error::NotAllowed,
        );
    }
}

#[test]
fn scheme_port_and_user_are_rejected() {
    for url in [
        "http://api.example.test/user/installations",
        "https://api.example.test:/user/installations",
        "https://api.example.test:443/user/installations",
        "https://api.example.test:8443/user/installations",
        "https://ana-demo@api.example.test/user/installations",
        "https://ana-demo:clave@api.example.test/user/installations",
    ] {
        assert_rejected(url, Error::NotAllowed);
    }
}

#[test]
fn malformed_url_is_rejected() {
    for url in [
        "/user/installations",
        "api.example.test/user/installations",
        "https://api.example.test/user/installations#x",
        "no es una url",
        "",
    ] {
        assert_rejected(url, Error::InvalidUrl);
    }
}

// Secuencias peligrosas: se rechazan antes de comparar, también donde la
// plantilla calzaría con un segmento variable.

#[test]
fn dot_dot_is_rejected_before_matching() {
    for owner in ["..", "a..b"] {
        assert_rejected(
            &format!("https://{HOST}/repos/{owner}/bandeja/actions/runs"),
            Error::UnsafePath,
        );
    }
    assert_rejected(
        &format!("https://{HOST}/repos/ana-demo/bandeja/actions/runs/../../../user/installations"),
        Error::UnsafePath,
    );
}

#[test]
fn encoded_sequences_are_rejected_in_any_case() {
    for owner in [
        "%2e%2e",
        "%2E%2E",
        "%2e.",
        "a%2fb",
        "a%2Fb",
        "a%5cb",
        "a%5Cb",
        "%252e%252e",
        "a%25",
    ] {
        assert_rejected(
            &format!("https://{HOST}/repos/{owner}/bandeja/actions/runs"),
            Error::UnsafePath,
        );
    }
}

#[test]
fn raw_backslash_is_rejected() {
    assert_rejected(
        &format!("https://{HOST}/repos/a\\b/bandeja/actions/runs"),
        Error::UnsafePath,
    );
}

// Un segmento variable acepta solo los caracteres no reservados de RFC 3986:
// A-Z a-z 0-9 . _ ~ -

#[test]
fn variable_segment_accepts_unreserved_characters() {
    let url = format!("https://{HOST}/repos/Ana-demo_2.x~1/bandeja/actions/runs");
    let (result, fake) = get(&url);
    assert!(result.is_ok());
    assert_eq!(urls(&fake), [url]);
}

#[test]
fn variable_segment_rejects_everything_else() {
    for owner in [
        "%ef%bc%8e%ef%bc%8e",
        "%c0%ae",
        "%u002e",
        "аdmin",
        ".;x",
        ";",
        ".%20",
        "%00",
        "%0d%0a",
        "%3F",
        "%23",
        "{x}",
        "a\"b",
        "a|b",
        "a^b",
        "a:b@c",
        "a b",
        "a+b",
        "a=b",
        "a,b",
        "a!b",
        "a$b",
        "a'b",
        "a(b)",
        "a*b",
    ] {
        let url = format!("https://{HOST}/repos/{owner}/bandeja/actions/runs");
        let (result, fake) = get(&url);
        assert!(result.is_err(), "pasó {owner}");
        assert!(fake.calls().is_empty(), "se envió {owner}");
    }
}

#[test]
fn rejected_variable_segment_that_parses_is_not_allowed() {
    for owner in ["%c0%ae", ".;x", "%3F", "a:b@c", "a+b", "a(b)"] {
        assert_rejected(
            &format!("https://{HOST}/repos/{owner}/bandeja/actions/runs"),
            Error::NotAllowed,
        );
    }
}

// Regla del cuerpo

#[test]
fn graphql_body_rule_passes_a_query() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(ok());
    let result = policy.send(Method::Post, READ_ONLY, Some(br#"{"query":"query { a }"}"#));
    assert!(result.is_ok());
    assert_eq!(urls(&fake), [READ_ONLY]);
}

#[test]
fn graphql_body_rule_rejects_a_mutation_before_sending() {
    let mutation = sample(r#"{"query":"<mutation> { a }"}"#);
    for body in [Some(mutation.as_bytes()), Some(&b""[..]), None] {
        let (fake, policy) = setup(Some(TOKEN));
        fake.respond(ok());
        let result = policy.send(Method::Post, READ_ONLY, body);
        assert_eq!(result.err(), Some(Error::GraphqlNotAllowed));
        assert!(fake.calls().is_empty());
    }
}

#[test]
fn any_body_rule_does_not_look_at_the_body() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(ok());
    let body = sample(r#"{"query":"<mutation> { a }"}"#);
    let result = policy.send(Method::Post, GRAPHQL, Some(body.as_bytes()));
    assert!(result.is_ok());
}

// Credencial

#[test]
fn credential_goes_with_the_request() {
    let (_, fake) = get(RUNS);
    assert!(fake.calls()[0].authorized);
}

#[test]
fn policy_without_credential_sends_none() {
    let (fake, policy) = setup(None);
    fake.respond(ok());
    policy.send(Method::Get, RUNS, None).unwrap();
    assert!(!fake.calls()[0].authorized);
}

// Redirecciones

#[test]
fn redirect_inside_the_policy_is_followed_with_credential() {
    for status in [301, 302, 303, 307, 308] {
        let (fake, policy) = setup(Some(TOKEN));
        fake.respond(redirect(status, INSTALLATIONS));
        fake.respond(ok());
        let result = policy.send(Method::Get, RUNS, None);
        assert_eq!(result.map(|r| r.status()), Ok(200), "{status}");
        let calls = fake.calls();
        assert_eq!(urls(&fake), [RUNS, INSTALLATIONS]);
        assert!(calls.iter().all(|call| call.authorized));
        assert!(calls.iter().all(|call| call.method == Method::Get));
    }
}

#[test]
fn relative_redirect_stays_on_the_host() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(redirect(302, "/user/installations"));
    fake.respond(ok());
    assert!(policy.send(Method::Get, RUNS, None).is_ok());
    assert_eq!(urls(&fake), [RUNS, INSTALLATIONS]);
}

#[test]
fn not_modified_is_not_a_redirect() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(Response::new(304, Vec::new(), Vec::new()));
    let result = policy.send(Method::Get, RUNS, None);
    assert_eq!(result.map(|r| r.status()), Ok(304));
    assert_eq!(fake.calls().len(), 1);
}

#[test]
fn redirect_outside_the_policy_is_not_sent() {
    for (location, want) in [
        ("https://evil.example/user/installations", Error::NotAllowed),
        ("//evil.example/user/installations", Error::InvalidUrl),
        (
            "https://api.example.test:/user/installations",
            Error::NotAllowed,
        ),
        (
            "https://ana-demo@api.example.test/user/installations",
            Error::NotAllowed,
        ),
        (
            "http://api.example.test/user/installations",
            Error::NotAllowed,
        ),
        (
            "https://api.example.test/repos/a/b/contents/x",
            Error::NotAllowed,
        ),
        (
            "https://api.example.test/repos/%2e%2e/b/actions/runs",
            Error::UnsafePath,
        ),
        ("/repos/../b/actions/runs", Error::UnsafePath),
        ("user/installations", Error::InvalidUrl),
    ] {
        let (fake, policy) = setup(Some(TOKEN));
        fake.respond(redirect(302, location));
        fake.respond(ok());
        let result = policy.send(Method::Get, RUNS, None);
        assert_eq!(result.err(), Some(want), "{location}");
        assert_eq!(urls(&fake), [RUNS], "{location}");
    }
}

#[test]
fn redirect_without_location_is_an_error() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(Response::new(302, Vec::new(), Vec::new()));
    let result = policy.send(Method::Get, RUNS, None);
    assert_eq!(result.err(), Some(Error::Redirect));
}

#[test]
fn redirect_after_post_is_an_error() {
    let (fake, policy) = setup(Some(TOKEN));
    fake.respond(redirect(307, GRAPHQL));
    fake.respond(ok());
    let result = policy.send(Method::Post, GRAPHQL, Some(b"{}"));
    assert_eq!(result.err(), Some(Error::Redirect));
    assert_eq!(fake.calls().len(), 1);
}

#[test]
fn five_redirects_are_followed() {
    let (fake, policy) = setup(Some(TOKEN));
    for _ in 0..5 {
        fake.respond(redirect(302, INSTALLATIONS));
    }
    fake.respond(ok());
    assert!(policy.send(Method::Get, RUNS, None).is_ok());
    assert_eq!(fake.calls().len(), 6);
}

#[test]
fn sixth_redirect_is_an_error() {
    let (fake, policy) = setup(Some(TOKEN));
    for _ in 0..6 {
        fake.respond(redirect(302, INSTALLATIONS));
    }
    fake.respond(ok());
    let result = policy.send(Method::Get, RUNS, None);
    assert_eq!(result.err(), Some(Error::TooManyRedirects));
    assert_eq!(fake.calls().len(), 6);
}

// El valor del secreto no aparece

#[test]
fn secret_does_not_appear_in_errors() {
    let (fake, policy) = setup(Some(TOKEN));
    // Uno por camino: rechazo antes de enviar, redirección afuera (la primera
    // llamada es válida) y sin respuesta.
    let rejected = policy.send(Method::Get, "https://evil.example/x", None);
    fake.respond(redirect(302, "https://evil.example/x"));
    let redirected = policy.send(Method::Get, RUNS, None);
    assert_eq!(urls(&fake), [RUNS]);
    let unanswered = policy.send(Method::Get, RUNS, None);
    let errors = [rejected, redirected, unanswered].map(|result| result.unwrap_err());
    assert_eq!(
        errors,
        [Error::NotAllowed, Error::NotAllowed, Error::Network]
    );
    for error in &errors {
        assert!(!format!("{error:?}").contains(TOKEN));
        assert!(!error.to_string().contains(TOKEN));
    }
}

#[test]
fn secret_does_not_appear_in_calls() {
    let (_, fake) = get(RUNS);
    let calls = fake.calls();
    assert!(calls[0].authorized);
    assert!(!format!("{calls:?}").contains(TOKEN));
}

#[test]
fn response_debug_hides_the_body() {
    let body = format!(r#"{{"access_token":"{TOKEN}"}}"#);
    let response = Response::new(200, Vec::new(), body.into_bytes());
    let debug = format!("{response:?}");
    assert!(debug.contains("200"));
    assert!(!debug.contains(TOKEN));
}
