use super::changes;
use crate::conversation::application::ArtifactIndexEntry;
use nessa_artifacts::domain::{Place, ProjectId};
use nessa_protocol::product::generated::ArtifactChanged;
use nessa_sdk::application::agent_execution::sessions::{ArtifactId, ArtifactName};

fn entry(byte: u8, version: u32, change: u64) -> ArtifactIndexEntry {
    ArtifactIndexEntry {
        artifact: ArtifactId::from_bytes([byte; 16]),
        version,
        change,
        name: ArtifactName::new("plan.md").unwrap(),
        place: Place::Top,
    }
}

fn announced(changes: Vec<ArtifactChanged>) -> Vec<(String, &'static str, Option<u64>, u64)> {
    changes
        .into_iter()
        .map(|changed| {
            (
                changed.artifact_id,
                changed.kind.as_str(),
                changed.version,
                changed.change,
            )
        })
        .collect()
}

#[test]
fn spec_artstore_028_each_kind_of_change_is_named() {
    let id = |byte: u8| entry(byte, 1, 1).artifact.to_string();
    let before = [
        entry(1, 1, 1),
        entry(2, 2, 2),
        entry(3, 1, 1),
        entry(4, 3, 5),
        entry(6, 1, 1),
        entry(7, 1, 1),
    ];
    let named = |byte, change| ArtifactIndexEntry {
        name: ArtifactName::new("trip.md").unwrap(),
        ..entry(byte, 1, change)
    };
    let now = [
        entry(1, 2, 2),
        entry(2, 2, 4),
        entry(3, 1, 1),
        entry(5, 1, 1),
        named(6, 2),
        ArtifactIndexEntry {
            place: Place::Project(ProjectId::new("trips").unwrap()),
            version: 2,
            ..named(7, 5)
        },
    ];
    assert_eq!(
        announced(changes("chat", &before, &now)),
        [
            (id(1), "version", Some(2), 2),
            (id(2), "comments", Some(2), 4),
            (id(5), "version", Some(1), 1),
            (id(6), "renamed", Some(1), 2),
            (id(7), "version", Some(2), 5),
            (id(7), "renamed", Some(2), 5),
            (id(7), "moved", Some(2), 5),
            (id(7), "comments", Some(2), 5),
            (id(4), "unpublished", None, 6),
        ]
    );
    assert!(changes("chat", &now, &now).is_empty());
}
