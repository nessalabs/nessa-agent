use super::{PassageKind, QuotedMessage, QuotedPassage};
use crate::domain::{ConversationPreview, ConversationTitle};

#[derive(serde::Deserialize)]
struct Shared {
    cases: Vec<Case>,
}

#[derive(serde::Deserialize)]
struct Case {
    text: String,
    passages: Option<Vec<Passage>>,
    words: Option<String>,
    line: String,
}

#[derive(serde::Deserialize)]
struct Passage {
    quote: String,
    comment: String,
    kind: Option<String>,
}

fn shared() -> Shared {
    serde_json::from_str(include_str!("quoted-message.json")).unwrap()
}

#[test]
fn reads_each_quoted_message_as_the_desktop_wrote_it() {
    let shared = shared();
    assert!(shared.cases.len() > 5);
    for case in shared.cases {
        let read = QuotedMessage::parse(&case.text);
        let passages = case.passages.map(|passages| {
            passages
                .into_iter()
                .map(|passage| QuotedPassage {
                    kind: match passage.kind.as_deref() {
                        None => PassageKind::Quote,
                        Some("element") => PassageKind::Element,
                        Some(other) => panic!("no passage of kind {other}"),
                    },
                    quote: passage.quote,
                    comment: passage.comment,
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(
            read.as_ref().map(|read| read.passages.clone()),
            passages,
            "{}",
            case.text
        );
        assert_eq!(read.map(|read| read.text), case.words, "{}", case.text);
        assert_eq!(QuotedMessage::line(&case.text), case.line, "{}", case.text);
    }
}

#[test]
fn a_quoted_message_is_titled_and_previewed_by_its_line_never_its_tags() {
    for case in shared().cases {
        if QuotedMessage::parse(&case.line).is_some() {
            continue;
        }
        assert_eq!(
            ConversationTitle::for_message(&case.text, None),
            ConversationTitle::for_message(&case.line, None),
            "{}",
            case.text
        );
        assert_eq!(
            ConversationPreview::from_text(&case.text),
            ConversationPreview::from_text(&case.line),
            "{}",
            case.text
        );
    }
    let title = ConversationTitle::for_message(
        "<chat-quote>\n> The cache lives in memory\n\nIs that safe?\n</chat-quote>",
        None,
    );
    assert_eq!(title.as_str(), "Is that safe?");
}
