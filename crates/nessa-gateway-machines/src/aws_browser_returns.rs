use async_trait::async_trait;
use nessa_aws_setup::application::{BrowserReturn, BrowserReturns, Visit};
use tokio::sync::oneshot;

use crate::workspaces::application::{CallbackPage, PendingCallback, SignInCallbacks};
use crate::workspaces::infrastructure::{LoopbackCallbacks, AWS};

pub struct AwsBrowserReturns;

struct AwsReturn(Box<dyn PendingCallback>);

#[async_trait]
impl BrowserReturns for AwsBrowserReturns {
    async fn open(&self) -> std::io::Result<Box<dyn BrowserReturn>> {
        let pending = LoopbackCallbacks(AWS).open().await?;
        Ok(Box::new(AwsReturn(pending)))
    }
}

#[async_trait]
impl BrowserReturn for AwsReturn {
    fn redirect_uri(&self) -> String {
        self.0.redirect_uri()
    }

    async fn arrived(&mut self) -> Option<Visit> {
        let (query, page) = self.0.arrived().await?;
        let (signed_in, told) = oneshot::channel();
        nessa_telemetry::spawn(async move {
            let _ = page.send(match told.await {
                Ok(true) => CallbackPage::Connected,
                Ok(false) | Err(_) => CallbackPage::Failed,
            });
        });
        Some(Visit {
            state: query.state,
            code: query.code,
            error: query.error,
            signed_in,
        })
    }
}
