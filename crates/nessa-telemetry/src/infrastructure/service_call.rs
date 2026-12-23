//! An HTTP call to a service, made in the run it belongs to.
use crate::{application::OutsideCall, domain::RUN_HEADER};
use reqwest::{Error, RequestBuilder, Response, Result, Upgraded};
use std::ops::Deref;

/// Send `request` to `service` with the id of the run it is made in. No
/// answer, half an answer and an answer that is the service's own fault are
/// told as failures of that run; what the caller gets is unchanged.
///
/// # Errors
/// Those of [`RequestBuilder::send`].
pub async fn send_to(service: &'static str, request: RequestBuilder) -> Result<ServiceAnswer> {
    let (client, request) = request.build_split();
    let request = request?;
    let path: Vec<&str> = request
        .url()
        .path_segments()
        .into_iter()
        .flatten()
        .skip_while(|part| matches!(*part, "" | "_api" | "v1"))
        .collect();
    let call = OutsideCall::begin(service, request.method().as_str(), &path);
    let request = RequestBuilder::from_parts(client, request).header(RUN_HEADER, call.run_id());
    match request.send().await {
        Ok(response) => {
            call.answered(response.status().as_u16());
            Ok(ServiceAnswer { response, call })
        }
        Err(error) => {
            call.failed(problem(&error, "no_answer"));
            Err(error)
        }
    }
}

fn problem(error: &Error, otherwise: &'static str) -> &'static str {
    if error.is_timeout() {
        "too_slow"
    } else if error.is_connect() {
        "not_reached"
    } else {
        otherwise
    }
}

/// What the service answered.
#[derive(Debug)]
pub struct ServiceAnswer {
    response: Response,
    call: OutsideCall,
}

impl ServiceAnswer {
    /// The next part of the body ([`Response::chunk`]).
    ///
    /// # Errors
    /// The rest of the answer never came, which is told as a failure.
    pub async fn chunk(&mut self) -> Result<Option<impl Deref<Target = [u8]>>> {
        self.call.waits(true);
        let part = self.response.chunk().await;
        self.call.waits(false);
        part.inspect_err(|error| self.call.failed(problem(error, "cut_off")))
    }

    /// The connection itself, after the service agreed to another protocol
    /// ([`Response::upgrade`]).
    ///
    /// # Errors
    /// The connection didn't become usable, which is told as a failure.
    pub async fn upgrade(self) -> Result<Upgraded> {
        let Self { response, call } = self;
        let upgraded = response.upgrade().await;
        upgraded.inspect_err(|error| call.failed(problem(error, "cut_off")))
    }
}

impl Deref for ServiceAnswer {
    type Target = Response;
    fn deref(&self) -> &Response {
        &self.response
    }
}

#[cfg(test)]
#[path = "service_call_tests.rs"]
mod tests;
