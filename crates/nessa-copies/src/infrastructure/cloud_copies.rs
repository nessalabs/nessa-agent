use crate::application::{CopyService, NewPart, SignedIn};
use crate::domain::{CloudProblem, Place};
use async_trait::async_trait;
use nessa_cloud_client::{CallError, CallProblem, CloudRequest, Method, RequestProblem, Target};
use nessa_cloud_contract::{
    Copy, CopyPage, CopyShelf, CopyShelfPage, Refusal, RemoveCopyRequest, SaveCopyRequest,
    StartCopiesRequest, StartCopyRequest, StartedCopy, StopCopiesRequest,
};
use nessa_cloud_sealing::CONTENT_OVERHEAD;
use nessa_copies_core::files::PART_BYTES;
use serde::{de::DeserializeOwned, Serialize};

const MOST_ANSWER_BYTES: usize = 8 * 1024 * 1024;
const MOST_PART_BYTES: usize = PART_BYTES as usize + CONTENT_OVERHEAD;

pub struct CloudCopies;

fn target(path: &[&str], query: &[(&str, String)]) -> Result<Target, CloudProblem> {
    let whole: Vec<&str> = [&["copies"], path].concat();
    let query: Vec<_> = query
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    Target::with_query(&whole, &query).map_err(cannot_be_sent)
}

fn cannot_be_sent(_: RequestProblem) -> CloudProblem {
    CloudProblem::Refused {
        code: "invalid_request",
    }
}

async fn answered(signed_in: &SignedIn, request: &CloudRequest) -> Result<Vec<u8>, CloudProblem> {
    signed_in.calls.send(request).await.map_err(problem)
}

async fn get<Answer: DeserializeOwned>(
    signed_in: &SignedIn,
    path: &[&str],
    query: &[(&str, String)],
) -> Result<Answer, CloudProblem> {
    let request = CloudRequest::get(target(path, query)?).answered_by_at_most(MOST_ANSWER_BYTES);
    read(&answered(signed_in, &request).await?)
}

async fn post<Body: Serialize>(
    signed_in: &SignedIn,
    path: &[&str],
    body: &Body,
) -> Result<Vec<u8>, CloudProblem> {
    let request = CloudRequest::json(Method::Post, target(path, &[])?, body)
        .map_err(cannot_be_sent)?
        .answered_by_at_most(MOST_ANSWER_BYTES);
    answered(signed_in, &request).await
}

fn read<Answer: DeserializeOwned>(bytes: &[u8]) -> Result<Answer, CloudProblem> {
    serde_json::from_slice(bytes).map_err(|_| CloudProblem::Malformed)
}

fn problem(error: CallError) -> CloudProblem {
    match error.into_problem() {
        CallProblem::Refused(refused) => refusal(&refused),
        CallProblem::RefusedWithUnknownCode(_) => CloudProblem::Refused { code: "refused" },
        CallProblem::SignInRequired | CallProblem::SignInEnded => CloudProblem::SignInRequired,
        CallProblem::SlowDown { retry_after } => CloudProblem::SlowDown {
            seconds: u32::try_from(retry_after.as_millis().div_ceil(1_000)).unwrap_or(u32::MAX),
        },
        CallProblem::AnswerNotUnderstood | CallProblem::AnswerTooLarge => CloudProblem::Malformed,
        CallProblem::CannotBeSent => CloudProblem::Refused {
            code: "invalid_request",
        },
        _ => CloudProblem::Unavailable,
    }
}

fn refusal(refusal: &Refusal) -> CloudProblem {
    match refusal {
        Refusal::AccountKeyReplaced { .. } => CloudProblem::AccountKeyReplaced,
        Refusal::AttemptReplaced { .. } => CloudProblem::AttemptReplaced,
        Refusal::Changed { .. } => CloudProblem::Changed,
        Refusal::CopiesStopped { .. } => CloudProblem::CopiesStopped,
        Refusal::CursorExpired { .. } => CloudProblem::CursorExpired,
        Refusal::KeyReplaced { .. } => CloudProblem::KeyReplaced,
        Refusal::LimitReached { .. } | Refusal::OverLimit { .. } => CloudProblem::LimitReached,
        Refusal::NotFound { .. } => CloudProblem::NotFound,
        Refusal::PartsMissing { .. } => CloudProblem::PartsMissing,
        Refusal::Paused { .. } | Refusal::FeaturePaused { .. } => CloudProblem::Paused,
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
impl CopyService for CloudCopies {
    async fn shelves(
        &self,
        signed_in: &SignedIn,
        after: Option<&str>,
    ) -> Result<CopyShelfPage, CloudProblem> {
        get(signed_in, &["shelves"], &page_query(after)).await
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
        read(&post(signed_in, &path, &body).await?)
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
        post(signed_in, &path, &body).await.map(drop)
    }

    async fn copies(
        &self,
        signed_in: &SignedIn,
        gateway: Option<&str>,
        after: Option<&str>,
    ) -> Result<CopyPage, CloudProblem> {
        let mut query = page_query(after);
        query.extend(gateway.map(|gateway| ("gateway", gateway.to_owned())));
        get(signed_in, &[], &query).await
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
        match get(signed_in, &path, &[]).await {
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
        read(&post(signed_in, &path, &body).await?)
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
        read(&post(signed_in, &path, save).await?)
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
        post(signed_in, &path, &body).await.map(drop)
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
        let target = target(&path, &query)?;
        let request = CloudRequest::put_bytes(target, part.sealed.to_vec());
        answered(signed_in, &request).await.map(drop)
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
        let request = CloudRequest::get(target(&path, &[])?).answered_by_at_most(MOST_PART_BYTES);
        answered(signed_in, &request).await
    }
}
