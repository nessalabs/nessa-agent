//! What an agent runs with, and changing it.
use super::{
    fixtures::{effort, Asking, Changing, NeverOpens, Release},
    permission, stand_in, within, Host,
};
use nessa_agent_engine::{
    agent_execution::{
        providers::{AgentProvider, ApprovalMode, ModelChangeCause},
        sessions::StorageError,
    },
    handles::{
        Agent, AgentParts, Applied, Close, EvidenceFault, Holds, Phase, Settings, SettingsError,
        StartFault,
    },
};
use std::sync::{atomic::Ordering, Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Setting {
    Model,
    Access,
    Effort,
}
const EACH: [Setting; 3] = [Setting::Model, Setting::Access, Setting::Effort];

impl Setting {
    async fn change(self, settings: &Settings) -> Result<Holds, SettingsError> {
        within(async {
            match self {
                Self::Model => settings.set_model("large").await,
                Self::Access => settings.set_approval_mode(ApprovalMode::Full).await,
                Self::Effort => settings.set_effort(effort("high")).await,
            }
        })
        .await
    }

    fn sent(self) -> &'static str {
        match self {
            Self::Model => "model large",
            Self::Access => "mode Full",
            Self::Effort => "effort high",
        }
    }

    /// The setting is what `change` asks for, and else what it was.
    fn holds(self, settings: &Settings, changed: bool) {
        let now = (
            settings.model(),
            settings.approval_mode().unwrap(),
            settings.effort(),
        );
        let changed = |of| changed && self == of;
        let model = if changed(Self::Model) {
            "large"
        } else {
            "small"
        };
        let access = if changed(Self::Access) {
            ApprovalMode::Full
        } else {
            ApprovalMode::Ask
        };
        let effort = changed(Self::Effort).then(|| effort("high"));
        assert_eq!(now, (model.to_owned(), access, effort), "{self:?}");
    }
}

async fn parts(host: &Host, program: &Asking) -> AgentParts {
    let models = program.clone();
    AgentParts {
        models: Some(Arc::new(move |id| match id {
            "large" | "small" => Ok(Arc::new(models.running(id)) as Arc<dyn AgentProvider>),
            _ => Err(StartFault::Unsupported(format!("no model {id}"))),
        })),
        ..host.parts(Arc::new(program.clone())).await
    }
}

async fn started(host: &Host, program: &Asking) -> Agent {
    let agent = Agent::open(parts(host, program).await).await.unwrap();
    within(agent.start()).await.unwrap();
    agent
}

#[tokio::test]
async fn spec_embed_028_a_changed_setting_is_recorded_and_stays() {
    for setting in EACH {
        let host = Host::new();
        let program = Asking::new();
        let agent = started(&host, &program).await;
        let settings = agent.settings();
        setting.holds(&settings, false);
        let holds = setting.change(&settings).await.unwrap();
        let direct = setting == Setting::Access;
        assert_eq!(holds == Holds::FromNow, direct, "{setting:?}");
        setting.holds(&settings, true);
        assert_eq!(program.sent(), [setting.sent()]);
        assert!(host.audit.naming(&["Requested", "owner"]) > 0);
        assert!(host.audit.naming(&["Applied", "owner"]) > 0);
        within(agent.close(Close::Now)).await.unwrap();
        setting.holds(&settings, true);
        let late = setting.change(&settings).await;
        assert_eq!(late, Err(SettingsError::Closed));
        drop((agent, settings));
        let agent = started(&host, &program).await;
        setting.holds(&agent.settings(), true);
    }
}

#[tokio::test]
async fn spec_embed_028_one_change_keeps_every_setting() {
    let host = Host::new();
    let program = Asking::new().allowing(ApprovalMode::Full);
    let agent = started(&host, &program).await;
    within(agent.settings().set_effort(effort("high")))
        .await
        .unwrap();
    within(agent.close(Close::Now)).await.unwrap();
    drop(agent);
    let asking = program.allowing(ApprovalMode::Ask);
    let settings = started(&host, &asking).await.settings();
    assert_eq!(settings.approval_mode(), Some(ApprovalMode::Full));
    assert_eq!(settings.effort(), Some(effort("high")));
}

#[tokio::test]
async fn spec_embed_028_a_session_keeps_a_model_only_of_the_same_program() {
    let host = Host::new();
    let program = Asking::new();
    within(started(&host, &program).await.close(Close::Now))
        .await
        .unwrap();
    let gone = Agent::open(AgentParts {
        models: Some(Arc::new(|id| {
            Err(StartFault::Unsupported(format!("{id} is gone")))
        })),
        ..host.parts(Arc::new(program.running("large"))).await
    });
    let gone = gone.await.unwrap_err();
    assert_eq!(gone.why(), &StartFault::Unsupported("small is gone".into()));
    let mismatch = StartFault::Store(StorageError::IdentityMismatch);
    let unknown = Agent::open(host.parts(Arc::new(program.running("large"))).await).await;
    assert_eq!(unknown.unwrap_err().why(), &mismatch);
    let other = Agent::open(AgentParts {
        provider: Arc::new(stand_in([])),
        ..parts(&host, &program).await
    });
    assert_eq!(other.await.unwrap_err().why(), &mismatch);
    let agent = Agent::open(AgentParts {
        provider: Arc::new(program.running("large").allowing(ApprovalMode::Full)),
        models: Some(Arc::new(move |id| Ok(Arc::new(program.running(id))))),
        ..host.parts(Arc::new(stand_in([]))).await
    });
    let settings = agent.await.unwrap().settings();
    assert_eq!(settings.model(), "small");
    assert_eq!(settings.approval_mode(), Some(ApprovalMode::Full));
}

