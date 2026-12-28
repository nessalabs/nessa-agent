use super::*;

#[tokio::test]
async fn spec_projdef_001_the_owner_sets_a_projects_agent_and_model_for_new_chats() {
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    let model = ConversationModelId::new("claude-default").unwrap();
    let changed = fixture
        .service
        .set_channel_defaults(
            &caller("person", "defaults"),
            made.id(),
            AgentId::CLAUDE,
            model.clone(),
        )
        .await
        .unwrap();
    assert_eq!(changed.defaults().agent, AgentId::CLAUDE);
    assert_eq!(changed.defaults().model, model);
    assert_eq!(changed.defaults().mode, made.defaults().mode);
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    let kept = listed
        .channels
        .iter()
        .find(|each| each.id() == made.id())
        .unwrap();
    assert_eq!(kept.defaults(), changed.defaults());

    fixture.asked();
    fixture
        .service
        .create(
            new_id(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(made.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    assert!(asked
        .iter()
        .all(|each| each.0 == AgentId::CLAUDE && each.1 == "claude-default"));
}

#[tokio::test]
async fn spec_projdef_001_an_agent_this_gateway_does_not_offer_is_refused_and_nothing_is_kept() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert_eq!(
        fixture
            .service
            .set_channel_defaults(
                &caller("person", "defaults"),
                made.id(),
                AgentId::OPENCODE,
                ConversationModelId::new("some-model").unwrap(),
            )
            .await,
        Err(ChannelError::InvalidInput)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_projdef_002_each_change_is_audited_and_only_the_owner_of_a_made_project_may() {
    use crate::application::{ChannelError, SettingsChange, SettingsOutcome};
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    let model = ConversationModelId::new("claude-default").unwrap();
    for (who, id) in [
        ("person", ChannelId::default_channel()),
        ("other", made.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        assert_eq!(
            fixture
                .service
                .set_channel_defaults(
                    &caller(who, "defaults"),
                    &id,
                    AgentId::CLAUDE,
                    model.clone()
                )
                .await,
            Err(ChannelError::Forbidden),
            "{who} changed {id:?}"
        );
    }
    let same = fixture
        .service
        .set_channel_defaults(
            &caller("person", "same"),
            made.id(),
            made.defaults().agent,
            made.defaults().model.clone(),
        )
        .await
        .unwrap();
    assert_eq!(same, made);
    assert!(fixture.settings.records.lock().unwrap().is_empty());

    fixture
        .service
        .set_channel_defaults(
            &caller("person", "defaults"),
            made.id(),
            AgentId::CLAUDE,
            model.clone(),
        )
        .await
        .unwrap();
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].caller, caller("person", "defaults"));
    assert_eq!(
        records[0].change,
        SettingsChange::ChannelDefaults {
            channel: made.id().clone(),
            before: made.defaults().clone(),
            after: crate::domain::ChannelDefaults {
                agent: AgentId::CLAUDE,
                model,
                mode: made.defaults().mode,
            },
        }
    );
    assert_eq!(fixture.settings.outcomes()[0], SettingsOutcome::Requested);
    assert!(matches!(
        fixture.settings.outcomes()[1],
        SettingsOutcome::Applied { .. }
    ));
}

struct Offered;

impl crate::application::StartableAgents for Offered {
    fn startable(
        &self,
    ) -> crate::application::ConversationFuture<'_, Option<Vec<crate::domain::StartableAgent>>>
    {
        let known = self.known();
        Box::pin(async move { Ok(known) })
    }

    fn known(&self) -> Option<Vec<crate::domain::StartableAgent>> {
        let model = ConversationModelId::new(CODEX_MODEL).unwrap();
        let offered = crate::domain::StartableAgent {
            agent: AgentId::CODEX,
            default_model: model.clone(),
            models: vec![crate::domain::StartableModel {
                model,
                name: "Offered".to_owned(),
                listed: true,
                modes: vec![ConversationApprovalMode::Auto],
                efforts: Vec::new(),
            }],
        };
        Some(vec![offered])
    }
}

#[tokio::test]
async fn spec_whodoes_005_the_main_agent_starts_with_it() {
    let fixture = Fixture::with_wiring(|root, _, wiring| {
        let kept = LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap();
        wiring.step_agents = Some(Arc::new(kept));
        wiring.startable_agents = Some(Arc::new(Offered));
    });
    let channel = fixture.channel("steps", None).await;
    for id in [channel.coordinator_id(), new_id()] {
        fixture.source.briefs.lock().unwrap().clear();
        fixture
            .service
            .create(id.clone(), caller("person", "open"), in_channel(&channel))
            .await
            .unwrap();
        let briefs = std::mem::take(&mut *fixture.source.briefs.lock().unwrap());
        let last = briefs.last().unwrap();
        if id == channel.coordinator_id() {
            let told = last.steps.as_deref().unwrap();
            assert!(told.contains("agent \"codex\""), "{told}");
            assert!(told.contains(CODEX_MODEL), "{told}");
            assert!(last.job.is_some());
        } else {
            assert_eq!(last.steps, None);
        }
    }
}

#[tokio::test]
async fn spec_whodoes_008_starts_at_the_level() {
    use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
    let fixture = Fixture::new();
    let channel = fixture.channel("levels", None).await;
    let level = |name: &str| Some(EffortLevel::new(name.to_owned()).unwrap());
    let asking = |model: &str, name: &str| RequestedConversation {
        model: Some(model.to_owned()),
        effort: level(name),
        ..in_channel(&channel)
    };
    for (model, name) in [
        (LEVELLED_MODEL, "xhigh"),
        (LEVELLED_MODEL, "none"),
        (CODEX_MODEL, "high"),
    ] {
        let id = new_id();
        let refused = fixture
            .service
            .create(id.clone(), caller("person", "refused"), asking(model, name))
            .await;
        assert!(matches!(refused, Err(ConversationError::InvalidInput)));
        assert!(crate::application::load_conversation(
            fixture.service.inner.metadata.as_ref(),
            &id
        )
        .await
        .unwrap()
        .is_none());
    }
    let id = new_id();
    fixture.source.briefs.lock().unwrap().clear();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "levelled"),
            asking(LEVELLED_MODEL, "high"),
        )
        .await
        .unwrap();
    let last = |fixture: &Fixture| {
        let briefs = std::mem::take(&mut *fixture.source.briefs.lock().unwrap());
        briefs.last().unwrap().effort.clone()
    };
    assert_eq!(last(&fixture), level("high"));
    fixture.service.shutdown().await.unwrap();
    let fixture = fixture.restarted();
    fixture
        .service
        .resolve(&id, &caller("person", "again"))
        .await
        .unwrap();
    assert_eq!(last(&fixture), level("high"));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_chatmove_007_a_chat_that_arrives_again_works_where_its_files_are_now() {
    let real = Fixture::new();
    let before = real
        .channel("before", Some(&absolute("/work/design-system")))
        .await;
    let now = real
        .channel("now", Some(&absolute("/work/brand-kit")))
        .await;
    let chat = new_id();
    for channel in [&before, &now, &now] {
        real.service
            .arrives(chat.clone(), caller("person", "arrives"), arriving(channel))
            .await
            .unwrap();
        let placed = real.service.channel_id_of(&chat).await.unwrap();
        assert_eq!(placed.as_ref(), Some(channel.id()));
    }
    real.service.shutdown().await.unwrap();
}

struct Fetches(Mutex<Vec<String>>);

impl crate::application::OpenPreparation for Fetches {
    fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError> {
        self.0.lock().unwrap().push(conversation_id.into());
        Ok(())
    }
}

#[tokio::test]
async fn spec_chatmove_002_a_restored_chat_fetches_its_history_before_it_leaves() {
    let real = Fixture::new();
    let chat = new_id();
    real.service
        .create(
            chat.clone(),
            caller("person", "make"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    real.service.shutdown().await.unwrap();
    let fetches = Arc::new(Fetches(Mutex::default()));
    let real = real.restarted_with_wiring(|_, _, wiring| {
        wiring.before_open = Some(fetches.clone());
    });
    real.service.may_leave(&chat).await.unwrap();
    assert_eq!(*fetches.0.lock().unwrap(), [chat.to_string()]);
    real.service.shutdown().await.unwrap();
}
