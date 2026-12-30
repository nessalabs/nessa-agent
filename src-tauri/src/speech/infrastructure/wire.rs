use serde::Serialize;

use crate::speech::application::ToldModel;
use crate::speech::domain::{HeardWords, NotFetched, NotHeard, SpeechModelState};

#[derive(Clone, Debug, Serialize)]
pub struct ModelWire {
    order: u64,
    #[serde(flatten)]
    state: StateWire,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum StateWire {
    Missing { problem: Option<&'static str> },
    Getting { received: u64, total: u64 },
    Ready,
}

impl From<ToldModel> for ModelWire {
    fn from(ToldModel { state, order }: ToldModel) -> Self {
        Self {
            order,
            state: state.into(),
        }
    }
}

impl From<SpeechModelState> for StateWire {
    fn from(state: SpeechModelState) -> Self {
        match state {
            SpeechModelState::Missing { problem } => Self::Missing {
                problem: problem.map(|problem| match problem {
                    NotFetched::Unreachable => "unreachable",
                    NotFetched::Damaged => "damaged",
                    NotFetched::NotWritten => "not-written",
                }),
            },
            SpeechModelState::Getting { received, total } => Self::Getting { received, total },
            SpeechModelState::Ready => Self::Ready,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct WordsWire {
    settled: String,
    open: String,
}

impl From<HeardWords> for WordsWire {
    fn from(HeardWords { settled, open }: HeardWords) -> Self {
        Self { settled, open }
    }
}

pub type NotHeardWire = &'static str;

pub fn not_heard(reason: NotHeard) -> NotHeardWire {
    match reason {
        NotHeard::NoModel => "no-model",
        NotHeard::NotOpen => "not-open",
        NotHeard::Malformed => "malformed",
        NotHeard::Failed => "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_reads_each_state_by_its_kind() {
        let wire =
            |state| serde_json::to_value(ModelWire::from(ToldModel { state, order: 3 })).unwrap();
        assert_eq!(
            wire(SpeechModelState::Missing {
                problem: Some(NotFetched::NotWritten)
            }),
            serde_json::json!({ "order": 3, "kind": "missing", "problem": "not-written" })
        );
        assert_eq!(
            wire(SpeechModelState::Getting {
                received: 1,
                total: 2
            }),
            serde_json::json!({ "order": 3, "kind": "getting", "received": 1, "total": 2 })
        );
        assert_eq!(
            wire(SpeechModelState::Ready),
            serde_json::json!({ "order": 3, "kind": "ready" })
        );
    }
}
