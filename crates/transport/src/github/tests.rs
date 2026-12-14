//! Tests de las políticas de GitHub (0012, 0014) sobre `FakeSender`. Owner
//! `ana-demo`, repo `bandeja` y un token inventado.

use std::sync::Arc;

use super::{API_HOST, API_ROUTES, GithubApi, GithubLogin, LOGIN_HOST, LOGIN_ROUTES};
use crate::policy::Policy;
use crate::test_support::sample;
use crate::{Error, FakeSender, Method, Response, Secret};

const TOKEN: &str = "valor-inventado-gh";
const REPO: &str = "https://api.github.com/repos/ana-demo/bandeja";
const GRAPHQL: &str = "https://api.github.com/graphql";
const DEVICE_CODE: &str = "https://github.com/login/device/code";
const ACCESS_TOKEN: &str = "https://github.com/login/oauth/access_token";
const QUERY: &[u8] = br#"{"query":"query { viewer { login } }"}"#;
const FORM: &[u8] = b"client_id=Iv1-inventado&device_code=codigo-inventado";

fn ok() -> Response {
    Response::new(200, Vec::new(), b"{}".to_vec())
}

fn api() -> (Arc<FakeSender>, GithubApi) {
    let fake = Arc::new(FakeSender::new());
    let api = GithubApi::new(fake.clone(), Secret::new(TOKEN.to_owned()));
    (fake, api)
}

fn login() -> (Arc<FakeSender>, GithubLogin) {
    let fake = Arc::new(FakeSender::new());
    let login = GithubLogin::new(fake.clone());
    (fake, login)
}

fn api_get(url: &str) -> (Result<Response, Error>, Arc<FakeSender>) {
    let (fake, api) = api();
    fake.respond(ok());
    (api.get(url), fake)
}

fn assert_get_rejected(url: &str, want: Error) {
    let (result, fake) = api_get(url);
    assert_eq!(result.err(), Some(want), "{url}");
    assert!(fake.calls().is_empty(), "se envió {url}");
}

fn assert_get_passes(url: &str) {
    let (result, fake) = api_get(url);
    assert!(result.is_ok(), "{url}");
    let calls = fake.calls();
    assert_eq!(calls.len(), 1, "{url}");
    assert_eq!(calls[0].url, url);
    assert_eq!(calls[0].method, Method::Get);
    assert!(calls[0].authorized, "{url}");
}

/// La URL de `rel="next"` de una cabecera `Link`, como la leería `github`.
fn next_link(header: &str) -> &str {
    let part = header
        .split(',')
        .find(|part| part.contains("rel=\"next\""))
        .unwrap_or_default();
    let start = part.find('<').map_or(0, |i| i + 1);
    let end = part.find('>').unwrap_or(start);
    &part[start..end]
}

// GithubApi: GET a sus plantillas

#[test]
fn api_templates_pass_with_their_query() {
    for url in [
        format!("{REPO}/actions/runs"),
        format!("{REPO}/actions/runs?status=failure&per_page=50"),
        format!("{REPO}/actions/runs?status=failure&per_page=50&page=2"),
        format!("{REPO}/dependabot/alerts?state=open&per_page=100"),
        format!("{REPO}/dependabot/alerts?state=open&per_page=100&after=abc%3D"),
        format!("{REPO}/dependabot/alerts?before=&state=open"),
        format!("{REPO}/code-scanning/alerts?state=open&per_page=100&page=2"),
        format!("{REPO}/code-scanning/alerts?state=open&after=abc%3D"),
        format!("{REPO}/secret-scanning/alerts?hide_secret=true"),
        format!("{REPO}/secret-scanning/alerts?state=open&hide_secret=true&per_page=100&page=2"),
        "https://api.github.com/user/installations".to_owned(),
        "https://api.github.com/user/installations?per_page=100&page=2".to_owned(),
        "https://api.github.com/user/installations/12345/repositories?per_page=100".to_owned(),
        "https://api.github.com/repos/Ana-Demo/bandeja.web_2/actions/runs".to_owned(),
    ] {
        assert_get_passes(&url);
    }
}

