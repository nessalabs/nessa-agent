use super::*;

#[cfg(unix)]
#[tokio::test]
async fn settings_authorization_refuses_another_channels_valid_owner_facts() {
    let real = Fixture::new();
    let found = real.channel("owned-channel", None).await;
    let id = found.id().clone();
    let other = ChannelId::from_random([99; 10]);
    assert_ne!(id, other);
    let fixture = Fixture::with_channel_store(
        ProviderSessionErasers::default(),
        Some(Arc::new(ChannelLookup {
            channel: Box::new(found),
        })),
    );
    assert!(fixture
        .service
        .authorize_channel_settings(&caller("person", "settings"), &id)
        .await
        .is_ok());
    assert!(matches!(
        fixture
            .service
            .authorize_channel_settings(&caller("person", "settings"), &other)
            .await,
        Err(ConversationError::Unavailable)
    ));
}

#[test]
fn a_channel_id_is_the_same_for_a_retry_and_differs_by_owner() {
    let one = channel_id_for(&caller("person", "a").owner(), "request-1");
    assert_eq!(
        one,
        channel_id_for(&caller("person", "b").owner(), "request-1")
    );
    assert_ne!(
        one,
        channel_id_for(&caller("other", "a").owner(), "request-1")
    );
    assert_ne!(
        one,
        channel_id_for(&caller("person", "a").owner(), "request-2")
    );
    let group = nessa_auth_ports::domain::Owner::new(
        OrganizationId::new("org").unwrap(),
        nessa_auth_ports::domain::OwnerRef::Group(
            nessa_auth_ports::domain::GroupId::new("person").unwrap(),
        ),
    );
    assert_ne!(one, channel_id_for(&group, "request-1"));
    assert_eq!(ChannelId::new(one.as_str()), Ok(one));
    assert_eq!(ChannelId::new("ch_"), Err(ChannelRefusal::Id));
}

#[tokio::test]
async fn a_channel_with_no_folder_gets_one_made_and_a_retry_answers_it() {
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert!(made.folder().made);
    assert_eq!(
        made.folder().path.as_str(),
        absolute(&format!("/data/channels/{}", made.id()))
    );
    assert_eq!(fixture.channel("request-1", None).await, made);
    let mut other = request(None);
    other.name = ChannelName::new("renamed").unwrap();
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "again"),
                caller("person", "again").owner(),
                "request-1".into(),
                other
            )
            .await,
        Err(ChannelError::RequestConflict)
    );
    let listing = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert_eq!(listing.channels, vec![made]);
}

#[tokio::test]
async fn a_chosen_folder_is_kept_resolved_and_a_refused_one_says_why() {
    let fixture = Fixture::new();
    let linked = fixture
        .channel("request-1", Some(absolute("/link").as_str()))
        .await;
    assert!(!linked.folder().made);
    assert_eq!(linked.folder().path.as_str(), absolute("/work/repo"));
    assert_eq!(
        fixture
            .channel("request-1", Some(absolute("/work/repo").as_str()))
            .await,
        linked
    );
    let shared = fixture
        .channel("request-2", Some(absolute("/work/repo").as_str()))
        .await;
    assert_ne!(shared.id(), linked.id());
    for (folder, refusal) in [
        (absolute("/missing"), FolderRefusal::NotFound),
        (absolute("/file"), FolderRefusal::NotADirectory),
        (absolute("/refused"), FolderRefusal::Refused),
    ] {
        assert_eq!(
            fixture
                .service
                .create_channel(
                    caller("person", &folder),
                    caller("person", &folder).owner(),
                    folder.clone(),
                    request(Some(&folder))
                )
                .await,
            Err(ChannelError::Folder(refusal)),
            "{folder}"
        );
    }
    let mut missing = request(None);
    missing.resources = ChannelResources::new(vec![path(&absolute("/missing"))]).unwrap();
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "r"),
                caller("person", "r").owner(),
                "resources".into(),
                missing
            )
            .await,
        Err(ChannelError::ResourceNotFound)
    );
}

