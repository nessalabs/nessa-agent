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
        .approval_mode(ApprovalMode::Auto)
        .instructions("Answer in one word.")
        .session("mine")
        .audit(NoAudit)
        .acting_as(Actor::new("somebody", "test").unwrap());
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
        .approval_mode(ApprovalMode::Auto);
    let refused = wanted.open().await.unwrap_err();
    assert!(matches!(
        refused,
        StartError::Failed {
            why: StartFault::Unsupported(_),
            ..
        }
    ));
}

#[tokio::test]
async fn spec_embed_028_the_mode_of_the_builder_stands_in_no_models_way() {
    let folder = folder();
    let records: Arc<dyn SessionStorage> = adapters::sessions_in_memory();
    let session = || {
        builder(folder.path())
            .sessions(records.clone())
            .session("kept")
    };
    drop(
        session()
            .model("claude-haiku-4-5-20251001")
            .open()
            .await
            .unwrap(),
    );
    let auto = session()
        .model("claude-sonnet-5")
        .approval_mode(ApprovalMode::Auto);
    let wanted = auto.wanted().unwrap();
    let (_, models) = program(auto.agent, wanted).unwrap();
    for id in ["claude-haiku-4-5-20251001", "claude-opus-5"] {
        assert_eq!(models(id).err(), None, "{id}");
    }
    let kept = session().model("claude-sonnet-5").open().await.unwrap();
    assert_eq!(kept.settings().model(), "claude-haiku-4-5-20251001");
}
