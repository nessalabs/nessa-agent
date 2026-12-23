use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::github::domain::AccessToken;
use crate::timer::Moment;
use nessa_github::application::{GithubAnswerMeta, GithubBody, GithubReadFailure, GithubResponse};

pub(super) const DEFAULT_PAUSE: Duration = Duration::from_secs(60);
const MAX_PAUSE: Duration = Duration::from_secs(3600);
const MAX_ENTRIES: usize = 256;
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_ENTRY_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
pub(super) struct Sent {
    etag: String,
    body: Arc<Value>,
}

impl Sent {
    pub(super) fn etag(&self) -> &str {
        &self.etag
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GithubRead {
    pub value: Value,
    pub date: Option<i64>,
}

struct Held {
    etag: String,
    body: Arc<Value>,
    bytes: usize,
}

#[derive(Default)]
struct State {
    token: Option<AccessToken>,
    paused_until: Option<Moment>,
    held: HashMap<String, Held>,
    order: VecDeque<String>,
    bytes: usize,
}

impl State {
    fn adopt(&mut self, token: &AccessToken) {
        if self.token.as_ref() != Some(token) {
            *self = Self {
                token: Some(token.clone()),
                ..Self::default()
            };
        }
    }

    fn forget(&mut self, key: &str) {
        if let Some(held) = self.held.remove(key) {
            self.bytes -= held.bytes;
            self.order.retain(|known| known != key);
        }
    }

    fn hold(&mut self, key: &str, etag: String, body: Value, bytes: usize) {
        self.forget(key);
        if bytes > MAX_ENTRY_BYTES {
            return;
        }
        self.held.insert(
            key.to_owned(),
            Held {
                etag,
                body: Arc::new(body),
                bytes,
            },
        );
        self.order.push_back(key.to_owned());
        self.bytes += bytes;
        while self.held.len() > MAX_ENTRIES || self.bytes > MAX_BYTES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(held) = self.held.remove(&oldest) {
                self.bytes -= held.bytes;
            }
        }
    }

    fn touch(&mut self, key: &str) {
        if self.held.contains_key(key) {
            self.order.retain(|known| known != key);
            self.order.push_back(key.to_owned());
        }
    }
}

#[derive(Default)]
pub(super) struct GithubBudget {
    state: Mutex<State>,
}

fn pause_for(meta: &GithubAnswerMeta, limited: bool) -> Option<Duration> {
    let until_reset = || match (meta.reset, meta.date) {
        (Some(reset), Some(date)) if reset > date => {
            Some(Duration::from_secs(u64::try_from(reset - date).ok()?))
        }
        _ => None,
    };
    let wait = if let Some(seconds) = meta.retry_after {
        Some(Duration::from_secs(seconds))
    } else if meta.remaining == Some(0) {
        until_reset().or(limited.then_some(DEFAULT_PAUSE))
    } else {
        limited.then_some(DEFAULT_PAUSE)
    };
    wait.map(|wait| wait.clamp(Duration::from_secs(1), MAX_PAUSE))
}

impl GithubBudget {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn begin(
        &self,
        token: &AccessToken,
        key: Option<&str>,
        now: Moment,
    ) -> Result<Option<Sent>, GithubReadFailure> {
        let mut state = self.lock();
        state.adopt(token);
        if state.paused_until.is_some_and(|until| now < until) {
            return Err(GithubReadFailure::RateLimited);
        }
        state.paused_until = None;
        let Some(key) = key else { return Ok(None) };
        state.touch(key);
        Ok(state.held.get(key).map(|held| Sent {
            etag: held.etag.clone(),
            body: held.body.clone(),
        }))
    }

