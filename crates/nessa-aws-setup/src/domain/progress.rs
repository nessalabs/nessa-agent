#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MadeState {
    Working,
    Done,
    Failed,
    Stopped,
    Undoing,
    Undone,
    Kept,
    NotRemoved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Made {
    pub logical_id: String,
    pub kind: String,
    pub state: MadeState,
    pub left: bool,
    pub began_at_ms: u64,
    pub ended_at_ms: Option<u64>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Progress {
    pub made: Vec<Made>,
    pub undoing: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Happened {
    pub stack: bool,
    pub logical_id: String,
    pub kind: String,
    pub status: String,
    pub at_ms: u64,
    pub reason: String,
}

fn cancelled(reason: &str) -> bool {
    reason.starts_with("Resource creation cancelled")
        || reason.starts_with("Resource update cancelled")
}

fn state(event: &Happened, was: Option<MadeState>, undoing: bool) -> Option<MadeState> {
    let status = event.status.as_str();
    if status.ends_with("_FAILED") {
        return Some(match (undoing, cancelled(&event.reason)) {
            (true, _) => MadeState::NotRemoved,
            (false, true) => MadeState::Stopped,
            (false, false) => MadeState::Failed,
        });
    }
    if status == "DELETE_SKIPPED" {
        return Some(MadeState::Kept);
    }
    let ended = status.ends_with("_COMPLETE");
    if !ended && !status.ends_with("_IN_PROGRESS") {
        return None;
    }
    if undoing {
        return Some(if ended {
            MadeState::Undone
        } else {
            MadeState::Undoing
        });
    }
    let old_copy = status.starts_with("DELETE_") && was == Some(MadeState::Done);
    (!old_copy).then_some(if ended {
        MadeState::Done
    } else {
        MadeState::Working
    })
}

pub fn progress(oldest_first: &[Happened]) -> Progress {
    let mut made: Vec<Made> = Vec::new();
    let mut undoing = false;
    for event in oldest_first {
        if event.stack {
            undoing |= event.status.contains("ROLLBACK");
            continue;
        }
        let at = made
            .iter()
            .position(|made| made.logical_id == event.logical_id);
        let Some(next) = state(event, at.map(|at| made[at].state), undoing) else {
            continue;
        };
        let left = matches!(next, MadeState::Kept | MadeState::NotRemoved);
        if let Some(failed) = at.filter(|at| made[*at].state == MadeState::Failed) {
            made[failed].left = left;
            continue;
        }
        let ended =
            (!matches!(next, MadeState::Working | MadeState::Undoing)).then_some(event.at_ms);
        let reason = matches!(next, MadeState::Failed | MadeState::NotRemoved)
            .then(|| event.reason.clone())
            .filter(|reason| !reason.is_empty());
        match at {
            Some(at) => {
                made[at].state = next;
                made[at].left = left;
                made[at].ended_at_ms = ended;
                made[at].reason = reason;
            }
            None => made.push(Made {
                logical_id: event.logical_id.clone(),
                kind: event.kind.clone(),
                state: next,
                left,
                began_at_ms: event.at_ms,
                ended_at_ms: ended,
                reason,
            }),
        }
    }
    Progress { made, undoing }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: &str, status: &str, at_ms: u64, reason: &str) -> Happened {
        Happened {
            stack: id == "Nessa",
            logical_id: id.to_owned(),
            kind: "AWS::Test::Thing".to_owned(),
            status: status.to_owned(),
            at_ms,
            reason: reason.to_owned(),
        }
    }

    fn states(events: &[Happened]) -> Vec<(String, MadeState)> {
        progress(events)
            .made
            .into_iter()
            .map(|made| (made.logical_id, made.state))
            .collect()
    }

    #[test]
    fn spec_awsdep_021_each_resource_keeps_when_it_began_and_ended() {
        let made = progress(&[
            event("Nessa", "CREATE_IN_PROGRESS", 1, "User Initiated"),
            event("Vpc", "CREATE_IN_PROGRESS", 2, ""),
            event("Key", "CREATE_IN_PROGRESS", 3, ""),
            event(
                "Vpc",
                "CREATE_IN_PROGRESS",
                4,
                "Resource creation Initiated",
            ),
            event("Vpc", "CREATE_COMPLETE", 9, ""),
        ])
        .made;
        assert_eq!(made.len(), 2);
        assert_eq!(
            (made[0].state, made[0].began_at_ms, made[0].ended_at_ms),
            (MadeState::Done, 2, Some(9))
        );
        assert_eq!(
            (made[1].state, made[1].began_at_ms, made[1].ended_at_ms),
            (MadeState::Working, 3, None)
        );
    }

    #[test]
    fn spec_awsdep_021_a_failure_keeps_its_reason_while_the_rest_is_undone() {
        let made = progress(&[
            event("Nessa", "CREATE_IN_PROGRESS", 1, ""),
            event("Vpc", "CREATE_IN_PROGRESS", 2, ""),
            event("Vpc", "CREATE_COMPLETE", 3, ""),
            event("Bucket", "CREATE_COMPLETE", 3, ""),
            event("Database", "CREATE_IN_PROGRESS", 4, ""),
            event("Role", "CREATE_IN_PROGRESS", 4, ""),
            event("Key", "CREATE_COMPLETE", 4, ""),
            event("Database", "CREATE_FAILED", 5, "no room in this zone"),
            event("Role", "CREATE_FAILED", 5, "Resource creation cancelled"),
            event("Files", "CREATE_FAILED", 5, "the name is taken"),
            event("Nessa", "ROLLBACK_IN_PROGRESS", 6, "failed: [Database]"),
            event("Database", "DELETE_COMPLETE", 7, ""),
            event("Vpc", "DELETE_IN_PROGRESS", 7, ""),
            event("Vpc", "DELETE_COMPLETE", 8, ""),
            event("Role", "DELETE_IN_PROGRESS", 8, ""),
            event("Bucket", "DELETE_SKIPPED", 8, ""),
            event("Key", "DELETE_FAILED", 9, "it is in use"),
            event("Files", "DELETE_SKIPPED", 9, ""),
        ])
        .made;
        let of = |id: &str| made.iter().find(|made| made.logical_id == id).unwrap();
        assert_eq!(of("Database").state, MadeState::Failed);
        assert_eq!(
            of("Database").reason.as_deref(),
            Some("no room in this zone")
        );
        assert_eq!(of("Database").ended_at_ms, Some(5));
        assert_eq!(of("Vpc").state, MadeState::Undone);
        assert_eq!(of("Role").state, MadeState::Undoing);
        assert_eq!(of("Bucket").state, MadeState::Kept);
        assert!(of("Bucket").left);
        assert_eq!(of("Key").state, MadeState::NotRemoved);
        assert!(of("Key").left);
        assert!(!of("Database").left);
        assert_eq!(of("Files").state, MadeState::Failed);
        assert_eq!(of("Files").reason.as_deref(), Some("the name is taken"));
        assert!(of("Files").left);
        assert_eq!(of("Key").reason.as_deref(), Some("it is in use"));
    }

    #[test]
    fn spec_awsdep_021_clearing_an_old_copy_after_an_update_undoes_nothing() {
        let done = [
            event("Nessa", "UPDATE_IN_PROGRESS", 1, ""),
            event("Gateway", "UPDATE_IN_PROGRESS", 2, ""),
            event("Gateway", "UPDATE_COMPLETE", 3, ""),
            event("Nessa", "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS", 4, ""),
            event("Gateway", "DELETE_IN_PROGRESS", 5, ""),
            event("Gateway", "DELETE_COMPLETE", 6, ""),
            event("Alarm", "DELETE_IN_PROGRESS", 6, ""),
            event("Alarm", "DELETE_COMPLETE", 7, ""),
        ];
        assert_eq!(
            states(&done),
            [
                ("Gateway".to_owned(), MadeState::Done),
                ("Alarm".to_owned(), MadeState::Done)
            ]
        );
        let undone = [
            event("Nessa", "UPDATE_IN_PROGRESS", 1, ""),
            event("Gateway", "UPDATE_COMPLETE", 2, ""),
            event("Nessa", "UPDATE_ROLLBACK_IN_PROGRESS", 3, ""),
            event("Gateway", "UPDATE_COMPLETE", 4, ""),
        ];
        assert_eq!(states(&undone), [("Gateway".to_owned(), MadeState::Undone)]);
        assert!(!progress(&done).undoing);
        assert!(progress(&undone).undoing);
    }
}
