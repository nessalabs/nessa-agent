use async_trait::async_trait;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, StepAgents, StepPick};
use nessa_conversation_core::step_agents::Step;

use crate::step_agents::{StepAgentChoices, StepsFailed};

#[async_trait]
pub trait StepAgentsHarness: Sync {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller;

    fn steps(&self) -> &dyn StepAgentChoices;

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId;

    fn other(&self) -> StepPick;

    fn not_offered(&self) -> StepPick;

    fn changed_by(&self) -> Vec<ConversationCaller>;
}

pub async fn step_agents_contract(harness: &dyn StepAgentsHarness) {
    a_pick_is_kept_until_it_is_taken_back(harness).await;
    a_pick_that_cannot_start_changes_nothing(harness).await;
    a_channel_that_is_not_theirs_is_not_found(harness).await;
}

fn picks(steps: &StepAgents) -> Vec<Option<StepPick>> {
    steps
        .steps()
        .iter()
        .map(|step| step.picked.clone())
        .collect()
}

async fn a_pick_is_kept_until_it_is_taken_back(harness: &dyn StepAgentsHarness) {
    let owner = harness.person("person", "keep");
    let channel = harness.channel(&owner).await;
    let choices = harness.steps();
    let before = harness.changed_by().len();
    let fresh = choices
        .read(owner.clone(), channel.clone())
        .await
        .expect("reads");
    assert_eq!(
        fresh
            .steps()
            .iter()
            .map(|step| step.step)
            .collect::<Vec<_>>(),
        Step::ALL
    );
    assert_eq!(picks(&fresh), vec![None; Step::ALL.len()]);
    assert!(fresh
        .steps()
        .iter()
        .all(|step| step.used.is_some() && step.used == step.suggested));

    let other = harness.other();
    for _ in 0..2 {
        let kept = choices
            .choose(
                owner.clone(),
                channel.clone(),
                vec![Step::Planning, Step::Docs],
                Some(other.clone()),
            )
            .await
            .expect("keeps");
        assert_eq!(
            picks(&kept),
            [Some(other.clone()), None, None, None, Some(other.clone())]
        );
        assert_eq!(kept.steps()[0].used, Some(other.clone()));
        let read = choices.read(owner.clone(), channel.clone()).await;
        assert_eq!(read, Ok(kept));
    }
    let back = choices
        .choose(owner.clone(), channel.clone(), Step::ALL.to_vec(), None)
        .await;
    assert_eq!(back, Ok(fresh));
    assert_eq!(harness.changed_by()[before..], [owner.clone(), owner]);
}

async fn a_pick_that_cannot_start_changes_nothing(harness: &dyn StepAgentsHarness) {
    let owner = harness.person("person", "refuse");
    let channel = harness.channel(&owner).await;
    let choices = harness.steps();
    let before = harness.changed_by().len();
    let fresh = choices.read(owner.clone(), channel.clone()).await;
    let refused = choices
        .choose(
            owner.clone(),
            channel.clone(),
            vec![Step::Work],
            Some(harness.not_offered()),
        )
        .await;
    assert_eq!(refused, Err(StepsFailed::NotOffered));
    assert_eq!(choices.read(owner, channel).await, fresh);
    assert_eq!(harness.changed_by().len(), before);
}

async fn a_channel_that_is_not_theirs_is_not_found(harness: &dyn StepAgentsHarness) {
    let owner = harness.person("person", "own");
    let other = harness.person("other", "take");
    let channel = harness.channel(&owner).await;
    let nowhere = ChannelId::new("ch_aaaaaaaaaa").expect("an id");
    let default = ChannelId::new(ChannelId::DEFAULT).expect("an id");
    let choices = harness.steps();
    let before = harness.changed_by().len();
    for (by, channel) in [(&other, &channel), (&owner, &nowhere), (&owner, &default)] {
        let read = choices.read(by.clone(), channel.clone()).await;
        assert_eq!(read, Err(StepsFailed::ChannelNotFound));
        let chose = choices
            .choose(
                by.clone(),
                channel.clone(),
                vec![Step::Work],
                Some(harness.other()),
            )
            .await;
        assert_eq!(chose, Err(StepsFailed::ChannelNotFound));
    }
    assert_eq!(harness.changed_by().len(), before);
}
