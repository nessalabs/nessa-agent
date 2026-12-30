use std::ops::Range;

use bytes::Bytes;
use http::{HeaderMap, StatusCode};
use nessa_contract_desk::shapes::LocalPageHeader;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::request::without_the_connections_own;

pub const LONGEST_BODY: usize = 4 * 1024 * 1024;
const LONGEST_HEADERS: usize = 16 * 1024;
const LONGEST_PART: usize = 45 * 1024;
const ROOM_FOR_THE_REST_OF_THE_ANSWER: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageAnswer {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
    truncated: bool,
}

impl PageAnswer {
    pub fn new(
        status: StatusCode,
        mut headers: HeaderMap,
        body: Bytes,
        truncated: bool,
    ) -> Option<Self> {
        without_the_connections_own(&mut headers);
        let written: usize = headers
            .iter()
            .map(|(name, value)| name.as_str().len() + value.len())
            .sum();
        let fits = written <= LONGEST_HEADERS && body.len() <= LONGEST_BODY;
        fits.then_some(Self {
            status,
            headers,
            body,
            truncated,
        })
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn told_headers(&self) -> Vec<LocalPageHeader> {
        self.headers
            .iter()
            .map(|(name, value)| LocalPageHeader {
                name: name.as_str().to_owned(),
                value: value.as_bytes().iter().copied().map(char::from).collect(),
            })
            .collect()
    }

    pub fn into_parts(self, headers: &[LocalPageHeader], left_out: &[String]) -> Parts {
        let written =
            serde_json::to_vec(&(headers, left_out)).map_or(LISTED_ROOM_BYTES, |text| text.len());
        let room = LISTED_ROOM_BYTES.saturating_sub(written + ROOM_FOR_THE_REST_OF_THE_ANSWER);
        Parts {
            first: LONGEST_PART.min(room / 4 * 3).min(self.body.len()),
            body: self.body,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Parts {
    body: Bytes,
    first: usize,
}

impl Parts {
    pub fn size(&self) -> usize {
        self.body.len()
    }

    pub fn first(&self) -> &[u8] {
        &self.body[..self.first]
    }

    pub fn later(&self) -> impl Iterator<Item = usize> {
        (self.first..self.body.len()).step_by(LONGEST_PART)
    }

    pub fn from(&self, start: usize) -> Option<&[u8]> {
        self.later().find(|each| *each == start)?;
        let part: Range<usize> = start..self.body.len().min(start + LONGEST_PART);
        Some(&self.body[part])
    }
}

#[cfg(test)]
mod tests;
