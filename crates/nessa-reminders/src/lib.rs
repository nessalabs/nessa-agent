#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod ports;
mod service;

pub use nessa_reminders_core::{Ask, Before, Outcome, Reminder, MAX_REMINDERS};
pub use ports::{
    Admission, Decided, Decides, Kept, Owner, PolicyUnavailable, Recorded, ReminderDecision,
    ReminderPolicyEvaluator, ReminderStore, StoreProblem,
};
pub use service::{By, Cause, ChangeProblem, PeoplesReminders};
