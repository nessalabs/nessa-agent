use super::*;

#[test]
fn a_path_stays_inside_the_folder() {
    assert_eq!(folder_path("").unwrap(), Vec::<&str>::new());
    assert_eq!(
        folder_path("src/./main.rs").unwrap(),
        vec!["src", "main.rs"]
    );
    assert_eq!(folder_path("/etc/passwd"), Err(PathRefusal::Outside));
    assert_eq!(folder_path("src/../../x"), Err(PathRefusal::Outside));
    assert_eq!(folder_path("C:\\x"), Err(PathRefusal::Outside));
}

#[test]
fn secrets_are_never_read() {
    for path in [
        ".env",
        ".env.local",
        "a/.git/config",
        ".git-credentials",
        ".kube/config",
        ".config/gh/hosts.yml",
        "keys/id_ed25519",
        "cert.PEM",
        ".ssh/x",
        "deploy/credentials",
        "infra/terraform.tfstate",
        "infra/prod.tfvars",
        "secrets.yaml",
        "gcp/service-account.json",
    ] {
        assert_eq!(folder_path(path), Err(PathRefusal::Secret), "{path}");
    }
    assert!(folder_path("src/environment.rs").is_ok());
    assert!(folder_path("docs/keys.md").is_ok());
}

#[test]
fn a_clip_is_bounded_cut_on_a_character_and_says_where_the_next_page_starts() {
    let long = "é".repeat(MAX_ANSWER_BYTES);
    let first = clip(&long, 0);
    assert!(first.text.len() <= MAX_ANSWER_BYTES);
    let next = first.next.unwrap();
    assert_eq!(next, first.text.len());
    let second = clip(&long, next);
    assert_eq!(format!("{}{}", first.text, second.text), long);
    assert_eq!(second.next, None);
    assert!(clip(&long, 1).text.starts_with('é'));
    assert_eq!(
        clip("abc", 9),
        Page {
            text: String::new(),
            next: None
        }
    );
}

#[test]
fn an_answer_is_bounded_as_voice_read_result_is() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    let text = &schema["$defs"]["VoiceCallToolResult"]["properties"]["text"];
    assert_eq!(text["x-utf8MaxBytes"], MAX_ANSWER_BYTES);
}

#[test]
fn a_turn_too_long_for_the_brief_is_cut_to_fit() {
    let cut = one_line_cut(&"é".repeat(MAX_BRIEF_CHAT_BYTES), MAX_BRIEF_CHAT_BYTES);
    assert!(cut.len() <= MAX_BRIEF_CHAT_BYTES && cut.ends_with('…'));
}

#[test]
fn binary_is_not_text() {
    assert_eq!(text(b"fine"), Some("fine"));
    assert_eq!(text(b"a\0b"), None);
    let late_nul: Vec<u8> = [b'a'; 9000].into_iter().chain([0]).collect();
    assert!(text(&late_nul).is_some());
    assert_eq!(text(&[0xff, 0xfe]), None);
}

#[test]
fn a_diff_says_what_was_removed_and_added() {
    assert_eq!(line_diff("a\nb\nc", "a\nB\nc").unwrap(), "…\n-b\n+B\n…");
    assert_eq!(line_diff("", "x").unwrap(), "+x");
    assert_eq!(line_diff("x", "").unwrap(), "-x");
    let long = "line\n".repeat(MAX_DIFF_LINES + 1);
    assert_eq!(
        line_diff(&long, "line"),
        None,
        "a long file is not shown as all added"
    );
}

#[test]
fn a_turn_longer_than_one_answer_says_the_rest_is_not_shown() {
    let cut = turn_cut(&"é".repeat(MAX_ANSWER_BYTES));
    assert!(cut.len() <= MAX_ANSWER_BYTES);
    assert!(cut.ends_with("(This turn is longer than one answer; the rest is not shown.)"));
}
