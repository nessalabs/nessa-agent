use super::support::*;
use nessa_agent_domain::common::value_objects::{ImageMediaType, Sha256Digest};

fn image(seed: u8, size: u64) -> ImageReference {
    ImageReference::new(
        Sha256Digest::from_bytes([seed; 32]),
        ImageMediaType::Png,
        size,
    )
    .unwrap()
}

fn file(path: &str) -> LinkedFile {
    LinkedFile::new(path.into()).unwrap()
}

fn upload(name: &str, size: u64) -> Result<UploadedFileReference, ExecutionError> {
    UploadedFileReference::new(
        Sha256Digest::from_bytes([8; 32]),
        nessa_agent_domain::common::value_objects::MediaType::parse("application/pdf").unwrap(),
        size,
        name.into(),
    )
}

#[test]
fn uploaded_input_keeps_original_identity_and_bounds_names_and_payloads() {
    assert!(upload("\u{FEFF}", 12).is_ok());
    let reference = upload("report.pdf", 12).unwrap();
    assert_eq!(reference.name(), "report.pdf");
    assert_eq!(reference.media_type().as_str(), "application/pdf");
    assert_eq!(reference.size(), 12);
    for name in [
        "",
        " ",
        "../report.pdf",
        "dir\\report.pdf",
        "a\n.pdf",
        "\u{85}.pdf",
    ] {
        assert!(upload(name, 12).is_err(), "{name:?}");
    }
    assert!(upload(&"é".repeat(128), 12).is_err());
    let longest = upload(&format!("{}é", "a".repeat(253)), 12).unwrap();
    assert!(longest.destination_name().len() <= 255);
    assert!(longest.destination_name().starts_with("nessa-"));
    let multibyte = upload(&format!("{}€", "é".repeat(89)), 12).unwrap();
    assert_eq!(
        multibyte.destination_name(),
        format!("nessa-{}-{}", multibyte.digest().to_hex(), "é".repeat(89))
    );
    assert!(upload("report.pdf", 0).is_err());
    assert!(upload("report.pdf", UploadedFileReference::MAX_BYTES).is_ok());
    assert!(upload("report.pdf", UploadedFileReference::MAX_BYTES + 1).is_err());
    assert_ne!(reference, upload("renamed.pdf", 12).unwrap());
    assert_ne!(reference, upload("report.pdf", 13).unwrap());
}

#[test]
fn stored_file_only_messages_are_complete_and_share_the_file_count_budget() {
    let reference = upload("report.pdf", 1).unwrap();
    let message = UserMessage::new(None, vec![], vec![], vec![reference.clone()]).unwrap();
    assert_eq!(message.uploads(), std::slice::from_ref(&reference));
    assert!(message.files().is_empty());
    assert!(message.text().is_none());
    assert!(UserMessage::new(
        None,
        vec![],
        vec![],
        vec![reference.clone(); UserMessage::MAX_FILES]
    )
    .is_ok());
    assert!(UserMessage::new(
        None,
        vec![],
        vec![file("/tmp/a")],
        vec![reference; UserMessage::MAX_FILES]
    )
    .is_err());
    let largest = upload("report.pdf", UploadedFileReference::MAX_BYTES).unwrap();
    assert!(UserMessage::new(None, vec![], vec![], vec![largest]).is_ok());
    assert!(UserMessage::new(
        None,
        vec![],
        vec![],
        vec![
            upload("one.pdf", UploadedFileReference::MAX_BYTES).unwrap(),
            upload("two.pdf", 1).unwrap()
        ]
    )
    .is_err());
}

#[test]
fn an_image_reference_is_nonempty_and_within_the_single_image_budget() {
    let digest = Sha256Digest::from_bytes([7; 32]);
    assert_eq!(
        ImageReference::new(digest, ImageMediaType::Jpeg, 0),
        Err(ExecutionError::EmptyValue("image"))
    );
    assert_eq!(
        ImageReference::new(digest, ImageMediaType::Jpeg, ImageReference::MAX_BYTES + 1),
        Err(ExecutionError::ValueTooLong {
            field: "image",
            max_bytes: ImageReference::MAX_BYTES as usize,
        })
    );
    let largest = ImageReference::new(digest, ImageMediaType::Jpeg, ImageReference::MAX_BYTES);
    let largest = largest.unwrap();
    assert_eq!(largest.digest(), digest);
    assert_eq!(largest.media_type(), ImageMediaType::Jpeg);
    assert_eq!(largest.size(), ImageReference::MAX_BYTES);
}

