use super::{admitted_by, counts_payload};
use nessa_protocol::product::generated::MAX_ISSUE_COUNTS_PROJECTS;
use nessa_protocol::product::generated::{product_event, product_method};

fn widest(count: usize) -> Vec<(String, u64)> {
    (0..count)
        .map(|at| (format!("ch_{at:a>10}"), u64::from(u32::MAX)))
        .collect()
}

#[test]
fn the_most_projects_an_owner_can_have_fit_one_counts_frame_whole() {
    let id = "s".repeat(64);
    let payload =
        counts_payload(&id, &widest(MAX_ISSUE_COUNTS_PROJECTS)).expect("the whole list fits");
    assert_eq!(
        payload["projects"].as_array().unwrap().len(),
        MAX_ISSUE_COUNTS_PROJECTS
    );
}

#[test]
fn a_list_longer_than_the_schema_allows_is_never_sent_cut_short() {
    assert!(counts_payload("1", &widest(MAX_ISSUE_COUNTS_PROJECTS + 1)).is_none());
}

#[test]
fn each_issue_feed_event_is_sent_under_the_admission_of_the_method_that_reads_it() {
    for (event, method) in [
        (
            product_event::ISSUE_CHANGED,
            product_method::ISSUE_SUBSCRIBE,
        ),
        (product_event::ISSUE_COUNTS, product_method::ISSUE_SUBSCRIBE),
        (
            product_event::ISSUE_SUBSCRIPTION_ENDED,
            product_method::ISSUE_SUBSCRIBE,
        ),
        (
            product_event::ISSUE_SOURCE_CHANGED,
            product_method::ISSUE_READ_SOURCE,
        ),
        (
            product_event::ISSUE_GITHUB_CHANGED,
            product_method::ISSUE_READ_GITHUB,
        ),
    ] {
        assert_eq!(admitted_by(event), Some(method), "{event}");
    }
    assert_eq!(admitted_by(product_event::CONVERSATION_EVENTS), None);
}
