//! `FakeSender`: un `Sender` sin red para los tests (0012). Existe solo con la
//! feature `fake`, que se activa como dev-dependency, y en los tests de este
//! crate.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::{Error, Method, Request, Response, Sender};

/// Una petición que recibió el fake. Sin cuerpo ni credencial: el cuerpo del
/// refresh de GitHub trae un secreto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub method: Method,
    pub url: String,
    pub authorized: bool,
}

/// Responde en orden lo que se le prepara con [`FakeSender::respond`] y
/// registra cada llamada. Sin respuesta preparada, devuelve `Error::Network`.
#[derive(Default)]
pub struct FakeSender {
    responses: Mutex<VecDeque<Response>>,
    calls: Mutex<Vec<Call>>,
}

impl FakeSender {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn respond(&self, response: Response) {
        self.responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(response);
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl crate::sender::sealed::Sealed for FakeSender {}

impl Sender for FakeSender {
    fn send(&self, request: &Request<'_>) -> Result<Response, Error> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Call {
                method: request.method(),
                url: request.url().to_owned(),
                authorized: request.is_authorized(),
            });
        self.responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .ok_or(Error::Network)
    }
}
