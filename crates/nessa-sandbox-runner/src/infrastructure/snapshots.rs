use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use nessa_protocol::sandbox_runner::{SnapshotFailure, SnapshotUpload};
use tokio::task::JoinSet;

use crate::{
    application::ports::{Inbox, Snapshots},
    domain::{
        paths::RunnerPaths,
        runner::{Event, SnapshotRequest, SnapshotTaken, Ticket},
    },
    infrastructure::{
        archive::{live_tree_digest, write_archive, ArchiveError, ArchiveFile},
        sockets::{ArchiveReply, Tickets},
        transfer,
    },
};

pub const STAGING: &str = "/var/lib/nessa-runner/staging";

fn is_object_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn git_head(workspace: &Path) -> Option<String> {
    let git = workspace.join(".git");
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let Some(reference) = head.strip_prefix("ref: ") else {
        return is_object_id(head).then(|| head.to_owned());
    };
    if reference
        .split('/')
        .any(|part| part == ".." || part.is_empty())
        || !reference.starts_with("refs/")
    {
        return None;
    }
    if let Ok(loose) = fs::read_to_string(git.join(reference)) {
        let loose = loose.trim();
        return is_object_id(loose).then(|| loose.to_owned());
    }
    fs::read_to_string(git.join("packed-refs"))
        .ok()?
        .lines()
        .find_map(|line| {
            let (id, name) = line.split_once(' ')?;
            (name == reference && is_object_id(id)).then(|| id.to_owned())
        })
}

pub struct LocalSnapshots {
    paths: RunnerPaths,
    tickets: Arc<Tickets>,
    tasks: Mutex<JoinSet<()>>,
}

impl LocalSnapshots {
    pub fn new(paths: RunnerPaths, tickets: Arc<Tickets>) -> Self {
        Self {
            paths,
            tickets,
            tasks: Mutex::new(JoinSet::new()),
        }
    }
}

fn staging_file(paths: &RunnerPaths, name: &str) -> std::io::Result<std::path::PathBuf> {
    let directory = paths.at(STAGING);
    fs::create_dir_all(&directory)?;
    Ok(directory.join(format!("{name}.tar.zst")))
}

async fn archive(
    paths: RunnerPaths,
    name: String,
    max_bytes: u64,
) -> Result<ArchiveFile, ArchiveError> {
    tokio::task::spawn_blocking(move || {
        let destination = staging_file(&paths, &name)?;
        let written = write_archive(&paths, &destination, max_bytes);
        if written.is_err() {
            let _ = fs::remove_file(&destination);
        }
        written
    })
    .await
    .map_err(|error| ArchiveError::Io(std::io::Error::other(error)))?
}

async fn for_leader(
    paths: RunnerPaths,
    request: String,
    upload: Option<SnapshotUpload>,
) -> Result<SnapshotTaken, SnapshotFailure> {
    let head = git_head(&paths.workspace());
    let Some(upload) = upload else {
        let tree = tokio::task::spawn_blocking({
            let paths = paths.clone();
            move || live_tree_digest(&paths)
        })
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or(SnapshotFailure::UploadFailed)?;
        return Ok(SnapshotTaken {
            bytes: 0,
            sha256: hex::encode(tree),
            tree: hex::encode(tree),
            head,
        });
    };
    let allow_file = !paths.is_system();
    let file = match archive(
        paths,
        format!("leader-{}", hex::encode(request.as_bytes())),
        upload.max_bytes,
    )
    .await
    {
        Ok(file) => file,
        Err(ArchiveError::TooLarge { .. }) => return Err(SnapshotFailure::TooLarge),
        Err(ArchiveError::Io(_)) => return Err(SnapshotFailure::UploadFailed),
    };
    let sent = transfer::upload(&file.path, &upload.url.0, allow_file).await;
    let _ = fs::remove_file(&file.path);
    sent.map_err(|_| SnapshotFailure::UploadFailed)?;
    Ok(SnapshotTaken {
        bytes: file.bytes,
        sha256: hex::encode(file.sha256),
        tree: hex::encode(file.tree),
        head,
    })
}

async fn for_control(
    paths: RunnerPaths,
    tickets: Arc<Tickets>,
    ticket: Ticket,
    max_bytes: u64,
) -> Result<SnapshotTaken, SnapshotFailure> {
    let (reply, outcome) = match archive(paths, format!("local-{}", ticket.0), max_bytes).await {
        Ok(file) => {
            let taken = SnapshotTaken {
                bytes: file.bytes,
                sha256: hex::encode(file.sha256),
                tree: hex::encode(file.tree),
                head: None,
            };
            (ArchiveReply::Written(file), Ok(taken))
        }
        Err(ArchiveError::TooLarge { max_bytes }) => (
            ArchiveReply::TooLarge { max_bytes },
            Err(SnapshotFailure::TooLarge),
        ),
        Err(ArchiveError::Io(error)) => (
            ArchiveReply::Failed(error.to_string()),
            Err(SnapshotFailure::UploadFailed),
        ),
    };
    tickets.archive(ticket, reply);
    outcome
}

impl Snapshots for LocalSnapshots {
    fn take(
        &self,
        request: SnapshotRequest,
        upload: Option<SnapshotUpload>,
        max_bytes: Option<u64>,
        inbox: Inbox,
    ) {
        let paths = self.paths.clone();
        let tickets = self.tickets.clone();
        let mut tasks = self
            .tasks
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while tasks.try_join_next().is_some() {}
        tasks.spawn(async move {
            let outcome = match &request {
                SnapshotRequest::Leader { request, .. } => {
                    for_leader(paths, request.clone(), upload).await
                }
                SnapshotRequest::Local { ticket } => {
                    for_control(paths, tickets, *ticket, max_bytes.unwrap_or(0)).await
                }
            };
            let _ = inbox.send(Event::SnapshotFinished { request, outcome });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_reads_loose_packed_and_detached() {
        let dir = tempfile::tempdir().unwrap();
        let git = dir.path().join(".git");
        fs::create_dir_all(git.join("refs/heads")).unwrap();
        let id = "a".repeat(40);
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(git_head(dir.path()), None);
        fs::write(
            git.join("packed-refs"),
            format!("# pack-refs\n{id} refs/heads/main\n"),
        )
        .unwrap();
        assert_eq!(git_head(dir.path()), Some(id.clone()));
        let loose = "b".repeat(40);
        fs::write(git.join("refs/heads/main"), format!("{loose}\n")).unwrap();
        assert_eq!(git_head(dir.path()), Some(loose));
        fs::write(git.join("HEAD"), format!("{id}\n")).unwrap();
        assert_eq!(git_head(dir.path()), Some(id));
        fs::write(git.join("HEAD"), "ref: refs/../../etc/passwd\n").unwrap();
        assert_eq!(git_head(dir.path()), None);
    }
}
