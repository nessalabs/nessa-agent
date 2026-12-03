use super::*;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_issues::application::{IssueFuture, OpenLead, Reowed};
use nessa_issues::domain::{CommentBody, IssueNumber};
use std::sync::Mutex;

fn row(body: &str) -> OutboxRow {
    OutboxRow {
        entry: EntryId::new("ent_0123456789abcdef0123456789abcdef").unwrap(),
        owner: Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
        ),
        issue: IssueId::new("iss_0123456789abcdef0123456789abcdef").unwrap(),
        number: IssueNumber::new(7).unwrap(),
        assignment: AssignmentId(42),
        thread: ThreadId::new("11111111-1111-4111-8111-111111111111").unwrap(),
        actor_principal: PrincipalId::new("person").unwrap(),
        actor_surface: "desktop".into(),
        body: CommentBody::new(body).unwrap(),
        state: OutboxState::Owed,
        attempts: 0,
        tried: false,
        next_attempt_at: 0,
        updated_at: 0,
    }
}

#[test]
fn a_mark_names_the_issue_the_comment_and_the_lead_and_reads_back() {
    let mark = IssueMark::of(&row("hi"));
    let host = mark.mark().unwrap();
    assert_eq!(host.kind(), "issue");
    assert!(host.key().len() <= HostMark::MAX_KEY_BYTES);
    assert_eq!(IssueMark::parse(&host), Some(mark));
    assert_eq!(
        IssueMark::parse(&HostMark::new("other", host.key()).unwrap()),
        None
    );
    let extra = HostMark::new("issue", format!("{}/x", host.key())).unwrap();
    assert_eq!(IssueMark::parse(&extra), None);
}

#[test]
fn a_note_carries_the_comment_whole_when_it_fits() {
    let text = note_text(&row("Please use the Safari path."));
    assert!(text.starts_with("Your person commented on issue #7 (iss_"));
    assert!(text.ends_with("Please use the Safari path."));
    assert!(!text.contains("read_text"));
}

#[test]
fn a_long_comment_is_cut_to_fit_a_note_and_points_at_read_text() {
    let body = "é".repeat(CommentBody::MAX_BYTES / 2);
    let text = note_text(&row(&body));
    assert!(text.len() <= NoteText::MAX_BYTES);
    assert!(NoteText::new(text.clone()).is_ok());
    assert!(text.ends_with("[Cut. read_text {issueId, entryId} has all of it.]"));
    assert_eq!(text, note_text(&row(&body)));
}

#[test]
fn a_full_pending_queue_waits_and_only_a_conversation_out_of_notes_gives_up() {
    assert_eq!(settled(&Err::<(), _>(HostNoteError::Busy)), Settled::Later);
    assert_eq!(
        settled(&Err::<(), _>(HostNoteError::RateLimited)),
        Settled::Later
    );
    assert_eq!(settled(&Err::<(), _>(HostNoteError::Full)), Settled::Owed);
    assert_eq!(
        settled(&Err::<(), _>(HostNoteError::Conversation(
            ConversationError::Deleted
        ))),
        Settled::Dead
    );
    assert_eq!(settled(&Ok::<(), HostNoteError>(())), Settled::Left);
}

#[test]
fn backoff_doubles_and_stops_at_five_minutes() {
    assert_eq!(backoff(0), 5_000);
    assert_eq!(backoff(1), 10_000);
    assert_eq!(backoff(30), MAX_BACKOFF_MS);
}

#[derive(Default)]
struct Leads {
    open: Mutex<Vec<(i64, String)>>,
    broken: bool,
}

impl NoteOutbox for Leads {
    fn due(&self, _: i64, _: usize) -> IssueFuture<'_, Vec<OutboxRow>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn left_before(&self, _: i64, _: usize) -> IssueFuture<'_, Vec<OutboxRow>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn mark_tried(&self, _: EntryId, _: AssignmentId) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn mark_left(&self, _: EntryId, _: AssignmentId, _: i64) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn mark_dead(&self, _: EntryId, _: AssignmentId, _: i64) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn reopen(&self, _: EntryId, _: AssignmentId, _: i64) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn reowe(&self, _: EntryId, _: i64) -> IssueFuture<'_, Reowed> {
        Box::pin(async { Ok(Reowed::Unchanged) })
    }
    fn settle(&self, _: EntryId, _: AssignmentId, _: OutboxState) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn defer(&self, _: EntryId, _: i64, _: i64) -> IssueFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn lead_open(&self, assignment: AssignmentId, thread: ThreadId) -> IssueFuture<'_, bool> {
        let open = self
            .open
            .lock()
            .unwrap()
            .iter()
            .any(|(id, held)| AssignmentId(*id) == assignment && held == thread.as_str());
        let broken = self.broken;
        Box::pin(async move {
            if broken {
                Err(nessa_issues::application::StoreError::Unavailable)
            } else {
                Ok(open)
            }
        })
    }
    fn open_leads(&self, _: AssignmentId, _: usize) -> IssueFuture<'_, Vec<OpenLead>> {
        Box::pin(async { Ok(Vec::new()) })
    }
}

fn mark(assignment: i64) -> HostMark {
    let mut row = row("hi");
    row.assignment = AssignmentId(assignment);
    IssueMark::of(&row).mark().unwrap()
}

#[tokio::test]
async fn the_gate_allows_the_open_lead_withdraws_an_ended_one_and_leaves_others_waiting() {
    let leads = Arc::new(Leads::default());
    leads
        .open
        .lock()
        .unwrap()
        .push((2, "11111111-1111-4111-8111-111111111111".into()));
    let gate = IssueNoteGate {
        outbox: leads.clone(),
    };
    let conversation = ConversationId::new("11111111-1111-4111-8111-111111111111").unwrap();
    let foreign = HostMark::new("other", "anything").unwrap();
    let marks = [mark(1), mark(2), foreign];
    let verdicts = gate.check(&conversation, &marks).await.unwrap();
    assert_eq!(verdicts.allowed, vec![mark(2)]);
    assert_eq!(verdicts.withdrawn, vec![mark(1)]);

    let other = ConversationId::new("22222222-2222-4222-8222-222222222222").unwrap();
    let verdicts = gate.check(&other, &[mark(2)]).await.unwrap();
    assert_eq!(verdicts.withdrawn, vec![mark(2)]);

    let gate = IssueNoteGate {
        outbox: Arc::new(Leads {
            broken: true,
            ..Leads::default()
        }),
    };
    let verdicts = gate.check(&conversation, &[mark(2)]).await.unwrap();
    assert_eq!(verdicts, HostNoteVerdicts::default());
}
