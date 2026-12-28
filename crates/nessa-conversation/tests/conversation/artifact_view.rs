use super::*;
use nessa_agent_domain::agent_execution::{executions::ExecutionId, leases::LeaseId};
use nessa_auth_ports::{domain::AppNamespace, domain::OrganizationId};

fn shown(source: ArtifactSource, comment: Option<ArtifactId>) -> serde_json::Value {
    let version = ArtifactVersion {
        number: 3,
        file: PublishedFile::new(
            Sha256Digest::from_bytes([1; 32]),
            MediaType::parse("text/plain").unwrap(),
            4,
        )
        .unwrap(),
        source,
        author: ActionContext::new("person", "panel", "send").unwrap(),
        contributors: Vec::new(),
        recorded_at_ms: 1_700_000_000_000,
        replaced: None,
        comment,
        heading: None,
    };
    let artifact = Artifact {
        id: ArtifactId::from_bytes([0; 16]),
        owner: ArtifactOwner {
            owner: Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
            ),
            app: AppNamespace::DEFAULT,
        },
        name: ArtifactName::new("file.txt").unwrap(),
        renamed: false,
        place: nessa_artifacts::domain::Place::Top,
        made_in: None,
        created_at_ms: 1,
        change: 3,
        held: 12,
        newest: version.clone(),
    };
    serde_json::to_value(artifact_view(&artifact, &version)).unwrap()
}

#[test]
fn an_agents_version_is_shown_with_its_lease_turn_and_the_comment_it_answers() {
    let lease = |turn: Option<&str>| ArtifactSource::Lease {
        lease: LeaseId::new("lease-1").unwrap(),
        turn: turn.map(|turn| ExecutionId::new(turn).unwrap()),
    };
    assert_eq!(
        shown(
            lease(Some("execution")),
            Some(ArtifactId::from_bytes([7; 16]))
        ),
        serde_json::json!({
            "artifactId": "00".repeat(16),
            "version": 3,
            "source": { "kind": "lease", "lease": "lease-1" },
            "actor": {
                "kind": "agent",
                "person": "person",
                "surface": "panel",
                "turnId": "execution",
            },
            "recordedAtMs": 1_700_000_000_000_u64,
            "turnId": "execution",
            "name": "file.txt",
            "digest": format!("sha256:{}", "01".repeat(32)),
            "mediaType": "text/plain",
            "size": 4,
            "commentId": "07".repeat(16),
        })
    );
    let quiet = shown(lease(None), None);
    assert!(quiet.get("turnId").is_none());
    assert!(quiet.get("commentId").is_none());
}

#[test]
fn spec_plugin_010_an_apps_artifact_reads_as_the_person_with_the_app_beside() {
    let saved = shown(
        ArtifactSource::App {
            app: ExtensionAppId::new("student-workspace").unwrap(),
        },
        None,
    );
    assert_eq!(
        saved["source"],
        serde_json::json!({ "kind": "plugin", "plugin": "student-workspace" })
    );
    assert_eq!(
        saved["actor"],
        serde_json::json!({ "kind": "person", "person": "person", "surface": "panel" })
    );
}
