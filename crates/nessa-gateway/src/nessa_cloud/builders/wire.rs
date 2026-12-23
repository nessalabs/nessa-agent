use std::sync::Arc;

use async_trait::async_trait;
use nessa_builders::infrastructure::{PagesWire, WireAnswer, WireProblem, WireRequest};
use nessa_publish::{application::AccountProblem, domain::ServiceProblem};
use reqwest::Method;

use crate::nessa_cloud::publish::SignedInAccounts;

const SERVED_UNDER: &str = "/_api/v1/";

pub struct SignedInWire {
    accounts: Arc<SignedInAccounts>,
}

impl SignedInWire {
    pub fn new(accounts: Arc<SignedInAccounts>) -> Self {
        Self { accounts }
    }
}

fn not_signed_in(problem: AccountProblem) -> WireProblem {
    match problem {
        AccountProblem::Locked => WireProblem::Locked,
        AccountProblem::NotConnected => WireProblem::NotConnected,
        AccountProblem::Unavailable => WireProblem::NotSent,
    }
}

#[async_trait]
impl PagesWire for SignedInWire {
    async fn account(&self) -> Option<String> {
        let (_, account) = self.accounts.service().await.ok()?;
        Some(account.id)
    }

    async fn send(&self, request: WireRequest) -> Result<WireAnswer, WireProblem> {
        let method =
            Method::from_bytes(request.method.as_bytes()).map_err(|_| WireProblem::NotSent)?;
        let path: Vec<&str> = request
            .path
            .strip_prefix(SERVED_UNDER)
            .ok_or(WireProblem::NotSent)?
            .split('/')
            .collect();
        let most_bytes = usize::try_from(request.most_bytes).map_err(|_| WireProblem::NotSent)?;
        let (service, _) = self.accounts.service().await.map_err(not_signed_in)?;
        match service
            .send(method, &path, &request.query, request.json, most_bytes)
            .await
        {
            Ok(answer) => Ok(WireAnswer {
                status: answer.status,
                body: answer.body,
            }),
            Err(ServiceProblem::NotSent) => Err(WireProblem::NotSent),
            Err(ServiceProblem::Lost | ServiceProblem::Refused(_)) => Err(WireProblem::NoAnswer),
        }
    }
}