    pub(super) fn land(
        &self,
        token: &AccessToken,
        key: Option<&str>,
        sent: Option<Sent>,
        response: GithubResponse,
        now: Moment,
    ) -> Result<GithubRead, GithubReadFailure> {
        let GithubResponse { meta, body } = response;
        let limited = body == Err(GithubReadFailure::RateLimited);
        let mut state = self.lock();
        let current = state.token.as_ref() == Some(token);
        if current {
            if let Some(wait) = pause_for(&meta, limited) {
                let until = now + wait;
                state.paused_until = Some(state.paused_until.map_or(until, |held| held.max(until)));
            }
        }
        let date = meta.date;
        match body {
            Ok(GithubBody::NotModified) => {
                let sent = sent.ok_or(GithubReadFailure::InvalidAnswer)?;
                Ok(GithubRead {
                    value: Value::clone(&sent.body),
                    date,
                })
            }
            Ok(GithubBody::Fresh { value, bytes }) => {
                if let (true, Some(key)) = (current, key) {
                    match meta.etag {
                        Some(etag) => state.hold(key, etag, value.clone(), bytes),
                        None => state.forget(key),
                    }
                }
                Ok(GithubRead { value, date })
            }
            Err(failure) => {
                if let (true, Some(key)) = (current, key) {
                    if !matches!(
                        failure,
                        GithubReadFailure::RateLimited | GithubReadFailure::Unreachable
                    ) {
                        state.forget(key);
                    }
                }
                Err(failure)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn token(text: &str) -> AccessToken {
        AccessToken::new(text.into()).unwrap()
    }

    fn at(seconds: u64) -> Moment {
        Moment::from_origin(Duration::from_secs(seconds))
    }

    fn fresh(value: Value, etag: Option<&str>) -> GithubResponse {
        GithubResponse {
            meta: GithubAnswerMeta {
                etag: etag.map(str::to_owned),
                date: Some(1_000),
                ..GithubAnswerMeta::default()
            },
            body: Ok(GithubBody::Fresh { value, bytes: 10 }),
        }
    }

    #[test]
    fn a_304_is_served_the_body_its_etag_was_sent_for() {
        let budget = GithubBudget::default();
        let one = token("ghu_one");
        assert!(budget.begin(&one, Some("a"), at(0)).unwrap().is_none());
        budget
            .land(
                &one,
                Some("a"),
                None,
                fresh(json!(1), Some("\"v1\"")),
                at(0),
            )
            .unwrap();
        let sent_v1 = budget.begin(&one, Some("a"), at(1)).unwrap().unwrap();
        assert_eq!(sent_v1.etag(), "\"v1\"");
        let other = budget.begin(&one, Some("a"), at(1)).unwrap();
        budget
            .land(
                &one,
                Some("a"),
                other,
                fresh(json!(2), Some("\"v2\"")),
                at(1),
            )
            .unwrap();
        let read = budget
            .land(
                &one,
                Some("a"),
                Some(sent_v1),
                GithubResponse {
                    meta: GithubAnswerMeta::default(),
                    body: Ok(GithubBody::NotModified),
                },
                at(2),
            )
            .unwrap();
        assert_eq!(read.value, json!(1));
        assert_eq!(
            budget
                .begin(&one, Some("a"), at(3))
                .unwrap()
                .unwrap()
                .etag(),
            "\"v2\""
        );
    }

    #[test]
    fn a_new_token_holds_nothing_and_an_old_tokens_answer_changes_nothing() {
        let budget = GithubBudget::default();
        let (one, two) = (token("ghu_one"), token("ghu_two"));
        budget.begin(&one, Some("a"), at(0)).unwrap();
        budget.begin(&two, Some("a"), at(0)).unwrap();
        budget
            .land(
                &one,
                Some("a"),
                None,
                fresh(json!(1), Some("\"v1\"")),
                at(0),
            )
            .unwrap();
        assert!(budget.begin(&two, Some("a"), at(1)).unwrap().is_none());
        let limited = GithubResponse {
            meta: GithubAnswerMeta {
                retry_after: Some(30),
                ..GithubAnswerMeta::default()
            },
            body: Err(GithubReadFailure::RateLimited),
        };
        assert_eq!(
            budget.land(&one, Some("a"), None, limited, at(1)),
            Err(GithubReadFailure::RateLimited)
        );
        assert!(budget.begin(&two, Some("a"), at(2)).is_ok());
    }

    #[test]
    fn github_says_how_long_reads_wait() {
        let budget = GithubBudget::default();
        let one = token("ghu_one");
        budget.begin(&one, None, at(0)).unwrap();
        let spent = GithubResponse {
            meta: GithubAnswerMeta {
                date: Some(1_000),
                reset: Some(1_120),
                remaining: Some(0),
                ..GithubAnswerMeta::default()
            },
            body: Ok(GithubBody::Fresh {
                value: json!({}),
                bytes: 2,
            }),
        };
        budget.land(&one, None, None, spent, at(0)).unwrap();
        assert_eq!(
            budget.begin(&one, None, at(119)).unwrap_err(),
            GithubReadFailure::RateLimited
        );
        assert!(budget.begin(&one, None, at(120)).is_ok());
        let limited = GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::RateLimited),
        };
        let _ = budget.land(&one, None, None, limited, at(200));
        assert!(budget.begin(&one, None, at(259)).is_err());
        assert!(budget.begin(&one, None, at(260)).is_ok());
        let after = GithubResponse {
            meta: GithubAnswerMeta {
                retry_after: Some(5),
                remaining: Some(10),
                ..GithubAnswerMeta::default()
            },
            body: Err(GithubReadFailure::RateLimited),
        };
        let _ = budget.land(&one, None, None, after, at(300));
        assert!(budget.begin(&one, None, at(304)).is_err());
        assert!(budget.begin(&one, None, at(305)).is_ok());
    }

    #[test]
    fn a_refused_path_forgets_its_answer_and_the_cache_stays_bounded() {
        let budget = GithubBudget::default();
        let one = token("ghu_one");
        budget.begin(&one, Some("a"), at(0)).unwrap();
        budget
            .land(
                &one,
                Some("a"),
                None,
                fresh(json!(1), Some("\"v1\"")),
                at(0),
            )
            .unwrap();
        let gone = GithubResponse {
            meta: GithubAnswerMeta::default(),
            body: Err(GithubReadFailure::NotFound),
        };
        let _ = budget.land(&one, Some("a"), None, gone, at(1));
        assert!(budget.begin(&one, Some("a"), at(2)).unwrap().is_none());
        for n in 0..(MAX_ENTRIES + 10) {
            let key = format!("k{n}");
            budget
                .land(&one, Some(&key), None, fresh(json!(n), Some("e")), at(3))
                .unwrap();
        }
        let state = budget.lock();
        assert_eq!(state.held.len(), MAX_ENTRIES);
        assert!(!state.held.contains_key("k0"));
    }
}