#[tokio::test]
async fn spec_embed_028_a_change_during_a_turn_says_from_when_it_holds() {
    for (setting, changing, said) in [
        (Setting::Model, Changing::Works, Some(Holds::NextTurn)),
        (Setting::Model, Changing::WorksNow, Some(Holds::FromNow)),
        (Setting::Access, Changing::Works, Some(Holds::FromNow)),
        (Setting::Effort, Changing::Works, None),
    ] {
        let program = Asking::new();
        let agent = started(&Host::new(), &program).await;
        program.changing(changing);
        let mut turn = agent.send("permission").await.unwrap();
        let review = permission(&mut turn).await;
        let settings = agent.settings();
        let changed = setting.change(&settings).await;
        assert_eq!(changed, said.ok_or(SettingsError::Busy));
        setting.holds(&settings, said.is_some());
        if setting == Setting::Model {
            assert_eq!(setting.change(&settings).await, changed);
        }
        assert_eq!(agent.reviews().list().unwrap().len(), 1);
        within(agent.reviews().deny(&review)).await.unwrap();
        assert!(within(turn.result()).await.is_ok());
    }
}

#[tokio::test]
async fn spec_embed_028_nothing_is_changed_while_a_message_waits() {
    for setting in EACH {
        let program = Asking::new();
        let agent = started(&Host::new(), &program).await;
        let mut turn = agent.send("permission").await.unwrap();
        permission(&mut turn).await;
        let _behind = agent.send("permission").await.unwrap();
        let settings = agent.settings();
        let refused = setting.change(&settings).await.unwrap_err();
        assert_eq!(refused, SettingsError::Busy);
        assert_eq!(refused.applied(), Applied::No);
        setting.holds(&settings, false);
        assert!(program.sent().is_empty());
    }
}

#[tokio::test]
async fn spec_embed_028_a_refused_setting_leaves_the_old_one() {
    for setting in EACH {
        let program = Asking::new();
        let agent = started(&Host::new(), &program).await;
        program.changing(Changing::Refuses);
        let settings = agent.settings();
        let refused = setting.change(&settings).await.unwrap_err();
        let known = setting != Setting::Access;
        assert_eq!(refused.applied() == Applied::No, known, "{refused:?}");
        setting.holds(&settings, false);
        assert!(program.sent().is_empty());
        if known {
            assert_eq!(agent.state().phase(), Phase::Ready);
        }
    }
}

#[tokio::test]
async fn spec_embed_028_a_setting_the_program_failed_on_is_unknown() {
    for setting in EACH {
        let program = Asking::new();
        let agent = started(&Host::new(), &program).await;
        program.changing(Changing::Fails);
        let settings = agent.settings();
        let failed = setting.change(&settings).await.unwrap_err();
        assert!(
            matches!(failed, SettingsError::Provider { .. }),
            "{failed:?}"
        );
        assert_eq!(failed.applied(), Applied::Unknown);
        setting.holds(&settings, false);
        assert_ne!(agent.state().phase(), Phase::Ready);
    }
}

#[tokio::test]
async fn spec_embed_028_a_setting_that_cannot_be_recorded_is_not_sent() {
    for setting in EACH {
        let host = Host::new();
        let program = Asking::new();
        let agent = started(&host, &program).await;
        host.audit.refusing.store(true, Ordering::SeqCst);
        let settings = agent.settings();
        let unrecorded = setting.change(&settings).await.unwrap_err();
        let missing = EvidenceFault::Audit;
        let applied = Applied::No;
        assert_eq!(unrecorded, SettingsError::Unrecorded { missing, applied });
        setting.holds(&settings, false);
        assert!(program.sent().is_empty());
        host.audit.refusing.store(false, Ordering::SeqCst);
        setting.change(&settings).await.unwrap();
        setting.holds(&settings, true);
    }
}

#[tokio::test]
async fn spec_embed_028_a_setting_that_is_not_saved_is_unknown() {
    for setting in EACH {
        let host = Host::new();
        let program = Asking::new();
        let agent = started(&host, &program).await;
        host.storage.refusing.store(true, Ordering::SeqCst);
        let unsaved = setting.change(&agent.settings()).await.unwrap_err();
        let missing = EvidenceFault::Store;
        let applied = Applied::Unknown;
        assert_eq!(unsaved, SettingsError::Unrecorded { missing, applied });
        assert_eq!(program.sent(), [setting.sent()]);
        assert_ne!(agent.state().phase(), Phase::Ready);
    }
}

