use super::*;
use crate::Claude;
use std::{fs, path::Path};

fn folder() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn program_in(folder: &Path) -> PathBuf {
    let path = folder.join("claude-agent-acp");
    fs::write(&path, "").unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    path
}

fn builder(folder: &Path) -> AgentBuilder {
    AgentBuilder::new(Claude::at(program_in(folder)), folder)
}

async fn refused(builder: AgentBuilder) -> String {
    match builder.open().await.unwrap_err() {
        StartError::Failed {
            why: StartFault::Settings(why),
            ..
        } => why,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn spec_embed_016_a_builder_needs_no_more_than_a_program_and_a_folder() {
    let folder = folder();
    let agent = builder(folder.path()).open().await.unwrap();
    assert!(!agent.session_id().is_empty());
    let named = builder(folder.path())
        .model("claude-sonnet-5")
        .access(ApprovalMode::Auto)
        .instructions("Answer in one word.")
        .session("mine")
        .audit(NoAudit)
        .acting_as("somebody", "test");
    assert_eq!(named.open().await.unwrap().session_id(), "mine");
}

#[tokio::test]
async fn spec_embed_016_a_wrong_setting_is_named_before_anything_runs() {
    let folder = folder();
    let path = folder.path();
    let missing = path.join("missing");
    for (builder, named) in [
        (AgentBuilder::new(Claude::at(&missing), path), "missing"),
        (
            AgentBuilder::new(Claude::at("no-such-agent-program"), path),
            "no-such-agent-program",
        ),
        (
            AgentBuilder::new(Claude::at(program_in(path)), &missing),
            "missing",
        ),
        (builder(path).model("claude opus"), "model ID"),
        (builder(path).session(""), ""),
        (builder(path).instructions(""), ""),
        (builder(path).acting_as("", "test"), ""),
    ] {
        let why = refused(builder).await;
        assert!(!why.is_empty() && why.contains(named), "{why}");
    }
}

#[tokio::test]
async fn spec_embed_016_an_access_the_model_does_not_offer_is_refused() {
    let folder = folder();
    let wanted = builder(folder.path())
        .model("claude-haiku-4-5-20251001")
        .access(ApprovalMode::Auto);
    let refused = wanted.open().await.unwrap_err();
    assert!(matches!(
        refused,
        StartError::Failed {
            why: StartFault::Unsupported(_),
            ..
        }
    ));
}
