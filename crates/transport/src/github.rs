//! Las políticas de GitHub (0012, 0014): `GithubApi` y `GithubLogin`.

use std::sync::Arc;

use crate::policy::{Body, Param, Policy, Route};
use crate::{Error, Method, Response, Secret, Sender};

const API_HOST: &str = "api.github.com";
const LOGIN_HOST: &str = "github.com";
const GRAPHQL_URL: &str = "https://api.github.com/graphql";

const PER_PAGE: Param = Param::optional("per_page");
const PAGE: Param = Param::optional("page");
const BEFORE: Param = Param::optional("before");
const AFTER: Param = Param::optional("after");
const STATE: Param = Param::optional("state");

/// Las plantillas de la V1 (`docs/fuentes/github.md` §7). Las claves del query
/// son las que usa la V1 más las de paginación de cada endpoint. Fuentes y
/// fechas en la spec del #37.
static API_ROUTES: &[Route] = &[
    Route::get("/repos/{owner}/{repo}/actions/runs").query(&[
        Param::optional("status"),
        PER_PAGE,
        PAGE,
    ]),
    Route::get("/repos/{owner}/{repo}/dependabot/alerts").query(&[STATE, PER_PAGE, BEFORE, AFTER]),
    Route::get("/repos/{owner}/{repo}/code-scanning/alerts")
        .query(&[STATE, PER_PAGE, PAGE, BEFORE, AFTER]),
    // Sin hide_secret=true, GitHub devuelve el secreto en claro (0014).
    Route::get("/repos/{owner}/{repo}/secret-scanning/alerts").query(&[
        Param::required("hide_secret", "true"),
        STATE,
        PER_PAGE,
        PAGE,
        BEFORE,
        AFTER,
    ]),
    Route::get("/user/installations").query(&[PER_PAGE, PAGE]),
    Route::get("/user/installations/{installation_id}/repositories").query(&[PER_PAGE, PAGE]),
    Route::post("/graphql").body(Body::GraphqlQuery),
];

/// El device flow (0013). Sin query: los parámetros van en el cuerpo, para que
/// el refresh token nunca quede en una URL.
static LOGIN_ROUTES: &[Route] = &[
    Route::post("/login/device/code"),
    Route::post("/login/oauth/access_token"),
];

/// La API de GitHub en `api.github.com`, con el token del usuario. La crea
/// `app` y la recibe el crate `github` (0012). Sin `Debug`, porque lleva el
/// token.
///
/// ```compile_fail
/// fn needs_debug<T: std::fmt::Debug>() {}
/// needs_debug::<transport::GithubApi>();
/// ```
pub struct GithubApi {
    policy: Policy,
}

impl GithubApi {
    /// El token es el user access token de la GitHub App (0013). Al
    /// refrescarlo, `app` crea otra `GithubApi`.
    pub fn new(sender: Arc<dyn Sender>, token: Secret) -> Self {
        Self {
            policy: Policy::new(sender, API_HOST, API_ROUTES, Some(token)),
        }
    }

    /// GET a una plantilla REST de la V1, también la URL de `rel="next"`.
    pub fn get(&self, url: &str) -> Result<Response, Error> {
        self.policy.send(Method::Get, url, None)
    }

    /// POST a `https://api.github.com/graphql`. El cuerpo es un JSON con
    /// `query` y, si hace falta, `variables`. Un documento con algo que no sea
    /// `query` (como `mutation` o `subscription`) se rechaza sin enviarlo.
    pub fn graphql(&self, body: &[u8]) -> Result<Response, Error> {
        self.policy.send(Method::Post, GRAPHQL_URL, Some(body))
    }
}

/// El login de GitHub en `github.com`: el device flow y el refresh (0013). La
/// crea `app` y la recibe el crate `auth` (0012). No lleva credencial: el
/// device flow no usa token.
pub struct GithubLogin {
    policy: Policy,
}

impl GithubLogin {
    pub fn new(sender: Arc<dyn Sender>) -> Self {
        Self {
            policy: Policy::new(sender, LOGIN_HOST, LOGIN_ROUTES, None),
        }
    }

    /// POST a `https://github.com/login/device/code` o
    /// `https://github.com/login/oauth/access_token`, sin query string. Los
    /// parámetros van en el cuerpo.
    pub fn post(&self, url: &str, body: &[u8]) -> Result<Response, Error> {
        self.policy.send(Method::Post, url, Some(body))
    }
}

#[cfg(test)]
mod tests;
