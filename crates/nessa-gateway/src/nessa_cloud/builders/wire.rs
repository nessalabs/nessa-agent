use async_trait::async_trait;
use nessa_builders::infrastructure::{PagesWire, WireAnswer, WireProblem, WireRequest};
use nessa_publish::{
    application::AccountProblem, domain::ServiceProblem, infrastructure::HttpPages,
};
use reqwest::Method;

const SERVED_UNDER: &str = "/_api/v1/";

fn not_signed_in(problem: AccountProblem) -> WireProblem {
    match problem {
        AccountProblem::Locked => WireProblem::Locked,
        AccountProblem::NotConnected => WireProblem::NotConnected,
        AccountProblem::Unavailable => WireProblem::NotSent,
    }
}

pub struct OneSignIn(Result<(HttpPages, String), WireProblem>);

impl OneSignIn {
    pub fn of(signed_in: Result<(HttpPages, String), AccountProblem>) -> Self {
        Self(signed_in.map_err(not_signed_in))
    }

    #[must_use]
    pub fn nobody() -> Self {
        Self(Err(WireProblem::NotConnected))
    }
}

#[async_trait]
impl PagesWire for OneSignIn {
    async fn account(&self) -> Option<String> {
        let (_, account) = self.0.as_ref().ok()?;
        Some(account.clone())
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
        let (service, _) = self.0.as_ref().map_err(|problem| *problem)?;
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
