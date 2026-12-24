use nessa_cloud_contract::{LimitedUse, LiveRefusal, ReachedLimit, Refusal};

#[test]
fn spec_cloudui_015_a_refusal_and_a_live_one_say_the_same_limit() {
    let same = Some(ReachedLimit {
        limit: LimitedUse::PublishesPerDay,
        allowed: 50,
        used: 49,
        tier_helps: true,
        while_new: false,
        resets_at_ms: Some(86_400_000),
    });
    let refused = Refusal::OverLimit {
        message: String::new(),
        limit: LimitedUse::PublishesPerDay,
        allowed: 50,
        used: 49,
        asked: 2,
        tier_helps: true,
        while_new: false,
        resets_at_ms: Some(86_400_000),
    };
    assert_eq!(refused.reached_limit(), same);
    let live = LiveRefusal::OverLimit {
        message: String::new(),
        limit: LimitedUse::PublishesPerDay,
        allowed: 50,
        used: 49,
        asked: 2,
        tier_helps: true,
        while_new: false,
        resets_at_ms: Some(86_400_000),
    };
    assert_eq!(live.reached_limit(), same);
    let gone = Refusal::NotFound {
        message: String::new(),
    };
    assert_eq!(gone.reached_limit(), None);
}
