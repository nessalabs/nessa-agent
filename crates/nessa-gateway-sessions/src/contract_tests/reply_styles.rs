use async_trait::async_trait;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, ReplyStyle, StyleRole};

use crate::reply_styles::{ReplyStyleChoices, StylesFailed};

#[async_trait]
pub trait ReplyStylesHarness: Sync {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller;

    fn styles(&self) -> &dyn ReplyStyleChoices;

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId;

    fn changed_by(&self) -> Vec<ConversationCaller>;
}

fn own(text: &str) -> ReplyStyle {
    ReplyStyle::custom(text).expect("a style")
}

pub async fn reply_styles_contract(harness: &dyn ReplyStylesHarness) {
    nothing_chosen_is_plain(harness).await;
    a_channel_follows_nessa_until_it_chooses(harness).await;
    a_choice_is_kept_once_under_who_made_it(harness).await;
    a_channel_that_is_not_theirs_is_not_found(harness).await;
}

async fn nothing_chosen_is_plain(harness: &dyn ReplyStylesHarness) {
    let newcomer = harness.person("newcomer", "read");
    let settings = harness.styles().read(newcomer, None).await.expect("reads");
    assert_eq!(settings.scope().channel(), None);
    for role in [StyleRole::Coordinator, StyleRole::Thread] {
        assert_eq!(settings.nessa().get(role), None);
        assert_eq!(settings.effective(role), ReplyStyle::Plain);
    }
}

async fn a_channel_follows_nessa_until_it_chooses(harness: &dyn ReplyStylesHarness) {
    let owner = harness.person("person", "follow");
    let channel = harness.channel(&owner).await;
    let styles = harness.styles();
    let thread = StyleRole::Thread;
    let choose =
        |at: Option<&ChannelId>, choice| styles.choose(owner.clone(), at.cloned(), thread, choice);

    let nessa = choose(None, Some(ReplyStyle::Off)).await.expect("keeps");
    assert_eq!(nessa.nessa().get(thread), Some(&ReplyStyle::Off));
    let read = styles
        .read(owner.clone(), Some(channel.clone()))
        .await
        .expect("reads");
    assert_eq!(read.scope().channel(), Some(&channel));
    assert_eq!(read.channel().get(thread), None);
    assert_eq!(read.effective(thread), ReplyStyle::Off);
    assert_eq!(read.effective(StyleRole::Coordinator), ReplyStyle::Plain);

    let chose = choose(Some(&channel), Some(own("Short."))).await;
    assert_eq!(chose.expect("keeps").effective(thread), own("Short."));
    let back = choose(Some(&channel), None).await.expect("keeps");
    assert_eq!(back.effective(thread), ReplyStyle::Off);
    let nessa = choose(None, None).await.expect("keeps");
    assert_eq!(nessa.effective(thread), ReplyStyle::Plain);
}

async fn a_choice_is_kept_once_under_who_made_it(harness: &dyn ReplyStylesHarness) {
    let first = harness.person("chooser", "first");
    let again = harness.person("chooser", "again");
    let other = harness.person("neighbour", "read");
    let styles = harness.styles();
    let before = harness.changed_by().len();
    for by in [&first, &again] {
        let kept = styles
            .choose(by.clone(), None, StyleRole::Coordinator, Some(own("Kind.")))
            .await
            .expect("keeps");
        assert_eq!(kept.effective(StyleRole::Coordinator), own("Kind."));
    }
    assert_eq!(harness.changed_by()[before..], [first]);
    let theirs = styles.read(other, None).await.expect("reads");
    assert_eq!(theirs.effective(StyleRole::Coordinator), ReplyStyle::Plain);
}

async fn a_channel_that_is_not_theirs_is_not_found(harness: &dyn ReplyStylesHarness) {
    let owner = harness.person("person", "own");
    let other = harness.person("other", "take");
    let channel = harness.channel(&owner).await;
    let nowhere = ChannelId::new("ch_aaaaaaaaaa").expect("an id");
    let default = ChannelId::new(ChannelId::DEFAULT).expect("an id");
    let styles = harness.styles();
    let before = harness.changed_by().len();
    for (by, channel) in [(&other, &channel), (&owner, &nowhere), (&owner, &default)] {
        let read = styles.read(by.clone(), Some(channel.clone())).await;
        assert_eq!(read, Err(StylesFailed::ChannelNotFound));
        let chose = styles
            .choose(
                by.clone(),
                Some(channel.clone()),
                StyleRole::Thread,
                Some(ReplyStyle::Off),
            )
            .await;
        assert_eq!(chose, Err(StylesFailed::ChannelNotFound));
    }
    assert_eq!(harness.changed_by().len(), before);
}