#[tokio::test]
async fn spec_embed_028_a_setting_needs_a_program_that_runs() {
    for setting in EACH {
        let program = Asking::new();
        let agent = Agent::open(parts(&Host::new(), &program).await)
            .await
            .unwrap();
        let settings = agent.settings();
        let unstarted = setting.change(&settings).await.unwrap_err();
        assert!(
            matches!(unstarted, SettingsError::NotReady(_)),
            "{unstarted:?}"
        );
        assert_eq!(unstarted.applied(), Applied::No);
        within(agent.start()).await.unwrap();
        within(agent.close(Close::Now)).await.unwrap();
        let closed = setting.change(&settings).await.unwrap_err();
        assert_eq!(closed, SettingsError::Closed);
        assert_eq!(closed.applied(), Applied::No);
        setting.holds(&settings, false);
        assert!(program.sent().is_empty());
    }
}

#[tokio::test]
async fn spec_embed_028_a_setting_is_not_changed_after_a_failure() {
    for setting in EACH {
        let program = Asking::new();
        let agent = started(&Host::new(), &program).await;
        program.release(Release::Waits);
        let broken = agent.send("break").await.unwrap();
        within(program.releasing()).await;
        let refused = setting.change(&agent.settings()).await.unwrap_err();
        assert_eq!(refused.applied(), Applied::No, "{refused:?}");
        program.release(Release::Fails);
        within(broken.result()).await.unwrap_err();
        let refused = within(async {
            loop {
                match setting.change(&agent.settings()).await.unwrap_err() {
                    SettingsError::Busy => tokio::task::yield_now().await,
                    other => return other,
                }
            }
        })
        .await;
        assert_eq!(refused, SettingsError::NotReady(StartFault::Interrupted));
        program.release(Release::Works);
    }
}

#[tokio::test]
async fn spec_embed_028_only_a_value_the_agent_takes_is_set() {
    let program = Asking::new();
    let agent = started(&Host::new(), &program).await;
    let settings = agent.settings();
    let unknown = within(settings.set_model("tiny")).await.unwrap_err();
    assert!(matches!(unknown, SettingsError::Refused(_)), "{unknown:?}");
    assert!(unknown.to_string().contains("no model tiny"), "{unknown}");
    let unoffered = within(settings.set_effort(effort("highest"))).await;
    assert!(matches!(unoffered, Err(SettingsError::Refused(_))));
    let offered = settings.efforts().unwrap();
    assert_eq!(offered.levels(), ["low", "high"].map(effort));
    let other = Arc::new(program.running("large").elsewhere());
    let other = within(settings.use_provider(other)).await.unwrap_err();
    assert!(
        matches!(other.why, SettingsError::Unsupported(_)),
        "{other:?}"
    );
    assert_eq!(other.cause, ModelChangeCause::OtherContext);
    assert_eq!(
        within(settings.set_model("small")).await,
        Ok(Holds::FromNow)
    );
    assert!(program.sent().is_empty());

    let agent = Host::new().start(stand_in([])).await;
    let settings = agent.settings();
    for error in [
        within(settings.set_model("large")).await.unwrap_err(),
        within(settings.set_approval_mode(ApprovalMode::Full))
            .await
            .unwrap_err(),
    ] {
        assert!(matches!(error, SettingsError::Unsupported(_)), "{error:?}");
        assert_eq!(error.applied(), Applied::No);
    }
    assert_eq!((settings.effort(), settings.efforts()), (None, None));
}

#[tokio::test]
async fn spec_embed_028_a_change_goes_on_without_its_caller() {
    let host = Host::new();
    let program = Asking::new();
    let agent = started(&host, &program).await;
    let settings = agent.settings();
    let changing = {
        let settings = settings.clone();
        tokio::spawn(async move { settings.set_model("large").await })
    };
    tokio::task::yield_now().await;
    changing.abort();
    let _ = changing.await;
    within(async {
        while !program.sent().is_empty() && settings.model() != "large" {
            tokio::task::yield_now().await;
        }
    })
    .await;
    let sent = !program.sent().is_empty();
    assert_eq!(settings.model() == "large", sent);
}

#[tokio::test]
async fn spec_embed_028_a_setting_is_not_changed_while_the_program_starts() {
    let program = NeverOpens::new();
    let opening = program.opening.clone();
    let agent = Host::new().open(program).await;
    let starting = {
        let agent = agent.clone();
        tokio::spawn(async move { agent.start().await.is_ok() })
    };
    within(opening.notified()).await;
    let settings = agent.settings();
    let refused = within(settings.set_effort(effort("high"))).await;
    assert!(matches!(refused, Err(SettingsError::NotReady(_))));
    within(agent.close(Close::Now)).await.unwrap();
    assert!(!within(starting).await.unwrap());
}
