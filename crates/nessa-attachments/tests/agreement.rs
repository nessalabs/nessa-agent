use crate::domain::{Attachment, MediaType};
use nessa_agent_domain::{
    agent_execution::prompts::{ImageReference, LinkedFile, UserMessage},
    common::value_objects::ImageMediaType,
};
use nessa_images::Encoding;
use serde_json::Value;
use std::collections::BTreeSet;

fn schema() -> Value {
    serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .expect("the product schema is valid JSON")
}
fn definition<'a>(schema: &'a Value, name: &str) -> &'a Value {
    &schema["$defs"][name]
}

#[test]
fn every_encoding_the_normalizer_can_answer_is_one_a_message_may_name() {
    for encoding in [Encoding::Png, Encoding::Jpeg, Encoding::Gif, Encoding::Webp] {
        let named = encoding.media_type();
        let media_type = MediaType::parse(named).expect(named);
        assert!(media_type.is_image(), "{named}");
        let image = ImageMediaType::parse(named).expect(named);
        assert_eq!(image.as_str(), named);
        let stored = Attachment::new(
            nessa_agent_domain::common::value_objects::Sha256Digest::from_bytes([3; 32]),
            media_type,
            1024,
        )
        .unwrap();
        assert_eq!(
            stored.as_image().map(|image| image.media_type()),
            Some(image)
        );
    }
}

#[test]
fn the_protocol_schema_states_the_same_numbers_the_sdk_enforces() {
    let schema = schema();

    let image = definition(&schema, "ImageAttachment");
    assert_eq!(
        image["properties"]["size"]["maximum"].as_u64(),
        Some(ImageReference::MAX_BYTES)
    );
    let published: BTreeSet<&str> = image["properties"]["mediaType"]["enum"]
        .as_array()
        .expect("the published encodings are a list")
        .iter()
        .map(|value| value.as_str().expect("an encoding is a string"))
        .collect();
    let enforced: BTreeSet<&str> = ImageMediaType::ALL
        .iter()
        .map(|media_type| media_type.as_str())
        .collect();
    assert_eq!(published, enforced);

    for named in ["SessionMessage", "SessionPending", "SessionSendParams"] {
        assert_eq!(
            definition(&schema, named)["properties"]["attachments"]["maxItems"].as_u64(),
            Some(UserMessage::MAX_IMAGES as u64),
            "{named}"
        );
    }

    assert_eq!(
        definition(&schema, "AttachmentsBeginUploadParams")["properties"]["size"]["maximum"]
            .as_u64(),
        Some(Attachment::MAX_BYTES)
    );
    const { assert!(Attachment::MAX_BYTES > ImageReference::MAX_BYTES) }
    let read = &definition(&schema, "ArtifactsReadParams")["properties"];
    assert_eq!(
        read["size"]["maximum"].as_u64(),
        Some(Attachment::MAX_BYTES)
    );
    assert_eq!(
        read["offset"]["maximum"].as_u64(),
        Some(Attachment::MAX_BYTES - 1)
    );

    let path = &definition(&schema, "LinkedFile")["properties"]["path"];
    assert_eq!(
        path["x-utf8MaxBytes"].as_u64(),
        Some(LinkedFile::MAX_PATH_BYTES as u64)
    );
    assert!(
        path["maxLength"]
            .as_u64()
            .expect("a coarse bound is published")
            >= LinkedFile::MAX_PATH_BYTES as u64
    );
    let ascii = format!("/{}", "a".repeat(LinkedFile::MAX_PATH_BYTES - 1));
    let multibyte = format!("/{}", "あ".repeat(LinkedFile::MAX_PATH_BYTES - 1));
    assert_eq!(ascii.chars().count(), multibyte.chars().count());
    assert!(LinkedFile::new(ascii).is_ok());
    assert_eq!(
        LinkedFile::new(multibyte),
        Err(
            nessa_agent_domain::agent_execution::ExecutionError::ValueTooLong {
                field: "linked file path",
                max_bytes: LinkedFile::MAX_PATH_BYTES,
            }
        )
    );
    for named in ["SessionMessage", "SessionPending", "SessionSendParams"] {
        assert_eq!(
            definition(&schema, named)["properties"]["files"]["maxItems"].as_u64(),
            Some(UserMessage::MAX_FILES as u64),
            "{named}"
        );
    }
}

#[test]
fn the_published_path_rule_and_the_domain_rule_describe_the_same_paths() {
    let schema = schema();
    let pattern = definition(&schema, "LinkedFile")["properties"]["path"]["pattern"]
        .as_str()
        .expect("the published path rule is a string");
    assert!(pattern.starts_with("^(?:/"), "{pattern}");
    for refused in [
        "\\u0000-\\u001f",
        "\\u007f",
        "\\u0080-\\u009f",
        "[^/",
        "(?!\\.{1,2}(?:/|$))",
    ] {
        assert!(pattern.contains(refused), "{pattern} is missing {refused}");
    }

    for path in [
        "/Users/ada/report.pdf",
        "/Users/ada/report (final) 100% \"good\".pdf",
        "/Users/ada/отчёт.pdf",
        "/Users/ada/.zshrc",
        "/Users/ada/...",
        "/Users/ada/2026-09-20 10:30.txt",
        "/Users/ada/[draft] notes.pdf",
        "/Users/ada/a]b.pdf",
        "/Users/ada/back\\slash",
        "/a",
    ] {
        assert!(
            LinkedFile::new(path.into()).is_ok(),
            "the schema admits {path:?} but the domain refuses it"
        );
    }

    for refused in [
        "/tmp/a\u{85}b.pdf",
        "/tmp/a\u{9f}b.pdf",
        "/tmp/a\u{7f}b.pdf",
        "/tmp/",
        "/",
        "//tmp/a.pdf",
        "/tmp//a.pdf",
        "/tmp/.",
        "/tmp/..",
        "/tmp/../etc/passwd",
        "/tmp/./a.pdf",
        "report.pdf",
    ] {
        assert!(
            LinkedFile::new(refused.into()).is_err(),
            "the published rule refuses {refused:?} and the domain does not"
        );
    }
}