#[test]
fn a_user_message_needs_text_or_an_image() {
    assert_eq!(
        UserMessage::new(None, Vec::new(), Vec::new(), Vec::new()),
        Err(ExecutionError::EmptyValue("user message"))
    );

    let text = PromptText::new(" look \n").unwrap();
    let only_text = UserMessage::text_only(text.clone());
    assert_eq!(
        only_text,
        UserMessage::new(Some(text.clone()), Vec::new(), Vec::new(), Vec::new()).unwrap()
    );
    assert_eq!(only_text.text_str(), " look \n");
    assert!(only_text.images().is_empty());

    let only_image = UserMessage::new(None, vec![image(1, 10)], Vec::new(), Vec::new()).unwrap();
    assert_eq!(only_image.text(), None);
    assert_eq!(only_image.text_str(), "");
    assert_eq!(only_image.images(), [image(1, 10)]);
    assert!(only_image.files().is_empty());

    let only_file =
        UserMessage::new(None, Vec::new(), vec![file("/tmp/report.pdf")], Vec::new()).unwrap();
    assert_eq!(only_file.text(), None);
    assert!(only_file.images().is_empty());
    assert_eq!(only_file.files(), [file("/tmp/report.pdf")]);
}

#[test]
fn a_linked_file_is_an_absolute_path_that_can_be_said_in_a_link() {
    let file = LinkedFile::new("/Users/ada/notes/report final (v2).pdf".into()).unwrap();
    assert_eq!(file.path(), "/Users/ada/notes/report final (v2).pdf");
    assert_eq!(file.name(), "report final (v2).pdf");

    let spaced = LinkedFile::new("/tmp/ report ".into()).unwrap();
    assert_eq!(spaced.name(), " report ");

    assert_eq!(LinkedFile::new("/passwd".into()).unwrap().name(), "passwd");
    assert_eq!(
        LinkedFile::new("/home/ada/.zshrc".into()).unwrap().name(),
        ".zshrc"
    );
    assert!(LinkedFile::new("/Users/ada/...".into()).is_ok());
}

#[test]
fn a_linked_file_refuses_every_path_it_could_not_carry_faithfully() {
    for (path, expected) in [
        ("", ExecutionError::EmptyValue("linked file path")),
        ("report.pdf", ExecutionError::RelativeFilePath),
        ("./report.pdf", ExecutionError::RelativeFilePath),
        ("~/report.pdf", ExecutionError::RelativeFilePath),
        ("C:\\report.pdf", ExecutionError::RelativeFilePath),
        ("/tmp/a\nb.pdf", ExecutionError::ControlCharacterInFilePath),
        ("/tmp/a\rb.pdf", ExecutionError::ControlCharacterInFilePath),
        ("/tmp/a\tb.pdf", ExecutionError::ControlCharacterInFilePath),
        (
            "/tmp/a\u{0}b.pdf",
            ExecutionError::ControlCharacterInFilePath,
        ),
        (
            "/tmp/a\u{85}b.pdf",
            ExecutionError::ControlCharacterInFilePath,
        ),
        (
            "/tmp/a\u{9f}b.pdf",
            ExecutionError::ControlCharacterInFilePath,
        ),
        (
            "/tmp/a\u{7f}b.pdf",
            ExecutionError::ControlCharacterInFilePath,
        ),
        ("/", ExecutionError::FilePathWithoutName),
        ("/tmp/", ExecutionError::FilePathWithoutName),
        ("//tmp/a.pdf", ExecutionError::RepeatedSeparatorInFilePath),
        ("/tmp//a.pdf", ExecutionError::RepeatedSeparatorInFilePath),
        ("/tmp/.", ExecutionError::UnresolvedFilePathComponent),
        ("/tmp/..", ExecutionError::UnresolvedFilePathComponent),
        (
            "/tmp/../etc/passwd",
            ExecutionError::UnresolvedFilePathComponent,
        ),
        ("/tmp/./a.pdf", ExecutionError::UnresolvedFilePathComponent),
    ] {
        assert_eq!(LinkedFile::new(path.into()), Err(expected), "{path:?}");
    }

    for path in [
        "/tmp/it's a 100% \"good\" file (final).pdf",
        "/tmp/отчёт.pdf",
        "/tmp/a#b?c.pdf",
        "/tmp/[draft] notes.pdf",
        "/tmp/a]b.pdf",
        "/tmp/back\\slash.pdf",
        "/tmp/trailing\\",
    ] {
        assert_eq!(LinkedFile::new(path.into()).unwrap().path(), path);
    }

    let longest = format!("/{}", "a".repeat(LinkedFile::MAX_PATH_BYTES - 1));
    assert_eq!(longest.len(), LinkedFile::MAX_PATH_BYTES);
    assert!(LinkedFile::new(longest.clone()).is_ok());
    assert_eq!(
        LinkedFile::new(format!("{longest}a")),
        Err(ExecutionError::ValueTooLong {
            field: "linked file path",
            max_bytes: LinkedFile::MAX_PATH_BYTES,
        })
    );

    let wide = format!("/{}a", "\u{451}".repeat(LinkedFile::MAX_PATH_BYTES / 2 - 1));
    assert_eq!(wide.len(), LinkedFile::MAX_PATH_BYTES);
    assert!(wide.chars().count() < LinkedFile::MAX_PATH_BYTES);
    assert!(LinkedFile::new(wide.clone()).is_ok());
    assert_eq!(
        LinkedFile::new(format!(
            "/{}",
            "\u{451}".repeat(LinkedFile::MAX_PATH_BYTES / 2)
        )),
        Err(ExecutionError::ValueTooLong {
            field: "linked file path",
            max_bytes: LinkedFile::MAX_PATH_BYTES,
        })
    );
}

