use nessa_cloud_contract::{LimitName, LimitedUse, LiveRefusal, ReachedLimit, Refusal};

#[test]
fn spec_cloudui_015_the_older_refusals_say_the_same_limit_and_no_more_than_the_service_did() {
    let same = Some(ReachedLimit {
        limit: LimitedUse::PublishesPerDay,
        allowed: 50,
        used: 50,
        tier_helps: None,
        while_new: None,
        resets_at_ms: Some(86_400_000),
    });
    let refused = Refusal::LimitReached {
        message: String::new(),
        limit: LimitName::PublishesPerDay,
        allowed: 50,
        used: 50,
        asked: 1,
        resets_at_ms: Some(86_400_000),
    };
    assert_eq!(refused.reached_limit(), same);
    let live = LiveRefusal::LimitReached {
        message: String::new(),
        limit: LimitName::PublishesPerDay,
        allowed: 50,
        used: 50,
        asked: 1,
        resets_at_ms: Some(86_400_000),
    };
    assert_eq!(live.reached_limit(), same);
    let too_many = Refusal::NotFound {
        message: String::new(),
    };
    assert_eq!(too_many.reached_limit(), None);
}
