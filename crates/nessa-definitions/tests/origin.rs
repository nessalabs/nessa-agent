use nessa_definitions::domain::{Origin, MAX_ORIGIN_BYTES};

#[test]
fn spec_defs_025_an_origin_is_told_plainly_and_without_sign_in() {
    let read = |written: &str| Origin::read(written).map(|origin| origin.as_str().to_owned());
    for (written, told) in [
        ("cloudflare/skills", "cloudflare/skills"),
        ("docs.example.com", "docs.example.com"),
        (
            "https://me:secret@gitlab.com/team/skills.git?token=1#x",
            "gitlab.com/team/skills",
        ),
        ("ssh://git@host.example:22/a/b", "host.example/a/b"),
        ("git@gitlab.com:team/skills.git", "gitlab.com/team/skills"),
        ("git@github.com:cloudflare/skills.git", "cloudflare/skills"),
        ("https://GitHub.com/acme/.claude", "acme/.claude"),
        ("https://git.sr.ht/~me/skills", "git.sr.ht/~me/skills"),
        (" https://example.com/packs/ ", "example.com/packs"),
    ] {
        assert_eq!(read(written).as_deref(), Some(told), "{written}");
    }
    let long = "a".repeat(MAX_ORIGIN_BYTES + 1);
    for written in [
        "",
        "/home/dana/skills",
        "../skills",
        "~/skills",
        r"C:\skills",
        "a b/c",
        "a//b",
        "a/../b",
        "./skills",
        "a\u{7}/b",
        &long,
    ] {
        assert_eq!(read(written), None, "{written}");
    }
    assert!(Origin::read(&long[1..]).is_some());
}