#[test]
fn a_user_message_keeps_file_order_and_bounds_how_many_it_points_at() {
    let message = UserMessage::new(
        None,
        Vec::new(),
        vec![file("/b.txt"), file("/a.txt"), file("/b.txt")],
        Vec::new(),
    )
    .unwrap();
    assert_eq!(
        message.files(),
        [file("/b.txt"), file("/a.txt"), file("/b.txt")]
    );
    assert_ne!(
        message,
        UserMessage::new(
            None,
            Vec::new(),
            vec![file("/a.txt"), file("/b.txt"), file("/b.txt")],
            Vec::new(),
        )
        .unwrap()
    );

    let at_count = (0..UserMessage::MAX_FILES).map(|n| file(&format!("/{n}.txt")));
    assert!(UserMessage::new(None, Vec::new(), at_count.collect(), Vec::new()).is_ok());
    let over_count = (0..=UserMessage::MAX_FILES).map(|n| file(&format!("/{n}.txt")));
    assert_eq!(
        UserMessage::new(None, Vec::new(), over_count.collect(), Vec::new()),
        Err(ExecutionError::TooManyValues {
            field: "user message files",
            max: UserMessage::MAX_FILES,
        })
    );

    let longest = format!("/{}", "a".repeat(LinkedFile::MAX_PATH_BYTES - 1));
    let full = vec![LinkedFile::new(longest).unwrap(); UserMessage::MAX_FILES];
    assert!(UserMessage::new(None, Vec::new(), full, Vec::new()).is_ok());
}

#[test]
fn a_user_message_keeps_attachment_order_and_counts_repeats() {
    let message = UserMessage::new(
        None,
        vec![image(2, 5), image(1, 5), image(2, 5)],
        Vec::new(),
        Vec::new(),
    )
    .unwrap();
    assert_eq!(message.images(), [image(2, 5), image(1, 5), image(2, 5)]);
    assert_ne!(
        message,
        UserMessage::new(
            None,
            vec![image(1, 5), image(2, 5), image(2, 5)],
            Vec::new(),
            Vec::new()
        )
        .unwrap()
    );
}

#[test]
fn a_user_message_bounds_image_count_and_total_bytes() {
    let at_count = (0..UserMessage::MAX_IMAGES as u8).map(|seed| image(seed, 1));
    assert!(UserMessage::new(None, at_count.collect(), Vec::new(), Vec::new()).is_ok());
    let over_count = (0..=UserMessage::MAX_IMAGES as u8).map(|seed| image(seed, 1));
    assert_eq!(
        UserMessage::new(None, over_count.collect(), Vec::new(), Vec::new()),
        Err(ExecutionError::TooManyValues {
            field: "user message images",
            max: UserMessage::MAX_IMAGES,
        })
    );

    let full = vec![image(9, ImageReference::MAX_BYTES); 2];
    assert!(UserMessage::new(None, full.clone(), Vec::new(), Vec::new()).is_ok());
    let mut over = full;
    over.push(image(9, 1));
    assert_eq!(
        UserMessage::new(None, over, Vec::new(), Vec::new()),
        Err(ExecutionError::ValueTooLong {
            field: "user message images",
            max_bytes: UserMessage::MAX_IMAGE_BYTES as usize,
        })
    );
}

fn app(tool_id: &str) -> McpAppSource {
    McpAppSource::new(
        ExecutionId::new("turn-1").unwrap(),
        ToolCallId::new(tool_id).unwrap(),
        McpTool::new("charts", "plot").unwrap(),
    )
    .unwrap()
}

