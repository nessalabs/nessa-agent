use super::*;
use nessa_agent_launch::protocol::PayerKind;
use nessa_auth::domain::GroupId;
use nessa_catalog::application::{CatalogInputs, CatalogSources};
use nessa_catalog::domain::OverrideState;
use nessa_catalog::infrastructure::CompiledBaseline;
use nessa_model_egress::application::{EgressStoreError, ModelGateway, ModelKeys, ProviderKey};
use nessa_model_egress::infrastructure::fake::FakeGateway;

struct OneKey;

#[async_trait]
impl ModelKeys for OneKey {
    async fn key(
        &self,
        org: &str,
        group: &str,
        _: EgressProvider,
    ) -> Result<Option<ProviderKey>, EgressStoreError> {
        assert_eq!((org, group), ("org", "team"));
        Ok(Some(ProviderKey::new("sk".into())))
    }
}

struct At;

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        7
    }
}

fn catalog() -> Catalog {
    let inputs = CompiledBaseline::load().unwrap();
    Catalog::start(
        inputs.revision(),
        inputs.source(),
        inputs
            .members_with(None, &CatalogSources::default())
            .unwrap(),
        OverrideState::None,
    )
}

fn models(listed: KeyModels, audit: &Path) -> KeyedTeamModels {
    let gateway = Arc::new(FakeGateway::new(EgressProvider::Openai));
    gateway.list_models(listed);
    let providers = vec![gateway as Arc<dyn ModelGateway>];
    KeyedTeamModels {
        catalog: Arc::new(catalog()),
        lists: Some(KeyModelLists::new(Arc::new(OneKey), providers)),
        configured: vec![AgentId::CODEX],
        audit: audit.join("model-offer"),
        clock: Arc::new(At),
    }
}

fn payer() -> Payer {
    Payer {
        kind: PayerKind::Team,
        group: GroupId::new("team").unwrap().as_str().to_owned(),
        fallback: false,
    }
}

fn listed(ids: &[&str]) -> KeyModels {
    KeyModels::Listed(ids.iter().map(|id| (*id).to_owned()).collect())
}

async fn shown(models: &KeyedTeamModels, agent: AgentId, payer: Option<&Payer>) -> Vec<String> {
    let organization = OrganizationId::new("org").unwrap();
    let models = models.list(&organization, agent, payer).await.unwrap();
    models
        .into_iter()
        .map(|model| model.model.as_str().to_owned())
        .collect()
}

#[tokio::test]
async fn spec_macc_008_a_team_is_shown_only_the_models_its_key_lists() {
    let root = tempfile::tempdir().unwrap();
    let payer = payer();
    let has = models(
        listed(&["gpt-6.1-sol", "gpt-5.6-sol-2026-06-01", "whisper"]),
        root.path(),
    );
    assert_eq!(
        shown(&has, AgentId::CODEX, Some(&payer)).await,
        ["gpt-6.1-sol", "gpt-5.6-sol"]
    );
    let all = shown(&has, AgentId::CODEX, None).await;
    assert!(all.len() > 2, "{all:?}");
    assert!(shown(&has, AgentId::CLAUDE, Some(&payer)).await.is_empty());

    for nothing_said in [KeyModels::Unknown, listed(&["whisper"])] {
        let unsure = models(nothing_said, root.path());
        assert_eq!(shown(&unsure, AgentId::CODEX, Some(&payer)).await, all);
    }
}

#[tokio::test]
async fn spec_macc_009_a_refused_team_model_is_recorded_with_the_key_that_lacks_it() {
    let root = tempfile::tempdir().unwrap();
    let has = models(listed(&["gpt-6-astra"]), root.path());
    let (organization, payer) = (OrganizationId::new("org").unwrap(), payer());
    let model = |id: &str| ConversationModelId::new(id).unwrap();
    let (kept, missing) = (model("gpt-6-astra"), model("gpt-5.6-sol"));
    let paid = |model| PaidModel {
        organization: &organization,
        payer: &payer,
        agent: AgentId::CODEX,
        model,
    };
    assert!(has.offers(paid(&kept)).await);
    assert!(!has.offers(paid(&missing)).await);

    let chat = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
    let who = ActionContext::new("ada", "desktop", "action-1").unwrap();
    has.record_refusal(paid(&missing), &chat, &who)
        .await
        .unwrap();
    let written = std::fs::read_dir(root.path().join("model-offer"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let record: serde_json::Value =
        serde_json::from_slice(&std::fs::read(written.path()).unwrap()).unwrap();
    assert_eq!(record["kind"], "model_not_offered_by_provider");
    assert_eq!(record["target"]["model"], "gpt-5.6-sol");
    assert_eq!(record["target"]["conversationId"], chat.to_string());
    assert_eq!(record["payer"]["organizationId"], "org");
    assert_eq!(record["payer"]["groupId"], "team");
    assert_eq!(record["initiator"]["principalId"], "ada");
}
