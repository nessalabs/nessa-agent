use crate::application::{CopyService, NewPart};
use crate::domain::{CloudProblem, Place, SignedIn};
use async_trait::async_trait;
use nessa_cloud_contract::{
    Copy, CopyPage, CopyShelf, CopyShelfPage, Refusal, Refused, RemoveCopyRequest, SaveCopyRequest,
    StartCopiesRequest, StartCopyRequest, StartedCopy, StopCopiesRequest,
};
use nessa_cloud_sealing::CONTENT_OVERHEAD;
use nessa_copies_core::files::PART_BYTES;
use nessa_telemetry::send_to;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde::{de::DeserializeOwned, Serialize};
use std::time::Duration;

const SERVICE: &str = "nessa-pages";
const MOST_ANSWER_BYTES: usize = 8 * 1024 * 1024;
const MOST_PART_BYTES: usize = PART_BYTES as usize + CONTENT_OVERHEAD;

const ANSWERS_WITHIN: Duration = Duration::from_secs(30);
const PART_IS_SENT_WITHIN: Duration = Duration::from_secs(10 * 60);

pub struct HttpCopyService {
    http: reqwest::Client,
    parts: reqwest::Client,
}

impl HttpCopyService {
    pub fn new() -> Result<Self, CloudProblem> {
        Self::answering_within(ANSWERS_WITHIN)
    }

    pub fn answering_within(answers: Duration) -> Result<Self, CloudProblem> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = || {
            reqwest::Client::builder()
                .user_agent("Nessa-Copies")
                .connect_timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
        };
        let built = |builder: reqwest::ClientBuilder| {
            builder.build().map_err(|_| CloudProblem::Unavailable)
        };
        Ok(Self {
            http: built(
                client()
                    .read_timeout(answers)
                    .timeout(Duration::from_secs(5 * 60)),
            )?,
            parts: built(client().timeout(PART_IS_SENT_WITHIN))?,
        })
    }

    fn request(
        &self,
        http: &reqwest::Client,
        signed_in: &SignedIn,
        method: Method,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<RequestBuilder, CloudProblem> {
        let refused = CloudProblem::Refused {
            code: "invalid_request",
        };
        let mut url = signed_in.base.clone();
        {
            let mut segments = url.path_segments_mut().map_err(|()| refused)?;
            segments.pop_if_empty().extend(["_api", "v1", "copies"]);
            for segment in path {
                if segment.is_empty() || segment.bytes().all(|byte| byte == b'.') {
                    return Err(refused);
                }
                segments.push(segment);
            }
        }
        for (name, value) in query {
            url.query_pairs_mut().append_pair(name, value);
        }
        Ok(http
            .request(method, url)
            .bearer_auth(signed_in.token.as_str()))
    }

    async fn get<Answer: DeserializeOwned>(
        &self,
        signed_in: &SignedIn,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<Answer, CloudProblem> {
        let request = self.request(&self.http, signed_in, Method::GET, path, query)?;
        read(&answered(request, MOST_ANSWER_BYTES).await?)
    }

    async fn post<Body: Serialize>(
        &self,
        signed_in: &SignedIn,
        path: &[&str],
        body: &Body,
    ) -> Result<Vec<u8>, CloudProblem> {
        let request = self.request(&self.http, signed_in, Method::POST, path, &[])?;
        answered(request.json(body), MOST_ANSWER_BYTES).await
    }
}

fn read<Answer: DeserializeOwned>(bytes: &[u8]) -> Result<Answer, CloudProblem> {
    serde_json::from_slice(bytes).map_err(|_| CloudProblem::Malformed)
}

async fn answered(request: RequestBuilder, most: usize) -> Result<Vec<u8>, CloudProblem> {
    let mut response = send_to(SERVICE, request)
        .await
        .map_err(|_| CloudProblem::Unavailable)?;
    let status = response.status();
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| CloudProblem::Unavailable)?
    {
        if chunk.len() > most - bytes.len() {
            return Err(CloudProblem::Malformed);
        }
        bytes.extend_from_slice(&chunk);
    }
    if status.is_success() {
        return Ok(bytes);
    }
    Err(refusal(status, &bytes))
}

