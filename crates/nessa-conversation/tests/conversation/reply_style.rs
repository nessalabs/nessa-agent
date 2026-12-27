use super::{ReplyStyle, ReplyStyleSettings, RoleStyles, StyleRole, MAX_REPLY_STYLE_BYTES};
use crate::domain::{ChannelId, SettingsScope};

fn channel() -> SettingsScope {
    SettingsScope::Channel(ChannelId::new("ch_aaaaaaaaaa").unwrap())
}

#[test]
fn nothing_chosen_is_the_plain_style_for_each_role() {
    let settings = ReplyStyleSettings::new(channel(), RoleStyles::default(), RoleStyles::default());
    for role in StyleRole::ALL {
        assert_eq!(settings.effective(role), ReplyStyle::Plain);
    }
    let coordinator = ReplyStyle::Plain
        .instructions(StyleRole::Coordinator)
        .unwrap();
    let thread = ReplyStyle::Plain.instructions(StyleRole::Thread).unwrap();
    assert!(coordinator.starts_with("How to write to the person:"));
    assert!(coordinator.contains("Be very short"));
    assert!(thread.contains("name the files"));
    assert!(!thread.contains("Be very short"));
}

#[test]
fn a_channel_choice_replaces_the_nessa_level_for_its_role_only() {
    let nessa = RoleStyles::default().with(StyleRole::Thread, ReplyStyle::custom("Terse."));
    let own = RoleStyles::default().with(StyleRole::Coordinator, Some(ReplyStyle::Off));
    let settings = ReplyStyleSettings::new(channel(), nessa, own);
    assert_eq!(settings.effective(StyleRole::Coordinator), ReplyStyle::Off);
    assert_eq!(
        settings.effective(StyleRole::Thread),
        ReplyStyle::custom("Terse.").unwrap()
    );
    assert_eq!(ReplyStyle::Off.instructions(StyleRole::Thread), None);
}

#[test]
fn clearing_a_channel_choice_inherits_again() {
    let own = RoleStyles::default().with(StyleRole::Thread, Some(ReplyStyle::Off));
    let cleared = own.with(StyleRole::Thread, None);
    let settings = ReplyStyleSettings::new(channel(), RoleStyles::default(), cleared);
    assert_eq!(settings.effective(StyleRole::Thread), ReplyStyle::Plain);
}

#[test]
fn a_global_read_has_no_channel_choices() {
    let own = RoleStyles::default().with(StyleRole::Thread, Some(ReplyStyle::Off));
    let settings = ReplyStyleSettings::new(SettingsScope::Global, RoleStyles::default(), own);
    assert_eq!(settings.channel(), &RoleStyles::default());
    assert_eq!(settings.effective(StyleRole::Thread), ReplyStyle::Plain);
}

#[test]
fn custom_text_is_trimmed_and_bounded() {
    assert_eq!(
        ReplyStyle::custom("  Be brief.  "),
        ReplyStyle::custom("Be brief.")
    );
    assert_eq!(
        ReplyStyle::custom("  Be brief.  ").and_then(|style| style.instructions(StyleRole::Thread)),
        Some("Be brief.".to_owned())
    );
    assert_eq!(ReplyStyle::custom("   "), None);
    assert!(ReplyStyle::custom(&"a".repeat(MAX_REPLY_STYLE_BYTES)).is_some());
    assert_eq!(
        ReplyStyle::custom(&"a".repeat(MAX_REPLY_STYLE_BYTES + 1)),
        None
    );
    assert_eq!(
        StyleRole::parse("coordinator"),
        Some(StyleRole::Coordinator)
    );
    assert_eq!(StyleRole::parse("owner"), None);
}

#[test]
fn a_coordinator_answers_itself_continues_a_thread_or_starts_one() {
    let job = StyleRole::Coordinator.job().unwrap();
    for rule in [
        "shows the person only what you post with post_message",
        "When the person writes, answer with a post",
        "post nothing",
        "answer yourself, and start no thread",
        "look first: list_threads shows this project's threads",
        "read_transcript with a threadId",
        "continue that thread with send_message",
        "do not do it yourself: start a thread with create_thread",
        "Pass on what the person asked in their own words, with attach",
        "Only in a turn the person started can you start, wait for, stop or close threads",
        "never say the person asked for it or agreed to it",
    ] {
        assert!(job.contains(rule), "missing: {rule}");
    }
}
