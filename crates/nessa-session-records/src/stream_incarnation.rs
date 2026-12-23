//! How a sync incarnation reads in the engine's words.
use nessa_agent_engine::agent_execution::sessions::StreamIncarnation;
use nessa_sync::replication::domain::Id;

/// The engine's name for the incarnation `id` names.
pub fn stream_incarnation(id: &Id) -> StreamIncarnation {
    StreamIncarnation::new(id.as_str()).expect("a stream incarnation takes every sync identity")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_incarnation_takes_and_refuses_what_a_sync_identity_does() {
        assert_eq!(
            StreamIncarnation::MAX_BYTES,
            nessa_sync::replication::domain::MAX_ID_BYTES
        );
        for text in ["a", " a ", "ключ", &"a".repeat(128), &"é".repeat(64)] {
            assert_eq!(stream_incarnation(&Id::new(text).unwrap()).as_str(), text);
        }
        for text in ["", " ", "\u{2003}", &"a".repeat(129), &"é".repeat(65)] {
            assert!(Id::new(text).is_err(), "{text:?}");
            assert!(StreamIncarnation::new(text).is_err(), "{text:?}");
        }
    }
}