fn refusal(status: StatusCode, bytes: &[u8]) -> CloudProblem {
    let Ok(Refused { error }) = serde_json::from_slice::<Refused>(bytes) else {
        return if status.is_server_error() {
            CloudProblem::Unavailable
        } else {
            CloudProblem::Malformed
        };
    };
    match error {
        Refusal::AccountKeyReplaced { .. } => CloudProblem::AccountKeyReplaced,
        Refusal::AttemptReplaced { .. } => CloudProblem::AttemptReplaced,
        Refusal::Changed { .. } => CloudProblem::Changed,
        Refusal::CopiesStopped { .. } => CloudProblem::CopiesStopped,
        Refusal::CursorExpired { .. } => CloudProblem::CursorExpired,
        Refusal::KeyReplaced { .. } => CloudProblem::KeyReplaced,
        Refusal::LimitReached { .. } => CloudProblem::LimitReached,
        Refusal::NotFound { .. } => CloudProblem::NotFound,
        Refusal::PartsMissing { .. } => CloudProblem::PartsMissing,
        Refusal::Paused { .. } => CloudProblem::Paused,
        Refusal::SignInRequired { .. } => CloudProblem::SignInRequired,
        Refusal::SlowDown {
            retry_after_seconds,
            ..
        } => CloudProblem::SlowDown {
            seconds: retry_after_seconds,
        },
        Refusal::TemporarilyUnavailable { .. } => CloudProblem::Unavailable,
        _ if status.is_server_error() => CloudProblem::Unavailable,
        Refusal::Forbidden { .. } => CloudProblem::Refused { code: "forbidden" },
        Refusal::InvalidRequest { .. } => CloudProblem::Refused {
            code: "invalid_request",
        },
        Refusal::ProofRefused { .. } => CloudProblem::Refused {
            code: "proof_refused",
        },
        Refusal::RequestReused { .. } => CloudProblem::Refused {
            code: "request_reused",
        },
        Refusal::TooLarge { .. } => CloudProblem::Refused { code: "too_large" },
        Refusal::WrongDigest { .. } => CloudProblem::Refused {
            code: "wrong_digest",
        },
        _ => CloudProblem::Refused { code: "refused" },
    }
}

fn page_query(after: Option<&str>) -> Vec<(&'static str, String)> {
    after
        .map(|after| ("after", after.to_owned()))
        .into_iter()
        .collect()
}

#[async_trait]
impl CopyService for HttpCopyService {
    async fn shelves(
        &self,
        signed_in: &SignedIn,
        after: Option<&str>,
    ) -> Result<CopyShelfPage, CloudProblem> {
        self.get(signed_in, &["shelves"], &page_query(after)).await
    }

    async fn start_copies(
        &self,
        signed_in: &SignedIn,
        request: &str,
    ) -> Result<CopyShelf, CloudProblem> {
        let body = StartCopiesRequest {
            request_id: request.to_owned(),
        };
        let path = ["shelves", &signed_in.gateway, "start"];
        read(&self.post(signed_in, &path, &body).await?)
    }

    async fn stop_copies(
        &self,
        signed_in: &SignedIn,
        run: u64,
        request: &str,
    ) -> Result<(), CloudProblem> {
        let body = StopCopiesRequest {
            request_id: request.to_owned(),
            run,
        };
        let path = ["shelves", &signed_in.gateway, "stop"];
        self.post(signed_in, &path, &body).await.map(drop)
    }

    async fn copies(
        &self,
        signed_in: &SignedIn,
        gateway: Option<&str>,
        after: Option<&str>,
    ) -> Result<CopyPage, CloudProblem> {
        let mut query = page_query(after);
        query.extend(gateway.map(|gateway| ("gateway", gateway.to_owned())));
        self.get(signed_in, &[], &query).await
    }

    async fn copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
    ) -> Result<Option<Copy>, CloudProblem> {
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
        ];
        match self.get(signed_in, &path, &[]).await {
            Ok(copy) => Ok(Some(copy)),
            Err(CloudProblem::NotFound) => Ok(None),
            Err(problem) => Err(problem),
        }
    }

    async fn start_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        run: u64,
        request: &str,
    ) -> Result<StartedCopy, CloudProblem> {
        let body = StartCopyRequest {
            request_id: request.to_owned(),
            run,
        };
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
            "start",
        ];
        read(&self.post(signed_in, &path, &body).await?)
    }

    async fn save_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        save: &SaveCopyRequest,
    ) -> Result<Copy, CloudProblem> {
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
        ];
        read(&self.post(signed_in, &path, save).await?)
    }

    async fn remove_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        revision: u64,
        request: &str,
    ) -> Result<(), CloudProblem> {
        let body = RemoveCopyRequest {
            request_id: request.to_owned(),
            revision,
        };
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
            "remove",
        ];
        self.post(signed_in, &path, &body).await.map(drop)
    }

    async fn put_part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        part: NewPart<'_>,
    ) -> Result<(), CloudProblem> {
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
            "parts",
            part.digest,
        ];
        let query = [
            ("run", part.run.to_string()),
            ("attempt", part.attempt.to_string()),
            ("keyVersion", part.key_version.to_string()),
        ];
        let request = self
            .request(&self.parts, signed_in, Method::PUT, &path, &query)?
            .header("content-type", "application/octet-stream")
            .body(part.sealed.to_vec());
        answered(request, MOST_ANSWER_BYTES).await.map(drop)
    }

    async fn part(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        digest: &str,
    ) -> Result<Vec<u8>, CloudProblem> {
        let path = [
            place.owner.as_str(),
            place.gateway.as_str(),
            place.artifact.as_str(),
            "parts",
            digest,
        ];
        let request = self.request(&self.http, signed_in, Method::GET, &path, &[])?;
        answered(request, MOST_PART_BYTES).await
    }
}
