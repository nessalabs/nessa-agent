use crate::domain::{Fact as Holds, Id, LeaveOut, Phase, Refused, There, Trouble};
use nessa_telemetry::Fact;

pub fn standing(phase: Phase, cause: &str) -> Fact {
    Fact::new(match phase {
        Phase::Starting => "copies.starting",
        Phase::On => "copies.started",
        Phase::Stopping => "copies.stopping",
        Phase::Off => "copies.stopped",
    })
    .id("cause", cause)
}

pub fn item(artifact: &Id, holds: &Holds, cause: &str) -> Fact {
    Fact::new(match (holds.trouble, holds.there) {
        (Some(Trouble::Failed { .. }), _) => "copies.copy_failed",
        (Some(Trouble::Full { .. }), _) => "copies.copy_no_room",
        (Some(Trouble::NotRemoved), _) => "copies.copy_remove_failed",
        (None, There::No) => "copies.copy_removed",
        (None, There::Leaving) => "copies.copy_leaving",
        (None, There::Maybe) => "copies.copy_kept",
    })
    .id("artifact", artifact.as_str())
    .id("cause", cause)
}

pub fn saved(artifact: &Id, version: u64) -> Fact {
    Fact::new("copies.copy_saved")
        .id("artifact", artifact.as_str())
        .number("change", version)
}

pub fn choice(wish: &LeaveOut) -> Fact {
    Fact::new(if wish.left_out {
        "copies.artifact_left_out"
    } else {
        "copies.artifact_included"
    })
    .id("artifact", wish.artifact.as_str())
}

pub fn refused(refused: &Refused) -> Fact {
    let fact = Fact::new(if refused.by.is_some() {
        "copies.change_refused"
    } else {
        "copies.step_failed"
    });
    let fact = match refused.asked {
        Some(asked) => fact.word("asked", asked),
        None => fact,
    };
    fact.id_some("artifact", refused.artifact.as_deref())
        .word("cause", refused.cause)
}