#[tokio::test]
async fn a_channel_is_only_for_an_agent_this_gateway_has() {
    let fixture = Fixture::new();
    let mut opencode = request(None);
    opencode.defaults.agent = AgentId::OPENCODE;
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "o"),
                caller("person", "o").owner(),
                "opencode".into(),
                opencode
            )
            .await,
        Err(ChannelError::InvalidInput)
    );
}

#[tokio::test]
async fn a_conversation_in_a_channel_starts_with_its_defaults_in_its_folder() {
    let fixture = Fixture::new();
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    fixture.asked();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    for each in asked {
        assert_eq!(
            each,
            (
                AgentId::CODEX,
                CODEX_MODEL.to_owned(),
                ConversationApprovalMode::Auto,
                Some(PathBuf::from(absolute("/work/repo")))
            )
        );
    }
    assert_eq!(
        fixture.service.channel_id_of(&id).await.unwrap(),
        Some(channel.id().clone())
    );
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "say"),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let entry = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let list = fixture
                .service
                .list(caller("person", "list"), false)
                .await
                .unwrap();
            if let Some(entry) = list
                .conversations
                .into_iter()
                .find(|entry| entry.conversation_id == id.to_string())
            {
                return entry;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the conversation is listed");
    assert_eq!(entry.channel_id.as_deref(), Some(channel.id().as_str()));
    let other = new_id();
    fixture
        .service
        .create(
            other,
            caller("person", "create-2"),
            RequestedConversation {
                agent: Some(crate::application::RequestedAgent::Known(AgentId::CLAUDE)),
                approval_mode: Some(ConversationApprovalMode::Ask),
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let asked = fixture.asked();
    assert!(!asked.is_empty());
    for each in asked {
        assert_eq!(
            each,
            (
                AgentId::CLAUDE,
                "claude-default".to_owned(),
                ConversationApprovalMode::Ask,
                Some(PathBuf::from(absolute("/work/repo")))
            )
        );
    }
}

#[tokio::test]
async fn a_conversation_in_no_channel_is_in_the_default_one() {
    let fixture = Fixture::new();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(ChannelId::default_channel()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert!(fixture.asked().iter().all(|asked| asked.3.is_none()));
    assert_eq!(fixture.service.channel_id_of(&id).await.unwrap(), None);
}

#[tokio::test]
async fn nobody_else_can_start_a_conversation_in_a_channel() {
    let fixture = Fixture::new();
    let channel = fixture.channel("request-1", None).await;
    for (who, channel) in [
        ("other", channel.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        let refused = fixture
            .service
            .create(
                new_id(),
                caller(who, "create"),
                RequestedConversation {
                    channel: Some(channel),
                    ..RequestedConversation::default()
                },
            )
            .await;
        assert!(
            matches!(refused, Err(ConversationError::ChannelNotFound)),
            "{who}: {refused:?}"
        );
    }
    assert!(matches!(
        fixture
            .service
            .create(
                new_id(),
                caller("person", "create"),
                RequestedConversation {
                    channel: Some(channel.id().clone()),
                    environment: Some("builder".into()),
                    ..RequestedConversation::default()
                },
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(fixture
        .service
        .list_channels(&caller("other", "list"))
        .await
        .unwrap()
        .channels
        .is_empty());
}

#[tokio::test]
async fn a_creation_that_names_no_preset_is_judged_by_its_channels() {
    let fixture = Fixture::new();
    let channel = fixture.channel("request-1", None).await;
    let asks = |who: &'static str, channel: Option<ChannelId>| {
        let service = &fixture.service;
        async move {
            service
                .creation_default_mode(&caller(who, "create"), channel.as_ref())
                .await
        }
    };
    assert_eq!(
        asks("person", Some(channel.id().clone())).await.unwrap(),
        ConversationApprovalMode::Auto
    );
    assert_eq!(
        asks("person", None).await.unwrap(),
        ConversationApprovalMode::Ask
    );
    assert_eq!(
        asks("person", Some(ChannelId::default_channel()))
            .await
            .unwrap(),
        ConversationApprovalMode::Ask
    );
    assert!(matches!(
        asks("other", Some(channel.id().clone())).await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test]
async fn a_thread_an_agent_starts_keeps_its_conversations_preset_not_the_channels() {
    let fixture = Fixture::new();
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.service.thread_start(&id).await.unwrap(),
        (
            Some(channel.id().clone()),
            Some(ConversationApprovalMode::Auto)
        )
    );
    fixture.asked();
    fixture
        .service
        .set_approval_mode(
            id.clone(),
            caller("person", "ask"),
            ConversationApprovalMode::Ask,
        )
        .await
        .unwrap();
    assert!(fixture
        .asked()
        .iter()
        .all(|asked| asked.3.as_deref() == Some(std::path::Path::new(&absolute("/work/repo")))));
    assert_eq!(
        fixture.service.thread_start(&id).await.unwrap(),
        (
            Some(channel.id().clone()),
            Some(ConversationApprovalMode::Ask)
        )
    );
    let outside = new_id();
    fixture
        .service
        .create(
            outside.clone(),
            caller("person", "plain"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.service.thread_start(&outside).await.unwrap(),
        (None, None)
    );
}

#[tokio::test]
async fn a_retry_is_answered_with_the_kept_channel_after_what_it_named_is_gone() {
    let fixture = Fixture::new();
    let made = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    fixture.folders.gone.lock().unwrap().extend([
        absolute("/work/brand-kit").to_owned(),
        absolute("/work/repo").to_owned(),
    ]);
    assert_eq!(
        fixture
            .channel("request-1", Some(absolute("/work/repo").as_str()))
            .await,
        made
    );
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "new"),
                caller("person", "new").owner(),
                "request-2".into(),
                request(None)
            )
            .await,
        Err(ChannelError::ResourceNotFound)
    );
}

struct PlaceEraser {
    channels: Mutex<Option<ConversationService>>,
    asked: Mutex<Vec<(Option<PathBuf>, bool)>>,
    conversation: Mutex<Option<ConversationId>>,
}

impl PlaceEraser {
    fn ask(&self, place: Option<PathBuf>) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(async move {
            let service = self.channels.lock().unwrap().clone().unwrap();
            let id = self.conversation.lock().unwrap().clone().unwrap();
            let placed = service.channel_id_of(&id).await.unwrap().is_some();
            self.asked.lock().unwrap().push((place, placed));
            Ok(ProviderSessionErasure::Deleted)
        })
    }
}

impl crate::application::ProviderSessionEraser for PlaceEraser {
    fn erase(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.ask(None)
    }
    fn erase_in(
        &self,
        _session: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
        place: AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.ask(Some(place.folder))
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_deleted_conversation_is_erased_from_its_channels_folder_then_let_go() {
    let eraser = Arc::new(PlaceEraser {
        channels: Mutex::new(None),
        asked: Mutex::new(Vec::new()),
        conversation: Mutex::new(None),
    });
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CODEX, eraser.clone());
    let fixture = Fixture::with_erasers(erasers);
    *eraser.channels.lock().unwrap() = Some(fixture.service.clone());
    let channel = fixture
        .channel("request-1", Some(absolute("/work/repo").as_str()))
        .await;
    let id = new_id();
    *eraser.conversation.lock().unwrap() = Some(id.clone());
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", "say"),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(15), async {
        loop {
            let view = fixture
                .service
                .read(id.clone(), caller("person", "read"))
                .await
                .unwrap();
            if view.messages.iter().any(|message| {
                message.status == nessa_session_view::view::ConversationMessageStatus::Completed
            }) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the turn completes");
    fixture
        .service
        .delete(id.clone(), caller("person", "delete"))
        .await
        .unwrap();
    assert_eq!(
        eraser.asked.lock().unwrap().clone(),
        vec![(Some(PathBuf::from(absolute("/work/repo"))), true)]
    );
    assert_eq!(fixture.service.channel_id_of(&id).await.unwrap(), None);
}

#[tokio::test]
async fn a_person_keeps_at_most_the_channels_the_rules_allow() {
    let fixture = Fixture::new();
    for n in 0..MAX_CHANNELS_PER_OWNER {
        fixture.channel(&format!("request-{n}"), None).await;
    }
    assert_eq!(
        fixture
            .service
            .create_channel(
                caller("person", "one-more"),
                caller("person", "one-more").owner(),
                "one-more".into(),
                request(None)
            )
            .await,
        Err(ChannelError::LimitReached)
    );
    fixture.channel("request-0", None).await;
    fixture
        .service
        .create_channel(
            caller("other", "first"),
            caller("other", "first").owner(),
            "first".into(),
            request(None),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn owned_threads_use_channel_start_and_an_asked_access_but_no_channel_override() {
    use crate::application::AgentToolSource;
    use nessa_agent_engine::agent_execution::subagents::{
        LiveCapacity, OwnershipCoordinator, OwnershipDependencies,
    };
    use nessa_agent_ports::agent_execution::commands::CreationFailure;
    use nessa_session_store::SqliteOwnershipStore;
    use std::time::Duration;

    for mode in [
        ConversationApprovalMode::Auto,
        ConversationApprovalMode::Ask,
    ] {
        let built_ownership = Arc::new(Mutex::new(None));
        let ownership_sink = built_ownership.clone();
        let fixture = Fixture::built_with_wiring(
            ProviderSessionErasers::default(),
            None,
            |_| in_process_environment().into(),
            access_policy(),
            |root, _, wiring| {
                let root = root.to_path_buf();
                wiring.ownership = Some(crate::application::OwnershipWiring::new(
                    move |factory| {
                        let coordinator = OwnershipCoordinator::new(OwnershipDependencies {
                            store: Arc::new(
                                SqliteOwnershipStore::open(&root.join("ownership.sqlite3"))
                                    .unwrap(),
                            ),
                            audit: Arc::new(
                                DurableOwnershipAudit::new(
                                    root.join("ownership-audit"),
                                    Arc::new(TestClock),
                                )
                                .unwrap(),
                            ),
                            factory,
                            room: Arc::new(LiveCapacity::new(32)),
                        });
                        *ownership_sink.lock().unwrap() = Some(coordinator.clone());
                        coordinator
                    },
                    true,
                    None,
                ));
            },
        );
        let ownership = built_ownership.lock().unwrap().take().unwrap();
        fixture.service.resume_owned_threads().await.unwrap();
        let channel = fixture.channel("owned-channel", None).await;
        let parent = new_id();
        fixture
            .service
            .create(
                parent.clone(),
                caller("person", "parent"),
                RequestedConversation {
                    channel: Some(channel.id().clone()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        fixture
            .service
            .set_approval_mode(parent.clone(), caller("person", "parent-mode"), mode)
            .await
            .unwrap();
        let live = fixture
            .service
            .resolve(&parent, &caller("person", "parent"))
            .await
            .unwrap();
        live.join_attachment_owner().await.unwrap();
        drop(live);
        let (release, gate) = tokio::sync::oneshot::channel();
        *fixture.source.factory.execution_gate.lock().unwrap() = Some(gate);
        let started = fixture.source.factory.execution_started.notified();
        fixture
            .service
            .submit(
                parent.clone(),
                caller("person", "active"),
                "active".into(),
                SubmittedMessage {
                    text: "active".into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        tokio::time::timeout(Duration::from_secs(60), started)
            .await
            .unwrap();
        let source = |action| AgentToolSource {
            asked_of: caller("person", action).principal_id,
            made_for: None,
            owned_by: None,
            owner_initiated: true,
            caller: caller("person", action),
            source: parent.clone(),
            execution: nessa_agent_domain::agent_execution::executions::ExecutionId::new("active")
                .unwrap(),
            lease: nessa_agent_domain::agent_execution::leases::LeaseId::new("lease-1").unwrap(),
        };
        let child = new_id();
        let original = fixture
            .service
            .create_owned_thread(
                source("owned-child"),
                child.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.channel_id_of(&child).await.unwrap(),
            Some(channel.id().clone())
        );
        let record =
            crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &child)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(
            record.approval_mode(),
            mode,
            "the channel start owner's current preset survives owned preparation"
        );
        let named = new_id();
        fixture
            .service
            .create_owned_thread(
                source("owned-named"),
                named.clone(),
                RequestedConversation {
                    environment: Some("here".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.channel_id_of(&named).await.unwrap(),
            Some(channel.id().clone())
        );
        let record =
            crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &named)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(record.approval_mode(), mode);
        let child_lifetime = ownership
            .child_lifetime_for_session(&crate::application::conversation_session(&child))
            .unwrap();
        let binding = ownership
            .spawn_binding_for_lifetime(&child_lifetime)
            .unwrap();
        assert_eq!(
            binding.policy.mode(),
            mode.as_str(),
            "the SDK binding and actual ordinary child retain the same preset"
        );
        if mode == ConversationApprovalMode::Auto {
            let opened = fixture
                .source
                .factory
                .open_calls
                .load(std::sync::atomic::Ordering::SeqCst);
            fixture
                .service
                .set_approval_mode(
                    parent.clone(),
                    caller("person", "later-ask"),
                    ConversationApprovalMode::Ask,
                )
                .await
                .unwrap();
            let live = fixture
                .service
                .resolve(&parent, &caller("person", "inspect-active"))
                .await
                .unwrap();
            assert_eq!(
                live.agent.state().running().map(|id| id.as_str()),
                Some("active"),
                "the original source execution remains active across the in-place mode change"
            );
            drop(live);
            let replayed = fixture
                .service
                .create_owned_thread(
                    source("owned-child"),
                    child.clone(),
                    RequestedConversation::default(),
                )
                .await;
            assert_eq!(
                replayed.unwrap(),
                original,
                "exact replay retains its original Ready receipt after the parent's preset changes"
            );
            let retained = crate::application::load_conversation(
                fixture.service.inner.metadata.as_ref(),
                &child,
            )
            .await
            .unwrap()
            .unwrap();
            assert_eq!(retained.approval_mode(), ConversationApprovalMode::Auto);
            assert_eq!(
                ownership
                    .spawn_binding_for_lifetime(&child_lifetime)
                    .unwrap()
                    .policy
                    .mode(),
                "auto"
            );
            assert_eq!(
                fixture
                    .source
                    .factory
                    .open_calls
                    .load(std::sync::atomic::Ordering::SeqCst),
                opened,
                "replay does not prepare the provider again"
            );
        }
        let asked = new_id();
        fixture
            .service
            .create_owned_thread(
                source("asked-access"),
                asked.clone(),
                RequestedConversation {
                    approval_mode: Some(ConversationApprovalMode::Full),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let started =
            crate::application::load_conversation(fixture.service.inner.metadata.as_ref(), &asked)
                .await
                .unwrap()
                .unwrap();
        assert_eq!(started.approval_mode(), ConversationApprovalMode::Full);
        for requested in [RequestedConversation {
            channel: Some(channel.id().clone()),
            ..Default::default()
        }] {
            let refused = new_id();
            let before = fixture
                .source
                .factory
                .open_calls
                .load(std::sync::atomic::Ordering::SeqCst);
            assert!(matches!(
                fixture
                    .service
                    .create_owned_thread(source("refused-override"), refused.clone(), requested)
                    .await,
                Err(CreationFailure::Target(ConversationError::InvalidInput))
            ));
            assert!(crate::application::load_conversation(
                fixture.service.inner.metadata.as_ref(),
                &refused
            )
            .await
            .unwrap()
            .is_none());
            assert_eq!(
                fixture
                    .source
                    .factory
                    .open_calls
                    .load(std::sync::atomic::Ordering::SeqCst),
                before
            );
        }
        drop(release);
        fixture.service.shutdown().await.unwrap();
    }
}