#[test]
fn api_get_outside_the_templates_is_rejected() {
    for path in [
        "/repos/ana-demo/bandeja/contents/x",
        "/repos/ana-demo/bandeja",
        "/repos/ana-demo/bandeja/issues",
        "/repos/ana-demo/bandeja/actions/runs/1",
        "/repos/ana-demo/bandeja/actions/runs/1/jobs",
        "/repos/ana-demo/bandeja/dependabot/alerts/1",
        "/repos/ana-demo/bandeja/secret-scanning/alerts/1",
        "/repos/ana-demo/bandeja/secret-scanning/alerts/1/locations",
        "/user/installations/12345/access_tokens",
        "/app/installations/12345/access_tokens",
        "/user/orgs",
        "/rate_limit",
        "/graphql",
        "/user",
    ] {
        assert_get_rejected(&format!("https://api.github.com{path}"), Error::NotAllowed);
    }
}

#[test]
fn api_rejects_keys_outside_each_template() {
    for url in [
        format!("{REPO}/actions/runs?branch=main"),
        format!("{REPO}/actions/runs?status=failure&status=success"),
        format!("{REPO}/dependabot/alerts?page=2"),
        format!("{REPO}/dependabot/alerts?severity=high"),
        format!("{REPO}/code-scanning/alerts?ref=main"),
        format!("{REPO}/secret-scanning/alerts?hide_secret=true&sort=created"),
        "https://api.github.com/user/installations?state=open".to_owned(),
        format!("{REPO}/actions/runs?per%5Fpage=50"),
    ] {
        assert_get_rejected(&url, Error::NotAllowed);
    }
}

#[test]
fn api_rejects_other_hosts() {
    for url in [
        "https://github.com/repos/ana-demo/bandeja/actions/runs",
        "https://uploads.github.com/repos/ana-demo/bandeja/actions/runs",
        "https://api.github.com.evil.test/repos/ana-demo/bandeja/actions/runs",
        "http://api.github.com/repos/ana-demo/bandeja/actions/runs",
    ] {
        assert_get_rejected(url, Error::NotAllowed);
    }
}

// GithubApi: POST solo a /graphql, sin mutation ni subscription

#[test]
fn api_graphql_query_passes_with_the_token() {
    let (fake, api) = api();
    fake.respond(ok());
    assert!(api.graphql(QUERY).is_ok());
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url, GRAPHQL);
    assert_eq!(calls[0].method, Method::Post);
    assert!(calls[0].authorized);
}

#[test]
fn api_graphql_mutation_and_subscription_are_rejected() {
    for body in [
        r#"{"query":"<mutation> { addStar(input: {}) { clientMutationId } }"}"#,
        r#"{"query":"subscription { a }"}"#,
        r#"{"query":"query { viewer { login } }\nmutation { a }"}"#,
        r##"{"query":"# x\nmutation { a }"}"##,
        r#"{"query":"<u>006dutation { a }"}"#,
        r#"{"query":"query { a }","query":"<mutation> { a }"}"#,
        "",
    ] {
        let body = sample(body);
        let (fake, api) = api();
        fake.respond(ok());
        let result = api.graphql(body.as_bytes());
        assert_eq!(result.err(), Some(Error::GraphqlNotAllowed), "{body}");
        assert!(fake.calls().is_empty());
    }
}

#[test]
fn api_does_not_post_outside_graphql() {
    let fake = Arc::new(FakeSender::new());
    let policy = Policy::new(fake.clone(), API_HOST, API_ROUTES, None);
    for url in [
        format!("{REPO}/actions/runs"),
        format!("{REPO}/dependabot/alerts"),
        format!("{REPO}/secret-scanning/alerts?hide_secret=true"),
        format!("{REPO}/issues"),
        format!("{GRAPHQL}/"),
        format!("{GRAPHQL}?query=x"),
        "https://api.github.com/user/installations".to_owned(),
        "https://api.github.com/user/installations/12345/access_tokens".to_owned(),
        "https://api.github.com/login/oauth/access_token".to_owned(),
    ] {
        let result = policy.send(Method::Post, &url, Some(QUERY));
        assert_eq!(result.err(), Some(Error::NotAllowed), "{url}");
    }
    assert!(fake.calls().is_empty());
}

// Secret scanning: hide_secret=true obligatorio (0014)

#[test]
fn secret_scanning_without_hide_secret_true_is_rejected() {
    for query in [
        "",
        "?state=open",
        "?after=abc%3D",
        "?hide_secret=false",
        "?hide_secret=",
        "?hide_secret",
        "?hide_secret=1",
        "?hide_secret=TRUE",
        "?hide_secret=%74rue",
        "?hide_secret=true&hide_secret=false",
        "?hide_secret=true&hide_secret=true",
        "?hide_secret=true&hide%5Fsecret=false",
        "?hide%5Fsecret=true",
        "?hide%5fsecret=true",
    ] {
        assert_get_rejected(
            &format!("{REPO}/secret-scanning/alerts{query}"),
            Error::NotAllowed,
        );
    }
}

