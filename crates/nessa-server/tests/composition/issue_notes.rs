use super::*;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_issues::application::{IssueFuture, OpenLead, Reowed};
use nessa_issues::domain::{CommentBody, IssueNumber};
use nessa_issues::infrastructure::{
    cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
};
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
fn a_note_carries_only_the_persons_words_when_they_fit() {
    assert_eq!(
        note_text(&row("Please use the Safari path.")),
        "Please use the Safari path."
    );
}

#[test]
fn a_long_comment_is_cut_to_fit_a_note_and_says_it_was_cut() {
    let body = "é".repeat(CommentBody::MAX_BYTES / 2);
    let text = note_text(&row(&body));
    assert!(text.len() <= NoteText::MAX_BYTES);
    assert!(NoteText::new(text.clone()).is_ok());
    assert!(text.ends_with("[Cut here. The whole comment is on the issue.]"));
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
    due: Vec<OutboxRow>,
    crashes_on: Option<EntryId>,
    reowed: Mutex<Vec<EntryId>>,
    deferred: Mutex<Vec<(EntryId, i64)>>,
}

impl NoteOutbox for Leads {
    fn due(&self, _: i64, _: usize) -> IssueFuture<'_, Vec<OutboxRow>> {
        Box::pin(async { Ok(self.due.clone()) })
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
    fn reowe(&self, entry: EntryId, _: i64) -> IssueFuture<'_, Reowed> {
        assert_ne!(self.crashes_on.as_ref(), Some(&entry));
        self.reowed.lock().unwrap().push(entry);
        Box::pin(async { Ok(Reowed::Unchanged) })
    }
    fn settle(&self, _: EntryId, _: AssignmentId, _: OutboxState) -> IssueFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn defer(&self, entry: EntryId, at: i64, now: i64) -> IssueFuture<'_, ()> {
        self.deferred.lock().unwrap().push((entry, at - now));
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

#[tokio::test]
async fn spec_keptjob_005_a_note_that_crashes_is_put_off_and_the_next_is_done() {
    let bad = OutboxRow {
        state: OutboxState::Recall,
        ..row("one")
    };
    let good = OutboxRow {
        entry: EntryId::new("ent_0123456789abcdef0123456789abcde0").unwrap(),
        ..bad.clone()
    };
    let outbox = Arc::new(Leads {
        due: vec![bad.clone(), good.clone()],
        crashes_on: Some(bad.entry.clone()),
        ..Leads::default()
    });
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3"));
    let issues = Arc::new(IssuesService::new(
        Arc::new(store.unwrap()),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    ));
    let notes = IssueNotes::new(outbox.clone(), issues);

    assert_eq!(notes.pass().await, 2);
    assert_eq!(*outbox.reowed.lock().unwrap(), [good.entry]);
    assert_eq!(*outbox.deferred.lock().unwrap(), [(bad.entry, backoff(0))]);
}
