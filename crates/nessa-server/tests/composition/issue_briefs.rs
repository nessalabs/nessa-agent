use super::*;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_issues::domain::{
    AssignmentId, Description, IssueId, IssueNumber, Owner, ThreadId, Title,
};

fn row(description: &str, assignment: i64) -> BriefRow {
    BriefRow {
        assignment: AssignmentId(assignment),
        owner: Owner::new(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
        ),
        issue: IssueId::new("iss_0123456789abcdef0123456789abcdef").unwrap(),
        number: IssueNumber::new(7).unwrap(),
        thread: ThreadId::new("11111111-1111-4111-8111-111111111111").unwrap(),
        title: Title::new("Spin up chat in Boat").unwrap(),
        description: Description::new(description).unwrap(),
        attempts: 0,
        generation: 0,
    }
}

#[test]
fn a_brief_names_the_issue_carries_its_text_and_the_tools() {
    let text = brief_text(&row("Check the current setup.", 1));
    assert!(text.starts_with("You lead issue #7 (iss_0123456789abcdef0123456789abcdef)."));
    assert!(text.contains("# Spin up chat in Boat\n\nCheck the current setup."));
    assert!(text.contains("read_issue"));
    assert!(!text.contains("[Cut."));
}

#[test]
fn a_long_description_is_cut_to_fit_one_message() {
    let body = "é".repeat(Description::MAX_BYTES / 2);
    let text = brief_text(&row(&body, 1));
    assert!(text.len() <= MAX_TEXT_BYTES);
    assert!(text.contains("[Cut. read_issue has the whole description.]"));
    assert!(text.ends_with("when it is ready."));
    assert_eq!(text, brief_text(&row(&body, 1)));
}

#[test]
fn one_assignment_keeps_one_request_and_turn_and_another_gets_its_own() {
    let first = send_key(&row("a", 1));
    let again = send_key(&row("edited since", 1));
    let other = send_key(&row("a", 2));
    let renewed = send_key(&BriefRow {
        generation: 1,
        ..row("a", 1)
    });
    assert_eq!(first.request, again.request);
    assert_eq!(first.execution, again.execution);
    assert_ne!(first.request, other.request);
    assert_ne!(first.execution, other.execution);
    assert_ne!(first.request, renewed.request);
    assert_ne!(first.execution, renewed.execution);
    assert!(first.request.len() <= 256);
    assert!(uuid::Uuid::parse_str(&first.execution).is_ok());
}

#[test]
fn only_a_dispatch_counts_as_taken_and_a_spent_request_is_read_from_the_record() {
    let failed = |error| Err::<(), _>(MutationFailure::Target(error));
    assert_eq!(
        sent(&Ok::<(), MutationFailure<ConversationError>>(()), true),
        Settled::Taken
    );
    assert_eq!(
        sent(&Ok::<(), MutationFailure<ConversationError>>(()), false),
        Settled::Spent
    );
    assert_eq!(
        sent(&Err::<(), _>(MutationFailure::Conflict), false),
        Settled::Spent
    );
    assert_eq!(
        sent(&failed(ConversationError::UnavailableAfterSave), false),
        Settled::Spent
    );
    assert_eq!(
        sent(&failed(ConversationError::NotFound), false),
        Settled::Dead
    );
    assert_eq!(
        sent(&failed(ConversationError::Deleted), false),
        Settled::Dead
    );
    assert_eq!(
        sent(&failed(ConversationError::Revoked), false),
        Settled::Dead
    );
    assert_eq!(
        sent(&failed(ConversationError::Unavailable), false),
        Settled::Later
    );
}

#[test]
fn backoff_doubles_and_stops_at_five_minutes() {
    assert_eq!(backoff(0), 2_000);
    assert_eq!(backoff(1), 4_000);
    assert_eq!(backoff(30), MAX_BACKOFF_MS);
}

#[test]
fn a_lead_thread_is_named_after_its_issue_on_one_line_within_a_title() {
    let short = Title::new("Spin up chat in Boat").unwrap();
    assert_eq!(lead_title(&short), "Spin up chat in Boat");
    let long = Title::new(
        "Lets check what the current setup is to spin up chat in boat and how simple it is",
    )
    .unwrap();
    let named = lead_title(&long);
    assert_eq!(named.chars().count(), ConversationTitle::MAX_CHARS);
    assert!(named.ends_with('…'));
    assert!(ConversationTitle::new(&named).is_ok());
    let spaced = Title::new("Two   spaces\tand a tab").unwrap();
    assert_eq!(lead_title(&spaced), "Two spaces and a tab");
    assert!(!lead_title(&short).contains("iss_"));
    let exact = Title::new(&"a".repeat(ConversationTitle::MAX_CHARS)).unwrap();
    assert_eq!(lead_title(&exact), "a".repeat(ConversationTitle::MAX_CHARS));
}
