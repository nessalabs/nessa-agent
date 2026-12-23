use std::{fmt, time::Duration};

use bytes::Bytes;
use nessa_cloud_contract::Route;
use nessa_cloud_sealing::{Entropy, SealingProblem};
use sha2::{Digest, Sha256};
use url::{Position, Url};

use super::ServiceAddress;

pub(crate) const MOST_ANSWER_BYTES: usize = 4 * 1024 * 1024;
const ANSWERS_WITHIN: Duration = Duration::from_secs(20);
const SLOWEST_BYTES_A_SECOND: usize = 32 * 1024;
const SERVED_UNDER: &str = "/_api/v1/";
const MOST_TARGET_LETTERS: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestProblem {
    UnusablePart,
    TooLong,
    NotJson,
}

impl fmt::Display for RequestProblem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::UnusablePart => {
                "a part of the path is empty, only dots or has a control character"
            }
            Self::TooLong => "the path and query are too long",
            Self::NotJson => "the body can't be written as JSON",
        })
    }
}

impl std::error::Error for RequestProblem {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target(String);

impl Target {
    pub fn of(path: &[&str]) -> Result<Self, RequestProblem> {
        Self::with_query(path, &[])
    }

    pub fn of_route(
        route: Route,
        values: &[(&str, &str)],
        query: &[(&str, &str)],
    ) -> Result<Self, RequestProblem> {
        let named = route.path.strip_prefix(SERVED_UNDER);
        let parts = named.ok_or(RequestProblem::UnusablePart)?.split('/');
        let filled: Option<Vec<&str>> = parts
            .map(|part| {
                let name = part.strip_prefix('{').and_then(|it| it.strip_suffix('}'));
                let Some(name) = name else {
                    return Some(part);
                };
                let value = values.iter().find(|(known, _)| *known == name);
                value.map(|(_, value)| *value)
            })
            .collect();
        Self::with_query(&filled.ok_or(RequestProblem::UnusablePart)?, query)
    }