#[test]
fn an_apps_tool_call_identity_is_bounded_as_an_executions_is() {
    let long = "t".repeat(McpAppSource::MAX_TOOL_ID_BYTES + 1);
    assert_eq!(
        McpAppSource::new(
            ExecutionId::new("turn-1").unwrap(),
            ToolCallId::new(long).unwrap(),
            McpTool::new("charts", "plot").unwrap(),
        ),
        Err(ExecutionError::ValueTooLong {
            field: "app tool call ID",
            max_bytes: McpAppSource::MAX_TOOL_ID_BYTES,
        })
    );
    let exact = "t".repeat(McpAppSource::MAX_TOOL_ID_BYTES);
    assert_eq!(app(&exact).tool_id().as_str(), exact);
}

#[test]
fn an_apps_context_holds_text_or_one_json_object_within_its_bound() {
    assert_eq!(
        AppModelContext::new(app("call-1"), "update-1", None, None),
        Ok(None)
    );
    assert_eq!(
        AppModelContext::new(app("call-1"), "update-1", Some(String::new()), None),
        Ok(None)
    );
    let both = AppModelContext::new(
        app("call-1"),
        "update-1",
        Some("May".into()),
        Some(r#" {"month":5}"#.into()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(both.text(), Some("May"));
    assert_eq!(both.structured_content(), Some(r#" {"month":5}"#));
    for not_an_object in ["[1]", "5", "\"x\"", "{", "{} {}", "", "null"] {
        assert_eq!(
            AppModelContext::new(app("call-1"), "update-1", None, Some(not_an_object.into())),
            Err(ExecutionError::InvalidStructuredContent),
            "{not_an_object:?}"
        );
    }
    let half = "é".repeat(AppModelContext::MAX_BYTES / 4);
    let object = format!(
        r#"{{"k":"{}"}}"#,
        "x".repeat(AppModelContext::MAX_BYTES / 2 - 8)
    );
    assert_eq!(half.len() + object.len(), AppModelContext::MAX_BYTES);
    assert!(AppModelContext::new(
        app("call-1"),
        "update-1",
        Some(half.clone()),
        Some(object.clone())
    )
    .is_ok());
    assert_eq!(
        AppModelContext::new(
            app("call-1"),
            "update-1",
            Some(format!("{half}x")),
            Some(object)
        ),
        Err(ExecutionError::ValueTooLong {
            field: "app context",
            max_bytes: AppModelContext::MAX_BYTES,
        })
    );
}

#[test]
fn a_message_is_the_persons_until_said_otherwise_and_carries_at_most_four_contexts() {
    let message = UserMessage::text_only(PromptText::new("hello").unwrap());
    assert_eq!(message.sender(), &MessageSender::Person);
    assert!(message.app_model_context().is_empty());

    let sent = message.clone().sent_by(MessageSender::App(app("call-1")));
    assert_eq!(sent.sender(), &MessageSender::App(app("call-1")));
    assert_ne!(sent, message);

    let context = |id: &str| {
        AppModelContext::new(app(id), "update-1", Some("ctx".into()), None)
            .unwrap()
            .unwrap()
    };
    let four: Vec<_> = ["a", "b", "c", "d"].into_iter().map(context).collect();
    let carrying = message
        .clone()
        .with_app_model_context(four.clone())
        .unwrap();
    assert_eq!(carrying.app_model_context(), four.as_slice());
    assert_ne!(carrying, message);
    let mut five = four;
    five.push(context("e"));
    assert_eq!(
        message.with_app_model_context(five),
        Err(ExecutionError::TooManyValues {
            field: "user message app contexts",
            max: UserMessage::MAX_APP_MODEL_CONTEXTS,
        })
    );
}

#[test]
fn an_apps_context_names_the_update_that_gave_it_by_a_bounded_identity() {
    let context =
        |update: String| AppModelContext::new(app("call-1"), &update, Some("ctx".into()), None);
    assert_eq!(
        context(" ".into()),
        Err(ExecutionError::EmptyValue("app context update"))
    );
    assert_eq!(
        context("u".repeat(AppModelContext::MAX_UPDATE_BYTES + 1)),
        Err(ExecutionError::ValueTooLong {
            field: "app context update",
            max_bytes: AppModelContext::MAX_UPDATE_BYTES,
        })
    );
    let exact = "u".repeat(AppModelContext::MAX_UPDATE_BYTES);
    assert_eq!(context(exact.clone()).unwrap().unwrap().update_id(), exact);
    assert_ne!(context("a".into()), context("b".into()));
}

#[test]
fn an_app_and_its_context_count_every_byte_they_hold() {
    let source = app("call-1");
    assert_eq!(source.execution_id().as_str(), "turn-1");
    assert_eq!(source.tool_id().as_str(), "call-1");
    assert_eq!(
        (source.tool().server(), source.tool().tool()),
        ("charts", "plot")
    );
    assert_eq!(
        source.payload_bytes(),
        "turn-1".len() + "call-1".len() + "charts".len() + "plot".len()
    );
    let context = AppModelContext::new(
        source.clone(),
        "update-1",
        Some("May".into()),
        Some(r#"{"m":5}"#.into()),
    )
    .unwrap()
    .unwrap();
    assert_eq!(context.app(), &source);
    assert_eq!(context.content_bytes(), "May".len() + r#"{"m":5}"#.len());
    assert_eq!(
        context.payload_bytes(),
        source.payload_bytes() + "update-1".len() + "May".len() + r#"{"m":5}"#.len()
    );
    let structure_only = AppModelContext::new(source.clone(), "update-2", None, Some("{}".into()))
        .unwrap()
        .unwrap();
    assert_eq!(structure_only.text(), None);
    assert_eq!(
        structure_only.payload_bytes(),
        source.payload_bytes() + "update-2".len() + 2
    );
    let text_only = AppModelContext::new(source, "update-3", Some("x".into()), None)
        .unwrap()
        .unwrap();
    assert_eq!(text_only.structured_content(), None);
}

#[test]
fn a_note_context_holds_a_bounded_surface_and_text_that_are_not_blank() {
    let longest = "x".repeat(NoteContext::MAX_TEXT_BYTES);
    let surface = "s".repeat(NoteContext::MAX_SURFACE_BYTES);
    let note = NoteContext::new(NoteAuthor::Owner, &surface, &longest).unwrap();
    assert_eq!(note.author(), NoteAuthor::Owner);
    assert_eq!(note.surface(), surface);
    assert_eq!(note.text(), longest);
    assert_eq!(note.subject(), None);
    for (surface, text, refusal) in [
        (" ", "a note", ExecutionError::EmptyValue("note surface")),
        ("phone", "\n", ExecutionError::EmptyValue("note text")),
        (
            &*"s".repeat(NoteContext::MAX_SURFACE_BYTES + 1),
            "a note",
            ExecutionError::ValueTooLong {
                field: "note surface",
                max_bytes: NoteContext::MAX_SURFACE_BYTES,
            },
        ),
        (
            "phone",
            &*"x".repeat(NoteContext::MAX_TEXT_BYTES + 1),
            ExecutionError::ValueTooLong {
                field: "note text",
                max_bytes: NoteContext::MAX_TEXT_BYTES,
            },
        ),
    ] {
        assert_eq!(
            NoteContext::new(NoteAuthor::Grant, surface, text),
            Err(refusal)
        );
    }

    let max_kind = "k".repeat(NoteContext::MAX_ABOUT_KIND_BYTES);
    let max_key = "v".repeat(NoteContext::MAX_ABOUT_KEY_BYTES);
    let about_note = NoteContext::new(NoteAuthor::Agent, "desktop", "comment")
        .unwrap()
        .about(&max_kind, &max_key)
        .unwrap();
    assert_eq!(
        about_note.subject(),
        Some((max_kind.as_str(), max_key.as_str()))
    );
    for (kind, key, refusal) in [
        (
            " ",
            "issue-1",
            ExecutionError::EmptyValue("note about kind"),
        ),
        ("issue", "\t", ExecutionError::EmptyValue("note about key")),
        (
            &*"k".repeat(NoteContext::MAX_ABOUT_KIND_BYTES + 1),
            "issue-1",
            ExecutionError::ValueTooLong {
                field: "note about kind",
                max_bytes: NoteContext::MAX_ABOUT_KIND_BYTES,
            },
        ),
        (
            "issue",
            &*"v".repeat(NoteContext::MAX_ABOUT_KEY_BYTES + 1),
            ExecutionError::ValueTooLong {
                field: "note about key",
                max_bytes: NoteContext::MAX_ABOUT_KEY_BYTES,
            },
        ),
    ] {
        assert_eq!(
            NoteContext::new(NoteAuthor::Grant, "phone", "a note")
                .unwrap()
                .about(kind, key),
            Err(refusal)
        );
    }
}

#[test]
fn an_artifact_ask_validates_identity_version_comment_and_quote() {
    let raw = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd,
        0xef,
    ];
    let id_text = "0123456789abcdef0123456789abcdef";
    let comment_text = "fedcba9876543210fedcba9876543210";
    let id = ArtifactId::from_bytes(raw);
    assert_eq!(id.to_string(), id_text);
    assert_eq!(ArtifactId::read(id_text), Some(id));
    for bad in [
        "",
        "0123456789abcdef",
        "0123456789ABCDEF0123456789ABCDEF",
        "0123456789abcdef0123456789abcdeg",
    ] {
        assert_eq!(ArtifactId::read(bad), None, "{bad:?}");
    }

    let max_quote = "q".repeat(ArtifactAsk::MAX_QUOTE_BYTES);
    let ask = ArtifactAsk::new(
        id_text,
        ArtifactId::MAX_VERSIONS,
        Some(&max_quote),
        Some(comment_text),
    )
    .unwrap();
    assert_eq!(ask.artifact(), id);
    assert_eq!(ask.version(), ArtifactId::MAX_VERSIONS);
    assert_eq!(ask.quote(), Some(max_quote.as_str()));
    assert_eq!(ask.comment().as_deref(), Some(comment_text));

    let minimal = ArtifactAsk::new(id_text, 1, None, None).unwrap();
    assert_eq!(minimal.quote(), None);
    assert_eq!(minimal.comment(), None);

    assert_eq!(
        ArtifactAsk::new("not-an-id", 1, None, None),
        Err(ExecutionError::InvalidArtifactReference)
    );
    assert_eq!(
        ArtifactAsk::new(id_text, 0, None, None),
        Err(ExecutionError::InvalidArtifactReference)
    );
    assert_eq!(
        ArtifactAsk::new(id_text, ArtifactId::MAX_VERSIONS + 1, None, None),
        Err(ExecutionError::InvalidArtifactReference)
    );
    assert_eq!(
        ArtifactAsk::new(id_text, 1, None, Some("not-a-comment-id")),
        Err(ExecutionError::InvalidArtifactReference)
    );
    assert_eq!(
        ArtifactAsk::new(id_text, 1, Some(""), None),
        Err(ExecutionError::EmptyValue("artifact quote"))
    );
    assert_eq!(
        ArtifactAsk::new(
            id_text,
            1,
            Some(&"q".repeat(ArtifactAsk::MAX_QUOTE_BYTES + 1)),
            None
        ),
        Err(ExecutionError::ValueTooLong {
            field: "artifact quote",
            max_bytes: ArtifactAsk::MAX_QUOTE_BYTES,
        })
    );
}

#[test]
fn a_message_carries_no_notes_until_given_at_most_eight() {
    let message = UserMessage::text_only(PromptText::new("look").unwrap());
    assert!(message.notes().is_empty());
    let note = NoteContext::new(NoteAuthor::Grant, "phone", "a note").unwrap();
    let eight = vec![note.clone(); UserMessage::MAX_NOTES];
    let carried = message.clone().with_notes(eight.clone()).unwrap();
    assert_eq!(carried.notes(), eight.as_slice());
    assert_ne!(carried, message);
    assert_eq!(carried.text(), message.text());
    assert_eq!(
        message.with_notes(vec![note; UserMessage::MAX_NOTES + 1]),
        Err(ExecutionError::TooManyValues {
            field: "user message notes",
            max: UserMessage::MAX_NOTES,
        })
    );
}

#[test]
fn a_project_rule_is_trimmed_confirmed_and_bounded() {
    let most_text = "x".repeat(ProjectRuleContext::MAX_TEXT_BYTES);
    let over_text = format!("{most_text}x");
    let over_id = "r".repeat(ProjectRuleContext::MAX_ID_BYTES + 1);
    let rule = ProjectRuleContext::new("  rule-1 ", 3, " Use tabs. ").unwrap();
    assert_eq!(rule.id(), "rule-1");
    assert_eq!(rule.rev(), 3);
    assert_eq!(rule.text(), "Use tabs.");
    assert_eq!(
        ProjectRuleContext::new("r", 1, most_text.as_str())
            .unwrap()
            .text()
            .len(),
        ProjectRuleContext::MAX_TEXT_BYTES
    );

    let cases = [
        (
            ProjectRuleContext::new(" ", 1, "text"),
            ExecutionError::EmptyValue("project rule id"),
        ),
        (
            ProjectRuleContext::new(over_id.as_str(), 1, "text"),
            ExecutionError::ValueTooLong {
                field: "project rule id",
                max_bytes: ProjectRuleContext::MAX_ID_BYTES,
            },
        ),
        (
            ProjectRuleContext::new("r\u{7}1", 1, "text"),
            ExecutionError::InvalidProjectRule("project rule id"),
        ),
        (
            ProjectRuleContext::new("r", 0, "text"),
            ExecutionError::InvalidProjectRule("project rule revision"),
        ),
        (
            ProjectRuleContext::new("r", 1, "\n\t"),
            ExecutionError::EmptyValue("project rule text"),
        ),
        (
            ProjectRuleContext::new("r", 1, over_text.as_str()),
            ExecutionError::ValueTooLong {
                field: "project rule text",
                max_bytes: ProjectRuleContext::MAX_TEXT_BYTES,
            },
        ),
        (
            ProjectRuleContext::new("r", 1, "one\ntwo"),
            ExecutionError::InvalidProjectRule("project rule text"),
        ),
    ];
    for (result, expected) in cases {
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn a_message_carries_project_rules_in_order_up_to_its_bound() {
    let message = UserMessage::text_only(PromptText::new("hello").unwrap());
    assert!(message.project_rules().is_empty());
    let rule = |n: usize| ProjectRuleContext::new(format!("rule-{n}"), 1, "Use tabs.").unwrap();
    let most: Vec<_> = (0..UserMessage::MAX_PROJECT_RULES).map(rule).collect();
    let carrying = message.clone().with_project_rules(most.clone()).unwrap();
    assert_eq!(carrying.project_rules(), most.as_slice());
    assert_ne!(carrying, message);

    let mut over = most;
    over.push(rule(UserMessage::MAX_PROJECT_RULES));
    assert_eq!(
        message.with_project_rules(over),
        Err(ExecutionError::TooManyValues {
            field: "user message project rules",
            max: UserMessage::MAX_PROJECT_RULES,
        })
    );
}

#[test]
fn person_words_are_bounded_and_passed_on_in_order() {
    use nessa_agent_domain::agent_execution::{executions::ExecutionId, prompts::PersonWords};

    let turn = ExecutionId::new("turn-1").unwrap();
    let max_text = PromptText::new("a".repeat(PersonWords::MAX_TEXT_BYTES)).unwrap();
    let words = PersonWords::new(turn.clone(), max_text).unwrap();
    assert_eq!(words.turn(), &turn);
    assert_eq!(words.text().len(), PersonWords::MAX_TEXT_BYTES);
    assert_eq!(
        words.payload_bytes(),
        turn.as_str().len() + PersonWords::MAX_TEXT_BYTES
    );

    let too_long = PromptText::new("a".repeat(PersonWords::MAX_TEXT_BYTES + 1)).unwrap();
    assert_eq!(
        PersonWords::new(turn.clone(), too_long),
        Err(ExecutionError::ValueTooLong {
            field: "person's words",
            max_bytes: PersonWords::MAX_TEXT_BYTES,
        })
    );

    let message = UserMessage::text_only(PromptText::new("hello").unwrap());
    assert!(message.person_words().is_empty());
    let most: Vec<_> = (0..UserMessage::MAX_PERSON_WORDS)
        .map(|n| {
            PersonWords::new(
                ExecutionId::new(format!("turn-{n}")).unwrap(),
                PromptText::new(format!("message {n}")).unwrap(),
            )
            .unwrap()
        })
        .collect();
    let carrying = message.clone().passing_on(most.clone()).unwrap();
    assert_eq!(carrying.person_words(), most.as_slice());

    let mut heavy = most[1..].to_vec();
    heavy.push(words.clone());
    assert_eq!(
        message.clone().passing_on(heavy),
        Err(ExecutionError::ValueTooLong {
            field: "person's words",
            max_bytes: UserMessage::MAX_PERSON_WORDS_BYTES,
        })
    );
    let alone = message.clone().passing_on(vec![words.clone()]).unwrap();
    assert_eq!(alone.person_words(), std::slice::from_ref(&words));

    let mut over = most;
    over.push(words);
    assert_eq!(
        message.passing_on(over),
        Err(ExecutionError::TooManyValues {
            field: "person's words",
            max: UserMessage::MAX_PERSON_WORDS,
        })
    );
}

#[test]
fn a_view_id_and_version_read_only_the_text_they_write() {
    let id = "0123456789abcdef0123456789abcdef";
    let view = ViewId::read(id).unwrap();
    assert_eq!(view.to_string(), id);
    assert_eq!(id.len(), ViewId::TEXT_BYTES);
    assert_eq!(
        ViewId::from_bytes([0xab; 16]).to_string(),
        "ab".repeat(16),
        "the bytes are written in their own order"
    );
    for text in ["", "0123", &id.to_uppercase()] {
        assert_eq!(ViewId::read(text), None, "{text:?}");
    }

    let version = ViewVersion::new(3, 1).unwrap();
    assert_eq!((version.revision(), version.opening()), (3, 1));
    assert_eq!(ViewVersion::read("3.1"), Some(version));
    assert_eq!(
        ViewVersion::new(0, 1),
        Err(ExecutionError::InvalidViewReference)
    );
    for text in ["", "3", "x.1", "3.x", "0.1", "03.1", "3.+1", "3.1.1"] {
        assert_eq!(ViewVersion::read(text), None, "{text:?}");
    }
    let last = ViewVersion::new(u32::MAX, u32::MAX).unwrap();
    assert_eq!(last.to_string().len(), ViewVersion::MAX_TEXT_BYTES);
}

#[test]
fn a_message_carries_the_press_that_sent_it() {
    let view = ViewId::from_bytes([7; 16]);
    let version = ViewVersion::new(2, 0).unwrap();
    let press = ViewPress::new(view, version, "send_it-2").unwrap();
    assert_eq!(press.view(), view);
    assert_eq!(press.version(), version);
    assert_eq!(press.action(), "send_it-2");
    let longest = "a".repeat(ViewPress::MAX_ACTION_BYTES);
    assert!(ViewPress::is_action(&longest));
    for action in ["", "Send", "send it", &format!("{longest}a")] {
        assert_eq!(
            ViewPress::new(view, version, action),
            Err(ExecutionError::InvalidViewReference),
            "{action:?}"
        );
    }

    assert_eq!(press.words(), None);
    let changed = press.clone().showing(Some("Later today")).unwrap();
    assert_eq!(changed.words(), Some("Later today"));
    assert_ne!(changed, press);
    assert_eq!(changed.showing(None), Ok(press.clone()));
    let most = "a".repeat(ViewPress::MAX_WORDS_BYTES);
    assert!(press.clone().showing(Some(&most)).is_ok());
    for words in ["", " \n", &format!("{most}a")] {
        assert_eq!(
            press.clone().showing(Some(words)),
            Err(ExecutionError::InvalidViewReference)
        );
    }

    let typed = UserMessage::text_only(PromptText::new("Send it").unwrap());
    assert_eq!(typed.press(), None);
    let pressed = typed.clone().pressing(Some(press.clone()));
    assert_eq!(pressed.press(), Some(&press));
    assert_ne!(pressed, typed);
    assert_eq!(pressed.pressing(None), typed);
}

#[test]
fn spec_dset_012_an_answered_ask_keeps_what_was_asked_and_refuses_what_no_ask_has() {
    let id = "0123456789abcdef0123456789abcdef";
    let day = ["Saturday", " Sunday "];
    let answered = AnsweredAsk::new(id, " Which day? ", day, Some(1)).unwrap();
    assert_eq!(answered.ask(), id);
    assert_eq!(answered.question(), "Which day?");
    assert_eq!(
        answered.options().collect::<Vec<_>>(),
        ["Saturday", "Sunday"]
    );
    assert_eq!(answered.picked(), Some(1));
    let question = "q".repeat(AnsweredAsk::MAX_QUESTION_BYTES + 1);
    let option = "o".repeat(AnsweredAsk::MAX_OPTION_BYTES + 1);
    for refused in [
        AnsweredAsk::new("12", "Which day?", day, None),
        AnsweredAsk::new(&id.to_uppercase(), "Which day?", day, None),
        AnsweredAsk::new(id, " ", day, None),
        AnsweredAsk::new(id, &question, day, None),
        AnsweredAsk::new(id, "Which day?", ["Saturday", &option], None),
        AnsweredAsk::new(id, "Which day?", ["Saturday", ""], None),
        AnsweredAsk::new(id, "Which day?", [], None),
        AnsweredAsk::new(id, "Which day?", ["a", "b", "c", "d", "e"], None),
        AnsweredAsk::new(id, "Which day?", day, Some(2)),
    ] {
        assert_eq!(refused, Err(ExecutionError::InvalidAnsweredAsk));
    }
}

#[test]
fn a_message_names_every_string_its_chat_shows() {
    let words = PersonWords::new(
        ExecutionId::new("turn-1").unwrap(),
        PromptText::new("Keep the old names").unwrap(),
    )
    .unwrap();
    let ask = ArtifactAsk::new(
        "0123456789abcdef0123456789abcdef",
        1,
        Some("the second row"),
        None,
    )
    .unwrap();
    let message = UserMessage::new(
        Some(PromptText::new("Look at these").unwrap()),
        vec![],
        vec![file("/notes/plan.md")],
        vec![upload("report.pdf", 12).unwrap()],
    )
    .unwrap()
    .passing_on(vec![words])
    .unwrap()
    .asking(Some(ask))
    .pressing(Some(
        ViewPress::new(
            ViewId::from_bytes([7; 16]),
            ViewVersion::new(1, 0).unwrap(),
            "send",
        )
        .unwrap()
        .showing(Some("Later today"))
        .unwrap(),
    ))
    .answering(Some(
        AnsweredAsk::new(&"a".repeat(32), "Which day?", ["Saturday", "Sunday"], None).unwrap(),
    ));
    assert_eq!(
        message.written_texts().collect::<Vec<_>>(),
        [
            "Look at these",
            "Later today",
            "Which day?",
            "Saturday",
            "Sunday",
            "turn-1",
            "Keep the old names",
            "the second row",
            "/notes/plan.md",
            "report.pdf",
            "application/pdf",
        ]
    );
}
