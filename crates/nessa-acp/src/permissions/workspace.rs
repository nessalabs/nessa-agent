//! Whether a read or a search stays inside the session workspace.
//!
//! Auto-allow is only for that case. A path that cannot be resolved, that
//! climbs out with `..`, or that follows a symlink outside the workspace is
//! the deny class. The bytes a read returns are sent to the model provider;
//! staying inside the workspace is not a claim that they stay on the machine.
use super::named_files::NamedFiles;
use crate::workspace_paths::WorkspacePaths;
use nessa_agent_domain::agent_execution::{
    permissions::{CallPlaces, PermissionToolClass},
    tools::ToolKind,
};
use nessa_agent_ports::clock::{within, Clock};
use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Semaphore;

/// How long path classification may wait on the filesystem. A canonicalize
/// that has not returned by then is the deny class, so a stuck mount cannot
/// hold the worker that also polls close and deadlines
/// (`a_stuck_filesystem_is_the_deny_class_and_does_not_hold_classification`).
pub(crate) const PATH_RESOLUTION_BOUND: Duration = Duration::from_millis(250);

/// What the disk says about a review: its deadline class, and where the files
/// it names really are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReviewReading {
    pub(crate) class: PermissionToolClass,
    /// Absent when a place could not be read in time, or at all.
    pub(crate) places: Option<CallPlaces>,
}

impl ReviewReading {
    const UNREAD: Self = Self {
        class: PermissionToolClass::Other,
        places: None,
    };
}

/// What of a review is read from the disk.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReviewSubject {
    pub(crate) kind: Option<ToolKind>,
    /// Whether the agent reported a place itself.
    pub(crate) located: bool,
    /// Whether a person's saved rules can apply to the agent. A "never" may
    /// then cover what was not understood, so silence must not allow it.
    pub(crate) saves_rules: bool,
    pub(crate) named: NamedFiles,
}

/// A path another program may read differently than Nessa does.
fn unsure(file: &str) -> bool {
    file.is_empty() || file.trim() != file || file.starts_with('~')
}

/// `path` with each `..` taken away before any link is followed, which is how
/// some agents read one. The disk takes it away after.
fn by_its_text(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    plain
}

/// Where `file` is. Both places, when a `..` past a link leads to two.
fn places_of(file: &str, workspace: &Path, paths: &dyn WorkspacePaths) -> (Vec<PathBuf>, bool) {
    if unsure(file) {
        return (Vec::new(), false);
    }
    let written = workspace.join(file);
    let on_disk = paths.place(&written);
    let climbs = written
        .components()
        .any(|part| matches!(part, Component::ParentDir));
    let by_text = if climbs {
        paths.place(&by_its_text(&written))
    } else {
        on_disk.clone()
    };
    let sure = on_disk.is_some() && on_disk == by_text;
    let mut places: Vec<PathBuf> = on_disk.into_iter().chain(by_text).collect();
    places.dedup();
    (places, sure)
}

/// Reads `subject` once, for the rules and for the deadline.
///
/// A read or search is read-only when the agent reported a place and every
/// place the call names is there already, inside `workspace`, and leads to one
/// file however it is read. Everything else is [`PermissionToolClass::Other`].
fn read(subject: &ReviewSubject, workspace: &Path, paths: &dyn WorkspacePaths) -> ReviewReading {
    let Some(project) = paths.resolve(workspace) else {
        return ReviewReading::UNREAD;
    };
    let mut known = Vec::new();
    let mut certain = true;
    for file in &subject.named.files {
        let (places, sure) = places_of(file, workspace, paths);
        known.extend(places);
        certain &= sure;
    }
    let reads = matches!(subject.kind, Some(ToolKind::Read | ToolKind::Search));
    let understood = certain && (subject.named.whole || !subject.saves_rules);
    let inside = |place: &PathBuf| place.starts_with(&project) && paths.resolve(place).is_some();
    let class = if reads && subject.located && understood && known.iter().all(inside) {
        PermissionToolClass::ReadOnly
    } else {
        PermissionToolClass::Other
    };
    let whole = subject.named.whole && certain;
    ReviewReading {
        class,
        places: Some(CallPlaces::new(project, known, whole)),
    }
}

/// Classify off the worker task through the injected `paths`. A filesystem
/// read that outlasts [`PATH_RESOLUTION_BOUND`] on `clock`, the clock the
/// worker's other waits are measured on, is the deny class
/// (`a_stuck_filesystem_gives_up_on_the_injected_clock`).
///
/// `in_flight` is this worker's one classification. The permit stays with the
/// read until the read returns, including after the wait has given up, so a
/// later review does not start another
/// (`a_classification_still_running_is_not_started_again`).
pub(crate) async fn bounded_review(
    clock: &dyn Clock,
    in_flight: &Arc<Semaphore>,
    subject: ReviewSubject,
    workspace: PathBuf,
    paths: Arc<dyn WorkspacePaths>,
) -> ReviewReading {
    review_on(
        &RESOLVER_THREADS,
        clock,
        in_flight,
        subject,
        workspace,
        paths,
    )
    .await
}

/// The most path reads that run at once in this process. A read stuck on a
/// hung mount keeps its thread, and each worker holds at most one, so this is
/// what bounds the threads stuck reads keep across every worker
/// (`stuck_reads_across_workers_share_one_bound`).
const MAX_RESOLVER_THREADS: usize = 16;
static RESOLVER_THREADS: Semaphore = Semaphore::const_new(MAX_RESOLVER_THREADS);

/// [`bounded_review`] with `threads` as the process's read bound.
async fn review_on(
    threads: &'static Semaphore,
    clock: &dyn Clock,
    in_flight: &Arc<Semaphore>,
    subject: ReviewSubject,
    workspace: PathBuf,
    paths: Arc<dyn WorkspacePaths>,
) -> ReviewReading {
    let Ok(permit) = Arc::clone(in_flight).try_acquire_owned() else {
        return ReviewReading::UNREAD;
    };
    let Ok(thread) = threads.try_acquire() else {
        return ReviewReading::UNREAD;
    };
    let work = move || {
        let _permits = (permit, thread);
        read(&subject, &workspace, &*paths)
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("nessa-review-class".into())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if spawned.is_err() {
        return ReviewReading::UNREAD;
    }
    let deadline = clock.now() + PATH_RESOLUTION_BOUND;
    match within(clock, deadline, receiver).await {
        Some(Ok(reading)) => reading,
        _ => ReviewReading::UNREAD,
    }
}

#[cfg(test)]
#[path = "../../tests/acp/permissions/workspace.rs"]
mod tests;