    pub fn with_query(path: &[&str], query: &[(&str, &str)]) -> Result<Self, RequestProblem> {
        let mut url = Url::parse("https://target.invalid/_api/v1").expect("a fixed address");
        {
            let mut parts = url.path_segments_mut().expect("https has a path");
            for part in path {
                if part.bytes().all(|byte| byte == b'.') || part.contains(char::is_control) {
                    return Err(RequestProblem::UnusablePart);
                }
                parts.push(part);
            }
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let text = &url[Position::BeforePath..Position::AfterQuery];
        if text.len() > MOST_TARGET_LETTERS {
            return Err(RequestProblem::TooLong);
        }
        Ok(Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn at(&self, address: &ServiceAddress) -> Option<Url> {
        let url = address.base().join(&self.0).ok()?;
        (&url[Position::BeforePath..] == self.as_str()).then_some(url)
    }
}

#[derive(Clone)]
pub struct CloudRequest {
    method: Method,
    target: Target,
    body: Bytes,
    content_type: Option<&'static str>,
    body_hash: [u8; 32],
    most_answer_bytes: usize,
}

impl CloudRequest {
    fn new(
        method: Method,
        target: Target,
        body: Bytes,
        content_type: Option<&'static str>,
    ) -> Self {
        Self {
            method,
            target,
            body_hash: Sha256::digest(&body).into(),
            body,
            content_type,
            most_answer_bytes: MOST_ANSWER_BYTES,
        }
    }

    pub fn without_body(method: Method, target: Target) -> Self {
        Self::new(method, target, Bytes::new(), None)
    }

    pub fn get(target: Target) -> Self {
        Self::without_body(Method::Get, target)
    }

    pub fn delete(target: Target) -> Self {
        Self::without_body(Method::Delete, target)
    }

    pub(crate) fn json_bytes(method: Method, target: Target, bytes: Vec<u8>) -> Self {
        Self::new(method, target, bytes.into(), Some("application/json"))
    }

    pub fn put_bytes(target: Target, bytes: impl Into<Bytes>) -> Self {
        Self::new(
            Method::Put,
            target,
            bytes.into(),
            Some("application/octet-stream"),
        )
    }

    #[must_use]
    pub fn answered_by_at_most(self, bytes: usize) -> Self {
        Self {
            most_answer_bytes: bytes,
            ..self
        }
    }

    pub fn method(&self) -> Method {
        self.method
    }

    pub fn target(&self) -> &Target {
        &self.target
    }

    pub fn body(&self) -> &Bytes {
        &self.body
    }

    pub(crate) fn content_type(&self) -> Option<&'static str> {
        self.content_type
    }

    pub(crate) fn body_hash(&self) -> &[u8; 32] {
        &self.body_hash
    }

    pub(crate) fn most_answer_bytes(&self) -> usize {
        self.most_answer_bytes
    }

    pub(crate) fn answers_within(&self) -> Duration {
        ANSWERS_WITHIN + self.leaves_within()
    }

    pub(crate) fn arrives_within(&self) -> Duration {
        self.answers_within() + on_a_slow_line(self.most_answer_bytes)
    }

    pub(crate) fn travels_within(&self) -> Duration {
        let more_than_usual = self.most_answer_bytes.saturating_sub(MOST_ANSWER_BYTES);
        self.leaves_within() + on_a_slow_line(more_than_usual)
    }

    fn leaves_within(&self) -> Duration {
        on_a_slow_line(self.body.len())
    }
}

pub(crate) fn on_a_slow_line(bytes: usize) -> Duration {
    Duration::from_secs((bytes / SLOWEST_BYTES_A_SECOND) as u64)
}

impl fmt::Debug for CloudRequest {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("CloudRequest")
            .field("method", &self.method)
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestId(String);

impl RequestId {
    pub fn random(entropy: &dyn Entropy) -> Result<Self, SealingProblem> {
        let mut bytes = [0u8; 16];
        entropy.fill(&mut bytes)?;
        Ok(Self(format!("request_{}", hex::encode(bytes))))
    }

    pub fn read(text: &str) -> Result<Self, NotARequestId> {
        let letters = text.strip_prefix("request_").ok_or(NotARequestId)?;
        let is_hex = letters
            .bytes()
            .all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'));
        if letters.len() == 32 && is_hex {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotARequestId)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotARequestId;

impl fmt::Display for NotARequestId {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("the text is not a request id")
    }
}

impl std::error::Error for NotARequestId {}

impl From<RequestId> for String {
    fn from(id: RequestId) -> Self {
        id.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_cloudcall_001_the_path_is_signed_as_it_is_sent() {
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        for (path, query, sent) in [
            (vec!["devices"], vec![], "/_api/v1/devices"),
            (
                vec!["pages", "a/b ?#ü%"],
                vec![("after", "x y&z=+ü")],
                "/_api/v1/pages/a%2Fb%20%3F%23%C3%BC%25?after=x+y%26z%3D%2B%C3%BC",
            ),
            (vec!["a", "b:c@d;e"], vec![], "/_api/v1/a/b:c@d;e"),
        ] {
            let target = Target::with_query(&path, &query).unwrap();
            assert_eq!(target.as_str(), sent);
            let url = target.at(&address).unwrap();
            assert_eq!(url.as_str(), format!("https://cloud.example{sent}"));
        }
        for part in ["", ".", "..", "...", "..\t", "a\nb", "\r"] {
            assert_eq!(
                Target::of(&["pages", part]),
                Err(RequestProblem::UnusablePart)
            );
        }
        assert_eq!(
            Target::of(&[&"a".repeat(MOST_TARGET_LETTERS)]),
            Err(RequestProblem::TooLong)
        );
    }

    #[test]
    fn spec_cloudcall_010_a_route_of_the_contract_is_filled_in_whole() {
        let route = |path| Route {
            method: "GET",
            path,
        };
        let page = route("/_api/v1/pages/{page}/people");
        let filled = Target::of_route(page, &[("page", "a/b")], &[("after", "x")]);
        assert_eq!(
            filled.unwrap().as_str(),
            "/_api/v1/pages/a%2Fb/people?after=x"
        );
        for (route, values) in [
            (page, vec![]),
            (page, vec![("person", "a")]),
            (page, vec![("page", "..")]),
            (route("/elsewhere/{page}"), vec![("page", "a")]),
        ] {
            assert_eq!(
                Target::of_route(route, &values, &[]),
                Err(RequestProblem::UnusablePart)
            );
        }
    }

    #[test]
    fn spec_cloudcall_002_a_kept_request_id_is_read_again() {
        let kept = format!("request_{}", "0a".repeat(16));
        assert_eq!(RequestId::read(&kept).unwrap().as_str(), kept);
        for text in [
            "",
            "request_",
            &kept[1..],
            &kept.to_uppercase(),
            &format!("{kept}0"),
        ] {
            assert_eq!(RequestId::read(text), Err(NotARequestId), "{text}");
        }
    }

    #[test]
    fn a_large_file_has_time_to_leave_on_a_slow_line() {
        let target = Target::of(&["files"]).unwrap();
        let half_a_megabit = 64 * 1024;
        let file = vec![0u8; 50 * 1024 * 1024];
        let sending = Duration::from_secs((file.len() / half_a_megabit) as u64);
        assert!(CloudRequest::put_bytes(target.clone(), file).answers_within() > sending);
        let read = CloudRequest::get(target).answered_by_at_most(50 * 1024 * 1024);
        assert_eq!(read.answers_within(), ANSWERS_WITHIN);
        assert!(read.arrives_within() > sending);
    }
}