#[test]
fn secret_scanning_with_hide_secret_true_passes() {
    for query in [
        "?hide_secret=true",
        "?hide_secret=true&after=abc%3D",
        "?after=abc%3D&hide_secret=true",
        "?state=open&per_page=100&hide_secret=true&before=",
    ] {
        assert_get_passes(&format!("{REPO}/secret-scanning/alerts{query}"));
    }
}

#[test]
fn next_link_without_hide_secret_is_rejected() {
    let header = format!(
        "<{REPO}/secret-scanning/alerts?state=open&per_page=100&before=xyz%3D>; rel=\"prev\", \
         <{REPO}/secret-scanning/alerts?state=open&per_page=100&after=abc%3D>; rel=\"next\""
    );
    let next = next_link(&header);
    assert!(next.ends_with("after=abc%3D"), "{next}");
    assert_get_rejected(next, Error::NotAllowed);
}

#[test]
fn next_link_with_hide_secret_passes() {
    let header = format!(
        "<{REPO}/secret-scanning/alerts?state=open&hide_secret=true&per_page=100&after=abc%3D>; \
         rel=\"next\""
    );
    assert_get_passes(next_link(&header));
}

#[test]
fn redirect_without_hide_secret_is_not_followed() {
    let (fake, api) = api();
    let first = format!("{REPO}/secret-scanning/alerts?hide_secret=true");
    fake.respond(Response::new(
        301,
        vec![(
            "Location".to_owned(),
            "/repos/ana-demo/bandeja-nueva/secret-scanning/alerts".to_owned(),
        )],
        Vec::new(),
    ));
    fake.respond(ok());
    let result = api.get(&first);
    assert_eq!(result.err(), Some(Error::NotAllowed));
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url, first);
}

// GithubLogin: POST solo al device flow, sin credencial

#[test]
fn login_posts_to_the_device_flow_without_credential() {
    for url in [DEVICE_CODE, ACCESS_TOKEN] {
        let (fake, login) = login();
        fake.respond(ok());
        assert!(login.post(url, FORM).is_ok(), "{url}");
        let calls = fake.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].url, url);
        assert_eq!(calls[0].method, Method::Post);
        assert!(!calls[0].authorized, "{url}");
    }
}

#[test]
fn login_does_not_reach_api_github_com() {
    for path in [
        "/login/device/code",
        "/login/oauth/access_token",
        "/graphql",
        "/user/installations",
    ] {
        let (fake, login) = login();
        fake.respond(ok());
        let result = login.post(&format!("https://api.github.com{path}"), FORM);
        assert_eq!(result.err(), Some(Error::NotAllowed), "{path}");
        assert!(fake.calls().is_empty());
    }
}

#[test]
fn login_rejects_other_paths_hosts_and_query() {
    for url in [
        "https://github.com/login/oauth/authorize",
        "https://github.com/login/device",
        "https://github.com/login/device/code/",
        "https://github.com/settings/applications",
        "https://github.com/login/device/code?client_id=Iv1-inventado",
        "https://github.com/login/oauth/access_token?refresh_token=valor-inventado",
        "https://www.github.com/login/device/code",
        "https://gist.github.com/login/device/code",
        "http://github.com/login/device/code",
    ] {
        let (fake, login) = login();
        fake.respond(ok());
        let result = login.post(url, FORM);
        assert_eq!(result.err(), Some(Error::NotAllowed), "{url}");
        assert!(fake.calls().is_empty());
    }
}

#[test]
fn login_has_no_get() {
    let fake = Arc::new(FakeSender::new());
    let policy = Policy::new(fake.clone(), LOGIN_HOST, LOGIN_ROUTES, None);
    for url in [DEVICE_CODE, ACCESS_TOKEN] {
        let result = policy.send(Method::Get, url, None);
        assert_eq!(result.err(), Some(Error::NotAllowed), "{url}");
    }
    assert!(fake.calls().is_empty());
}

#[test]
fn login_redirect_is_an_error_and_sends_no_credential() {
    let (fake, login) = login();
    fake.respond(Response::new(
        302,
        vec![("Location".to_owned(), ACCESS_TOKEN.to_owned())],
        Vec::new(),
    ));
    fake.respond(ok());
    let result = login.post(DEVICE_CODE, FORM);
    assert_eq!(result.err(), Some(Error::Redirect));
    let calls = fake.calls();
    assert_eq!(calls.len(), 1);
    assert!(!calls[0].authorized);
}
