use super::store::{failed, unreadable, LocalIssueStore};
use crate::application::{BriefRow, BriefState, IssueFuture, LeadBriefs, StoreError};
use crate::domain::{AssignmentId, Description, IssueId, IssueNumber, Owner, ThreadId, Title};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_local_database::rusqlite::{params, OptionalExtension};

type Raw = (
    i64,
    String,
    String,
    String,
    i64,
    String,
    String,
    String,
    i64,
    i64,
);

fn decode(raw: Raw) -> Result<BriefRow, StoreError> {
    let (
        assignment,
        organization,
        owner,
        issue,
        number,
        thread,
        title,
        description,
        attempts,
        generation,
    ) = raw;
    Ok(BriefRow {
        assignment: AssignmentId(assignment),
        owner: Owner::new(
            OrganizationId::new(organization).map_err(|_| unreadable("brief owner"))?,
            PrincipalId::new(owner).map_err(|_| unreadable("brief owner"))?,
        ),
        issue: IssueId::new(&issue).map_err(|_| unreadable("brief issue"))?,
        number: u32::try_from(number)
            .ok()
            .and_then(|number| IssueNumber::new(number).ok())
            .ok_or_else(|| unreadable("brief number"))?,
        thread: ThreadId::new(&thread).map_err(|_| unreadable("brief thread"))?,
        title: Title::new(&title).map_err(|_| unreadable("brief title"))?,
        description: Description::new(&description).map_err(|_| unreadable("brief description"))?,
        attempts: u32::try_from(attempts).unwrap_or(u32::MAX),
        generation: u32::try_from(generation).map_err(|_| unreadable("brief generation"))?,
    })
}

impl LeadBriefs for LocalIssueStore {
    fn due_briefs(&self, now: i64, count: usize) -> IssueFuture<'_, Vec<BriefRow>> {
        self.run(move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT b.assignment_id, b.organization_id, b.owner_id, b.issue, i.number, \
                     b.thread, i.title, i.description, b.attempts, b.generation \
                     FROM issue_lead_briefs b JOIN issues i ON i.id = b.issue \
                     WHERE b.state = 'owed' AND b.next_attempt_at <= ?1 \
                     ORDER BY b.next_attempt_at, b.assignment_id LIMIT ?2",
                )
                .map_err(failed)?;
            let rows = statement
                .query_map(
                    params![now, i64::try_from(count).unwrap_or(i64::MAX)],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                            row.get(5)?,
                            row.get(6)?,
                            row.get(7)?,
                            row.get(8)?,
                            row.get(9)?,
                        ))
                    },
                )
                .map_err(failed)?
                .collect::<Result<Vec<Raw>, _>>()
                .map_err(failed)?;
            rows.into_iter().map(decode).collect()
        })
    }

    fn brief_state(&self, assignment: AssignmentId) -> IssueFuture<'_, Option<BriefState>> {
        self.run(move |connection| {
            let state: Option<String> = connection
                .query_row(
                    "SELECT state FROM issue_lead_briefs WHERE assignment_id = ?1",
                    params![assignment.0],
                    |row| row.get(0),
                )
                .optional()
                .map_err(failed)?;
            state
                .map(|state| BriefState::parse(&state).ok_or_else(|| unreadable("brief state")))
                .transpose()
        })
    }

    fn settle_brief(
        &self,
        assignment: AssignmentId,
        to: BriefState,
        now: i64,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_lead_briefs SET state = ?2, updated_at = ?3 \
                     WHERE assignment_id = ?1 AND state = 'owed'",
                    params![assignment.0, to.as_str(), now],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }

    fn defer_brief(&self, assignment: AssignmentId, at: i64, now: i64) -> IssueFuture<'_, ()> {
        self.run(move |connection| {
            connection
                .execute(
                    "UPDATE issue_lead_briefs SET next_attempt_at = ?2, updated_at = ?3, \
                     attempts = attempts + 1 WHERE assignment_id = ?1 AND state = 'owed'",
                    params![assignment.0, at, now],
                )
                .map_err(failed)?;
            Ok(())
        })
    }

    fn renew_brief(
        &self,
        assignment: AssignmentId,
        generation: u32,
        at: i64,
        now: i64,
    ) -> IssueFuture<'_, bool> {
        self.run(move |connection| {
            let changed = connection
                .execute(
                    "UPDATE issue_lead_briefs SET generation = generation + 1, \
                     next_attempt_at = ?3, updated_at = ?4, attempts = attempts + 1 \
                     WHERE assignment_id = ?1 AND state = 'owed' AND generation = ?2",
                    params![assignment.0, generation, at, now],
                )
                .map_err(failed)?;
            Ok(changed == 1)
        })
    }
}
