use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_contract::{AccountUsage, Refusal, Refused, READ_USAGE};
use nessa_telemetry::send_to;
use url::Url;

use crate::nessa_cloud::domain::AccountToken;
use crate::nessa_cloud::infrastructure::{bounded_body, service_client, SERVICE_ANSWERS_WITHIN};
use crate::nessa_cloud::usage::{UsageRefusal, UsageService};

const MAX_ANSWER_BYTES: usize = 16 * 1024;

pub struct HttpUsageService {
    http: reqwest::Client,
    url: Url,
}

impl HttpUsageService {
    pub fn new(web_url: &Url) -> Result<Self, UsageRefusal> {
        Self::answering_within(web_url, SERVICE_ANSWERS_WITHIN)
    }

    pub(crate) fn answering_within(web_url: &Url, within: Duration) -> Result<Self, UsageRefusal> {
        let http =
            service_client("Nessa-Usage-Client", within).map_err(|_| UsageRefusal::Unavailable)?;
        let url = web_url
            .join(READ_USAGE.path.trim_start_matches('/'))
            .map_err(|_| UsageRefusal::Unavailable)?;
        Ok(Self { http, url })
    }
}

#[async_trait]
impl UsageService for HttpUsageService {
    async fn usage(&self, token: &AccountToken) -> Result<AccountUsage, UsageRefusal> {
        let request = self.http.get(self.url.clone()).bearer_auth(token.as_str());
        let response = send_to("nessa-cloud", request)
            .await
            .map_err(|_| UsageRefusal::Unavailable)?;
        let read = response.status() == reqwest::StatusCode::OK;
        let body = bounded_body(response, MAX_ANSWER_BYTES)
            .await
            .map_err(|_| UsageRefusal::Unavailable)?;
        if read {
            return serde_json::from_slice(&body).map_err(|_| UsageRefusal::Unavailable);
        }
        Err(match serde_json::from_slice(&body) {
            Ok(Refused {
                error: Refusal::SignInRequired { .. },
            }) => UsageRefusal::NotConnected,
            _ => UsageRefusal::Unavailable,
        })
    }
}
