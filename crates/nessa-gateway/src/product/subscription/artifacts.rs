use crate::conversation::application::ArtifactIndexEntry;
use nessa_protocol::product::generated::{ArtifactChangeKind, ArtifactChanged};
use std::collections::HashMap;

pub(super) fn changes(
    conversation: &str,
    before: &[ArtifactIndexEntry],
    now: &[ArtifactIndexEntry],
) -> Vec<ArtifactChanged> {
    let earlier: HashMap<_, _> = before.iter().map(|entry| (entry.artifact, entry)).collect();
    let current: HashMap<_, _> = now.iter().map(|entry| (entry.artifact, entry)).collect();
    let changed = now.iter().flat_map(|entry| {
        kinds(earlier.get(&entry.artifact).copied(), entry)
            .into_iter()
            .map(|kind| changed(conversation, kind, entry))
    });
    let gone = before
        .iter()
        .filter(|entry| !current.contains_key(&entry.artifact))
        .map(|entry| ArtifactChanged {
            conversation_id: conversation.to_owned(),
            artifact_id: entry.artifact.to_string(),
            kind: ArtifactChangeKind::Unpublished,
            version: None,
            change: entry.change.saturating_add(1),
        });
    changed.chain(gone).collect()
}

fn changed(
    conversation: &str,
    kind: ArtifactChangeKind,
    entry: &ArtifactIndexEntry,
) -> ArtifactChanged {
    ArtifactChanged {
        conversation_id: conversation.to_owned(),
        artifact_id: entry.artifact.to_string(),
        kind,
        version: Some(u64::from(entry.version)),
        change: entry.change,
    }
}

fn kinds(was: Option<&ArtifactIndexEntry>, now: &ArtifactIndexEntry) -> Vec<ArtifactChangeKind> {
    let Some(was) = was else {
        return vec![ArtifactChangeKind::Version];
    };
    if now.change <= was.change {
        return Vec::new();
    }
    let versions = u64::from(now.version.saturating_sub(was.version));
    let renamed = now.name != was.name;
    let moved = now.place != was.place;
    let told = versions + u64::from(renamed) + u64::from(moved);
    [
        (versions > 0, ArtifactChangeKind::Version),
        (renamed, ArtifactChangeKind::Renamed),
        (moved, ArtifactChangeKind::Moved),
        (now.change - was.change > told, ArtifactChangeKind::Comments),
    ]
    .into_iter()
    .filter_map(|(so, kind)| so.then_some(kind))
    .collect()
}

#[cfg(test)]
#[path = "../../../tests/product/subscription/artifacts.rs"]
mod tests;
