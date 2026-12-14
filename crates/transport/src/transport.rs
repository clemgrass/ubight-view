//! `Transport`: el `Sender` real, sobre ureq. Sus tests miran solo la config:
//! no hay tests contra la red. El envío lo cubren los tests de política sobre
//! `FakeSender` y el smoke del dueño.

use std::time::Duration;

use ureq::Agent;

use crate::{Error, Method, Request, Response, Sender};

const USER_AGENT: &str = "ubight-view";
const TIMEOUT: Duration = Duration::from_secs(30);

/// Solo `app` lo crea, y entrega a cada crate su política (0012).
pub struct Transport {
    agent: Agent,
}

impl Transport {
    /// HTTPS solamente, sin proxy (ureq lo toma del entorno si no se apaga),
    /// sin seguir redirecciones (las sigue la política) y con los 4xx y 5xx
    /// como respuestas, no como errores.
    pub fn new() -> Self {
        let agent = Agent::config_builder()
            .https_only(true)
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .timeout_global(Some(TIMEOUT))
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Default for Transport {
    fn default() -> Self {
        Self::new()
    }
}

impl crate::sender::sealed::Sealed for Transport {}

impl Sender for Transport {
    fn send(&self, request: &Request<'_>) -> Result<Response, Error> {
        let bearer = request
            .bearer()
            .map(|secret| format!("Bearer {}", secret.expose_secret()));
        let result = match request.method() {
            Method::Get => {
                let mut builder = self.agent.get(request.url());
                if let Some(value) = &bearer {
                    builder = builder.header("Authorization", value);
                }
                builder.call()
            }
            Method::Post => {
                let mut builder = self.agent.post(request.url());
                if let Some(value) = &bearer {
                    builder = builder.header("Authorization", value);
                }
                builder.send(request.body().unwrap_or_default())
            }
        };
        // El error de ureq no se muestra: puede traer la URL.
        let mut response = result.map_err(|_| Error::Network)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                let value = value.to_str().ok()?;
                Some((name.as_str().to_owned(), value.to_owned()))
            })
            .collect();
        let body = response.body_mut().read_to_vec().map_err(|_| Error::Body)?;
        Ok(Response::new(status, headers, body))
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::Transport;

    /// El nombre completo del test de abajo, para correrlo solo en otro
    /// proceso.
    const NO_PROXY_TEST: &str = "transport::tests::agent_has_no_proxy";

    #[test]
    fn agent_has_no_proxy() {
        assert!(Transport::new().agent.config().proxy().is_none());
    }

    /// ureq toma el proxy del entorno. Este test corre el de arriba en otro
    /// proceso, con proxies en el entorno. No usa la red: solo mira la config.
    #[test]
    fn proxy_from_the_environment_is_ignored() {
        let proxy = "http://proxy.example.test:3128";
        let output = Command::new(std::env::current_exe().unwrap())
            .args([NO_PROXY_TEST, "--exact"])
            .env("ALL_PROXY", proxy)
            .env("HTTPS_PROXY", proxy)
            .env("HTTP_PROXY", proxy)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(stdout.contains("1 passed"), "{stdout}");
    }
}
