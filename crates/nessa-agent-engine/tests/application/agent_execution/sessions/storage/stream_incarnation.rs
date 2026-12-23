use nessa_agent_engine::agent_execution::sessions::{StorageError, StreamIncarnation};

#[test]
fn a_stream_incarnation_keeps_its_text_and_refuses_blank_or_long_text() {
    for text in ["a", " a ", "ключ", &"é".repeat(64)] {
        assert_eq!(StreamIncarnation::new(text).unwrap().as_str(), text);
    }
    for text in ["", " \t", "\u{2003}", &"a".repeat(129), &"é".repeat(65)] {
        assert!(
            matches!(StreamIncarnation::new(text), Err(StorageError::Corrupt(_))),
            "{text:?}"
        );
    }
}
