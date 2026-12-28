use nessa_gateway_endpoint::{application::EndpointDiscovery, domain::GatewayEndpoint};
use std::{io, path::PathBuf, sync::Mutex};

type Refusal = (io::ErrorKind, String);

pub(super) struct ReportedEndpointDiscovery<D> {
    directory: PathBuf,
    discovery: D,
    refused: Mutex<Option<Refusal>>,
}

impl<D> ReportedEndpointDiscovery<D> {
    pub(super) fn new(directory: PathBuf, discovery: D) -> Self {
        Self {
            directory,
            discovery,
            refused: Mutex::new(None),
        }
    }

    fn newly_refused(&self, refusal: Option<Refusal>) -> bool {
        let mut last = self
            .refused
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let new = refusal.is_some() && *last != refusal;
        *last = refusal;
        new
    }
}

impl<D: EndpointDiscovery> EndpointDiscovery for ReportedEndpointDiscovery<D> {
    fn discover(&self) -> io::Result<Option<GatewayEndpoint>> {
        let found = self.discovery.discover();
        let refusal = found
            .as_ref()
            .err()
            .map(|error| (error.kind(), error.to_string()));
        if self.newly_refused(refusal) {
            if let Err(error) = &found {
                tracing::warn!(
                    target: "nessa.launch",
                    directory = %self.directory.display(),
                    kind = ?error.kind(),
                    cause = %error,
                    "published gateway endpoint refused"
                );
            }
        }
        found
    }
}

#[cfg(test)]
#[path = "../../../tests/gateway_endpoint/reported.rs"]
mod tests;
