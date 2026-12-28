use super::*;
use crate::application::agent_profiles::{
    profile_id_from_entropy, AgentProfile, AgentProfiles, BindingApplied, BindingRequest,
    OrganizationGroups, OrganizationRoot, ProfileApplied, ProfileBindings, ProfileChange,
    ProfileName, ProfileSet, TeamProfiles,
};
use crate::application::{ProfileTarget, RegistryApplied, RegistryCaller, TeamRegistryError};
use crate::domain::ProfileId;
use crate::infrastructure::agent_profiles::{TeamProfileStore, SCHEMA};
use nessa_agent_domain::agent_execution::executions::Initiation;
use nessa_agent_ports::agent_execution::commands::MutationFailure;
use nessa_auth_ports::domain::{GroupId, MembershipRole};
use nessa_deployment_core::Revision;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorApplied, ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, ConnectorSet,
    TeamConnector, TeamConnectors, TeamStoreError,
};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

const OFFERED: [&str; 3] = ["claude-model", "test", "second-model"];

struct Groups;

#[async_trait::async_trait]
impl OrganizationRoot for Groups {
    async fn groups(&self, _: &OrganizationId) -> Result<OrganizationGroups, TeamStoreError> {
        Ok(OrganizationGroups {
            root: GroupId::new("root").unwrap(),
            live: ["root", "team", "other"]
                .into_iter()
                .map(|id| GroupId::new(id).unwrap())
                .collect(),
        })
    }
}

struct Priced;

#[async_trait::async_trait]
impl crate::application::TurnPriceStamp for Priced {
    async fn stamp(
        &self,
        _: nessa_agent_launch::spec::EgressProvider,
        _: &ConversationModelId,
    ) -> Result<nessa_agent_launch::protocol::TurnPrices, crate::application::StampRefusal> {
        Ok(nessa_agent_launch::protocol::TurnPrices {
            digest: "ab".repeat(32),
        })
    }
}

#[derive(Default)]
struct Offered {
    missing: std::sync::Mutex<Vec<String>>,
    refused: std::sync::Mutex<Vec<String>>,
    gone_after_a_check: std::sync::Mutex<Option<String>>,
    unrecorded: std::sync::atomic::AtomicBool,
}

impl Offered {
    fn has(&self, model: &str) -> bool {
        !self
            .missing
            .lock()
            .unwrap()
            .iter()
            .any(|each| each == model)
    }
}

#[async_trait::async_trait]
impl crate::application::TeamModels for Offered {
    async fn list(
        &self,
        _: &OrganizationId,
        agent: AgentId,
        _: Option<&nessa_agent_launch::protocol::Payer>,
    ) -> Result<Vec<crate::application::TeamModel>, TeamStoreError> {
        Ok(OFFERED
            .iter()
            .filter(|model| self.has(model))
            .map(|model| crate::application::TeamModel {
                agent,
                model: ConversationModelId::new(*model).unwrap(),
                display_name: (*model).to_owned(),
            })
            .collect())
    }

    async fn offers(&self, paid: crate::application::PaidModel<'_>) -> bool {
        let offered = self.has(paid.model.as_str());
        let gone = self.gone_after_a_check.lock().unwrap().take();
        self.missing.lock().unwrap().extend(gone);
        offered
    }

    async fn record_refusal(
        &self,
        paid: crate::application::PaidModel<'_>,
        conversation: &ConversationId,
        initiator: &nessa_agent_ports::agent_execution::permissions::ActionContext,
    ) -> Result<(), TeamStoreError> {
        if self.unrecorded.load(Ordering::SeqCst) {
            return Err(TeamStoreError::Unavailable("disk full".into()));
        }
        self.refused.lock().unwrap().push(format!(
            "{} {conversation} {}",
            paid.model.as_str(),
            initiator.principal_id()
        ));
        Ok(())
    }
}

struct Team {
    stored: Stored,
    store: Arc<TeamProfileStore>,
    _directory: tempfile::TempDir,
}

struct GoneWhenMoved(Arc<TeamProfileStore>);

#[async_trait::async_trait]
impl ProfileBindings for GoneWhenMoved {
    async fn bind(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        owner: &GroupId,
        request: Option<&BindingRequest>,
    ) -> Result<BindingApplied, TeamStoreError> {
        match request {
            None => Ok(BindingApplied::ProfileGone),
            asked => {
                let bound = self
                    .0
                    .bind(organization, conversation, profile, owner, asked);
                bound.await
            }
        }
    }

    async fn binding_reply(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        request: &BindingRequest,
    ) -> Result<Option<BindingApplied>, TeamStoreError> {
        let reply = self
            .0
            .binding_reply(organization, conversation, profile, request);
        reply.await
    }

    async fn unbind(&self, conversation: &ConversationId) -> Result<(), TeamStoreError> {
        self.0.unbind(conversation).await
    }

    async fn erase(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
    ) -> Result<(), TeamStoreError> {
        self.0.erase(organization, conversation).await
    }

    async fn bound(
        &self,
        conversation: &ConversationId,
    ) -> Result<Option<ProfileId>, TeamStoreError> {
        self.0.bound(conversation).await
    }
}

struct NoAnswer {
    store: Arc<TeamProfileStore>,
    error: TeamStoreError,
    to_repeats_too: bool,
}

impl NoAnswer {
    fn lost(&self, expected: Revision) -> Result<(), TeamStoreError> {
        if self.to_repeats_too || expected != Revision::new(u64::MAX) {
            return Err(self.error.clone());
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl AgentProfiles for NoAnswer {
    async fn read(&self, organization: &OrganizationId) -> Result<ProfileSet, TeamStoreError> {
        AgentProfiles::read(&*self.store, organization).await
    }

    async fn bound_counts(
        &self,
        organization: &OrganizationId,
    ) -> Result<std::collections::BTreeMap<ProfileId, u64>, TeamStoreError> {
        self.store.bound_counts(organization).await
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ProfileChange,
    ) -> Result<ProfileApplied, TeamStoreError> {
        let store = &*self.store;
        let applied = AgentProfiles::apply(store, organization, expected, request, change).await;
        self.lost(expected).and(applied)
    }
}

#[async_trait::async_trait]
impl TeamConnectors for NoAnswer {
    async fn read(&self, organization: &OrganizationId) -> Result<ConnectorSet, TeamStoreError> {
        TeamConnectors::read(&*self.store, organization).await
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<ConnectorApplied, TeamStoreError> {
        let store = &*self.store;
        let applied = TeamConnectors::apply(store, organization, expected, request, change).await;
        self.lost(expected).and(applied)
    }
}

fn team(policy: crate::infrastructure::CedarConversationAccessPolicy) -> Team {
    team_with_wiring(policy, crate::application::ConversationWiring::default())
}

fn team_with_wiring(
    policy: crate::infrastructure::CedarConversationAccessPolicy,
    wiring: crate::application::ConversationWiring,
) -> Team {
    team_over_wired(
        policy,
        |store| TeamProfiles {
            profiles: store.clone(),
            bindings: store.clone(),
            connectors: store.clone(),
            roots: Arc::new(Groups),
            accounts: store,
            prices: Arc::new(Priced),
            models: Arc::new(Offered::default()),
        },
        wiring,
    )
}

fn team_binding(
    policy: crate::infrastructure::CedarConversationAccessPolicy,
    bindings: fn(Arc<TeamProfileStore>) -> Arc<dyn ProfileBindings>,
) -> Team {
    team_over(policy, |store| TeamProfiles {
        profiles: store.clone(),
        bindings: bindings(store.clone()),
        connectors: store.clone(),
        roots: Arc::new(Groups),
        accounts: store,
        prices: Arc::new(Priced),
        models: Arc::new(Offered::default()),
    })
}

fn team_over(
    policy: crate::infrastructure::CedarConversationAccessPolicy,
    stores: impl FnOnce(Arc<TeamProfileStore>) -> TeamProfiles,
) -> Team {
    team_over_wired(
        policy,
        stores,
        crate::application::ConversationWiring::default(),
    )
}

fn team_over_wired(
    policy: crate::infrastructure::CedarConversationAccessPolicy,
    stores: impl FnOnce(Arc<TeamProfileStore>) -> TeamProfiles,
    mut wiring: crate::application::ConversationWiring,
) -> Team {
    let closure = Arc::new(InRootAndTeam);
    let policy: Arc<dyn ConversationAccessPolicyEvaluator> =
        Arc::new(policy.with_groups(closure.clone()));
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("team");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(TeamProfileStore::new(
        nessa_data::SqlStore::sqlite(
            &private.join("team-profiles.sqlite3"),
            SCHEMA,
            nessa_data::Epoch::new(1).unwrap(),
        )
        .unwrap(),
    ));
    wiring.group_closure = Some(closure);
    wiring.team_profiles = Some(stores(store.clone()));
    use crate::conversation_test_support::{mode_agents, AcceptingAudit};
    let stored = stored_with_agents_and_wiring(
        ConversationLimits::default(),
        policy,
        |provider| mode_agents(provider, Arc::new(AcceptingAudit)),
        wiring,
    );
    Team {
        stored,
        store,
        _directory: directory,
    }
}

fn profile(seed: u8, owner: &str) -> AgentProfile {
    AgentProfile {
        id: profile_id_from_entropy([seed; 10]),
        owner: GroupId::new(owner).unwrap(),
        name: ProfileName::new(format!("{owner} profile")).unwrap(),
        agent: AgentId::CLAUDE,
        model: ConversationModelId::new("claude-model").unwrap(),
        approval_mode: ConversationApprovalMode::Ask,
        connectors: Default::default(),
    }
}

async fn save(
    team: &Team,
    role: MembershipRole,
    saved: &AgentProfile,
) -> Result<RegistryApplied, TeamRegistryError> {
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role,
    };
    let (revision, _) = team.stored.service.list_profiles(who, None).await.unwrap();
    team.stored
        .service
        .change_profile(
            who,
            revision,
            &format!("save-{}-{}", saved.id.as_str(), saved.name.as_str()),
            ProfileChange::Save(saved.clone()),
            true,
            Ok(()),
        )
        .await
}

async fn listed(team: &Team, role: MembershipRole) -> Vec<ProfileId> {
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role,
    };
    let (_, listed) = team.stored.service.list_profiles(who, None).await.unwrap();
    listed.into_iter().map(|each| each.profile.id).collect()
}

#[tokio::test]
async fn spec_tprof_004_registry_access() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    let org = profile(2, "root");
    let theirs = profile(3, "other");
    assert!(
        save(&team, MembershipRole::Member, &ours)
            .await
            .unwrap()
            .applied
    );
    assert_eq!(
        save(&team, MembershipRole::Member, &org).await,
        Err(TeamRegistryError::Forbidden)
    );
    assert!(
        save(&team, MembershipRole::Admin, &org)
            .await
            .unwrap()
            .applied
    );
    assert!(
        save(&team, MembershipRole::Admin, &theirs)
            .await
            .unwrap()
            .applied
    );
    assert_eq!(listed(&team, MembershipRole::Member).await, {
        let mut seen = vec![ours.id.clone(), org.id.clone()];
        seen.sort();
        seen
    });
    let renamed = AgentProfile {
        name: ProfileName::new("renamed").unwrap(),
        ..theirs.clone()
    };
    assert_eq!(
        save(&team, MembershipRole::Member, &renamed).await,
        Err(TeamRegistryError::ProfileNotFound)
    );
    assert_eq!(
        save(&team, MembershipRole::Admin, &profile(4, "ghost")).await,
        Err(TeamRegistryError::OwnerNotFound)
    );
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn profile_binding_requests_keep_their_outcome_and_respect_an_existing_choice() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let first = profile(1, "team");
    let second = profile(2, "team");
    save(&team, MembershipRole::Admin, &first).await.unwrap();
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let service = &team.stored.service;
    let bind = |request: &str, profile: &AgentProfile, if_unbound| {
        let mut caller = owner();
        caller.action_id = request.to_owned();
        service.set_profile(chat.clone(), caller, profile.id.clone(), if_unbound)
    };
    let bound = || crate::application::agent_profiles::ProfileBindings::bound(&*team.store, &chat);

    assert_eq!(bound().await.unwrap(), None);
    assert!(bind("first-bind", &first, true).await.unwrap());
    assert!(!bind("same-profile", &first, false).await.unwrap());
    save(&team, MembershipRole::Admin, &second).await.unwrap();
    assert!(bind("later-pick", &second, false).await.unwrap());
    assert!(bind("first-bind", &first, true).await.unwrap());
    assert!(!bind("same-profile", &first, false).await.unwrap());
    assert!(!bind("stale-default", &first, true).await.unwrap());
    assert_eq!(bound().await.unwrap(), Some(second.id.clone()));
    assert!(matches!(
        bind("stale-default", &first, false).await,
        Err(ConversationError::IdempotencyConflict)
    ));
    assert_eq!(bound().await.unwrap(), Some(second.id.clone()));
    assert!(bind("new-pick", &first, false).await.unwrap());
    assert!(bind("other-pick", &second, false).await.unwrap());
    assert!(bind("new-pick", &first, false).await.unwrap());
    assert_eq!(bound().await.unwrap(), Some(second.id.clone()));
    crate::application::agent_profiles::ProfileBindings::unbind(&*team.store, &chat)
        .await
        .unwrap();
    assert!(!bind("stale-default", &first, true).await.unwrap());
    assert_eq!(bound().await.unwrap(), None);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_003_bind_usable() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    let org = profile(2, "root");
    let theirs = profile(3, "other");
    for each in [&ours, &org, &theirs] {
        save(&team, MembershipRole::Admin, each).await.unwrap();
    }
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let own = stored_many(&team.stored, "org", "person", 1, false, |n| n + 2)
        .pop()
        .unwrap();
    let bind = |id: &ConversationId, profile: &AgentProfile| {
        let id = id.clone();
        let profile = profile.id.clone();
        let service = &team.stored.service;
        async move {
            let mut caller = owner();
            caller.action_id = uuid::Uuid::new_v4().to_string();
            match service.set_profile(id, caller, profile, false).await {
                Ok(applied) => Ok(applied),
                Err(ConversationError::ProfileNotUsable) => Err("profile_not_usable"),
                Err(other) => panic!("{other:?}"),
            }
        }
    };
    assert_eq!(bind(&chat, &theirs).await, Err("profile_not_usable"));
    assert_eq!(bind(&chat, &org).await, Ok(true));
    assert_eq!(bind(&chat, &org).await, Ok(false));
    assert_eq!(bind(&chat, &ours).await, Ok(true));
    assert_eq!(bind(&own, &ours).await, Err("profile_not_usable"));
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Member,
    };
    let (revision, listed) = team.stored.service.list_profiles(who, None).await.unwrap();
    assert_eq!(
        listed
            .iter()
            .find(|each| each.profile.id == ours.id)
            .map(|each| each.bound),
        Some(1)
    );
    assert_eq!(
        team.stored
            .service
            .change_profile(
                who,
                revision,
                "remove",
                ProfileChange::Remove(ours.id.clone()),
                false,
                Ok(()),
            )
            .await,
        Err(TeamRegistryError::ProfileInUse)
    );
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_003_profiles_for_a_chat() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    let org = profile(2, "root");
    let theirs = profile(3, "other");
    for each in [&ours, &org, &theirs] {
        save(&team, MembershipRole::Admin, each).await.unwrap();
    }
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let own = stored_many(&team.stored, "org", "person", 1, false, |n| n + 2)
        .pop()
        .unwrap();
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Member,
    };
    let read = |id: &ConversationId| {
        let id = id.clone();
        let service = &team.stored.service;
        async move {
            service
                .profiles_for(who, ProfileTarget::Conversation(&id))
                .await
                .unwrap()
        }
    };
    let ids = |listed: &crate::application::ConversationProfiles| {
        let mut ids: Vec<_> = listed
            .profiles
            .iter()
            .map(|each| each.profile.id.clone())
            .collect();
        ids.sort();
        ids
    };
    let before = read(&chat).await;
    let mut usable = vec![ours.id.clone(), org.id.clone()];
    usable.sort();
    assert_eq!(ids(&before), usable);
    assert_eq!(before.bound, None);
    team.stored
        .service
        .set_profile(chat.clone(), owner(), org.id.clone(), false)
        .await
        .unwrap();
    assert_eq!(read(&chat).await.bound, Some(org.id.clone()));
    assert!(read(&own).await.profiles.is_empty());
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_006_conversation_create() {
    let team = team(
        crate::infrastructure::CedarConversationAccessPolicy::new()
            .unwrap()
            .hosted(),
    );
    let refused = team
        .stored
        .service
        .create(
            id(),
            owner(),
            crate::application::RequestedConversation::default(),
        )
        .await;
    assert!(
        matches!(refused, Err(ConversationError::OwnerRequired)),
        "{refused:?}"
    );
    team.stored.service.shutdown().await.unwrap();
}

#[test]
fn spec_tprof_002_turn_profile() {
    use crate::application::agent_profiles::{profile_for_turn, ProfileSet, TurnProfileRefusal};
    let root = GroupId::new("root").unwrap();
    let owning = GroupId::new("team").unwrap();
    let set = ProfileSet {
        revision: Revision::new(3),
        profiles: [profile(1, "team"), profile(2, "root"), profile(3, "other")]
            .into_iter()
            .map(|each| (each.id.clone(), each))
            .collect(),
    };
    let turn = |bound: Option<u8>| {
        profile_for_turn(
            &owning,
            bound
                .map(|seed| profile_id_from_entropy([seed; 10]))
                .as_ref(),
            &set,
            &root,
        )
        .map(|profile| profile.owner.as_str().to_owned())
    };
    assert_eq!(turn(None), Err(TurnProfileRefusal::Required));
    assert_eq!(turn(Some(9)), Err(TurnProfileRefusal::Required));
    assert_eq!(turn(Some(1)), Ok("team".to_owned()));
    assert_eq!(turn(Some(2)), Ok("root".to_owned()));
    assert_eq!(turn(Some(3)), Err(TurnProfileRefusal::NotUsable));
}

#[tokio::test]
async fn spec_tprof_005_revision_fence() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    save(&team, MembershipRole::Member, &ours).await.unwrap();
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Member,
    };
    let (revision, _) = team.stored.service.list_profiles(who, None).await.unwrap();
    let remove = |expected: Revision, request: &'static str| {
        team.stored.service.change_profile(
            who,
            expected,
            request,
            ProfileChange::Remove(ours.id.clone()),
            false,
            Ok(()),
        )
    };
    assert_eq!(
        remove(Revision::new(revision.get() + 1), "ahead").await,
        Err(TeamRegistryError::Stale(revision))
    );
    let removed = remove(revision, "remove").await.unwrap();
    assert!(removed.applied);
    assert_eq!(
        remove(revision, "remove").await,
        Ok(RegistryApplied {
            applied: false,
            revision: removed.revision
        })
    );
    assert_eq!(
        remove(removed.revision, "again").await,
        Err(TeamRegistryError::ProfileNotFound)
    );
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_change_is_in_doubt_only_when_its_own_save_got_no_answer() {
    let lost = || TeamStoreError::Unavailable("the connection broke".to_owned());
    for (error, to_repeats_too, told) in [
        (lost(), false, TeamRegistryError::Unsettled),
        (lost(), true, TeamRegistryError::Unavailable),
        (
            TeamStoreError::Deposed,
            false,
            TeamRegistryError::Unavailable,
        ),
    ] {
        let policy = crate::infrastructure::CedarConversationAccessPolicy::new().unwrap();
        let team = team_over(policy, |store| {
            let lossy = Arc::new(NoAnswer {
                store: store.clone(),
                error,
                to_repeats_too,
            });
            TeamProfiles {
                profiles: lossy.clone(),
                bindings: store.clone(),
                connectors: lossy,
                roots: Arc::new(Groups),
                accounts: store,
                prices: Arc::new(Priced),
                models: Arc::new(Offered::default()),
            }
        });
        let ours = profile(1, "team");
        assert_eq!(save(&team, MembershipRole::Admin, &ours).await, Err(told));
        let connector = TeamConnector {
            id: ConnectorId::from_entropy([1; 10]),
            owner: GroupId::new("team").unwrap(),
            kind: ConnectorKind::remote_mcp("https://slack.example/mcp").unwrap(),
            name: ConnectorName::new("Slack").unwrap(),
        };
        let caller = owner();
        let who = RegistryCaller {
            caller: &caller,
            role: MembershipRole::Admin,
        };
        let service = &team.stored.service;
        let made = ConnectorChange::Create(connector);
        let made = service.change_connector(who, Revision::new(0), "make", made);
        assert_eq!(made.await, Err(told));
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn spec_tprof_005_replay_before_current_checks() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Member,
    };
    let (revision, _) = team.stored.service.list_profiles(who, None).await.unwrap();
    let saving = |now: Result<(), TeamRegistryError>| {
        team.stored.service.change_profile(
            who,
            revision,
            "save-once",
            ProfileChange::Save(ours.clone()),
            true,
            now,
        )
    };
    let unknown = || Err(TeamRegistryError::ModelUnknown);
    let saved = saving(Ok(())).await.unwrap();
    assert!(saved.applied);
    assert_eq!(
        saving(unknown()).await,
        Ok(RegistryApplied {
            applied: false,
            revision: saved.revision
        })
    );
    let fresh = team.stored.service.change_profile(
        who,
        saved.revision,
        "save-new",
        ProfileChange::Save(profile(2, "team")),
        true,
        unknown(),
    );
    assert_eq!(fresh.await, Err(TeamRegistryError::ModelUnknown));
    let taken = team.stored.service.change_profile(
        who,
        saved.revision,
        "save-again",
        ProfileChange::Save(AgentProfile {
            name: ProfileName::new("renamed").unwrap(),
            ..ours.clone()
        }),
        true,
        Ok(()),
    );
    assert_eq!(taken.await, Err(TeamRegistryError::Reused));
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_005_replay_at_a_refreshed_revision() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    let first = owner();
    let other = caller("org", "someone");
    let as_member = |caller| RegistryCaller {
        caller,
        role: MembershipRole::Member,
    };
    let saving = |caller, revision| {
        team.stored.service.change_profile(
            as_member(caller),
            revision,
            "save-once",
            ProfileChange::Save(ours.clone()),
            true,
            Ok(()),
        )
    };
    let saved = saving(&first, Revision::new(0)).await.unwrap();
    assert!(saved.applied);
    assert_eq!(
        saving(&first, saved.revision).await,
        Ok(RegistryApplied {
            applied: false,
            revision: saved.revision
        })
    );
    assert_eq!(
        saving(&other, saved.revision).await,
        Err(TeamRegistryError::ProfileNotFound)
    );
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_003_inherit_profile() {
    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let ours = profile(1, "team");
    save(&team, MembershipRole::Admin, &ours).await.unwrap();
    let mut chats = stored_owned(&team.stored, "org", ("group", "team"), 2, false, |n| n + 1);
    let source = chats.pop().unwrap();
    let fork = chats.pop().unwrap();
    let own = stored_many(&team.stored, "org", "person", 1, false, |n| n + 5)
        .pop()
        .unwrap();
    let elsewhere = stored_owned(&team.stored, "org", ("group", "other"), 1, false, |n| n + 9)
        .pop()
        .unwrap();
    let service = &team.stored.service;
    service
        .set_profile(source.clone(), owner(), ours.id.clone(), false)
        .await
        .unwrap();
    for created in [&fork, &own, &elsewhere] {
        service
            .inherit_profile(&owner(), &source, created)
            .await
            .unwrap();
    }
    service
        .inherit_profile(&owner(), &source, &fork)
        .await
        .unwrap();
    let caller = owner();
    let (_, listed) = service
        .list_profiles(
            RegistryCaller {
                caller: &caller,
                role: MembershipRole::Admin,
            },
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        listed
            .iter()
            .find(|each| each.profile.id == ours.id)
            .map(|each| each.bound),
        Some(2)
    );
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_tprof_003_transfer_moves_then_binds() {
    use nessa_auth_ports::domain::{Owner, OwnerRef};
    let team = team_with_wiring(
        crate::infrastructure::CedarConversationAccessPolicy::new().unwrap(),
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    );
    let ours = profile(1, "team");
    let org = profile(2, "root");
    for each in [&ours, &org] {
        save(&team, MembershipRole::Admin, each).await.unwrap();
    }
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let service = &team.stored.service;
    service
        .set_profile(chat.clone(), owner(), ours.id.clone(), false)
        .await
        .unwrap();
    let organization = OrganizationId::new("org").unwrap();
    let to_root = Owner::new(
        organization.clone(),
        OwnerRef::Group(GroupId::new("root").unwrap()),
    );
    let work = crate::application::TransferredWork::Conversation(chat.clone());
    let refused = service
        .transfer_owner(&owner(), &work, to_root.clone(), None)
        .await;
    assert!(
        matches!(
            refused,
            Err(crate::application::ChannelError::ProfileNotUsable)
        ),
        "{refused:?}"
    );
    let bound = |id: &ProfileId| {
        let id = id.clone();
        async move {
            let caller = owner();
            service
                .list_profiles(
                    RegistryCaller {
                        caller: &caller,
                        role: MembershipRole::Admin,
                    },
                    None,
                )
                .await
                .unwrap()
                .1
                .into_iter()
                .find(|each| each.profile.id == id)
                .map(|each| each.bound)
        }
    };
    assert_eq!(bound(&ours.id).await, Some(1));
    service
        .transfer_owner(&owner(), &work, to_root.clone(), Some(&org.id))
        .await
        .unwrap();
    assert_eq!(bound(&ours.id).await, Some(0));
    assert_eq!(bound(&org.id).await, Some(1));
    service
        .transfer_owner(&owner(), &work, to_root, Some(&org.id))
        .await
        .unwrap();
    assert_eq!(bound(&org.id).await, Some(1));
    service
        .transfer_owner(
            &owner(),
            &work,
            Owner::person(
                organization,
                nessa_auth_ports::domain::PrincipalId::new("person").unwrap(),
            ),
            None,
        )
        .await
        .unwrap();
    assert_eq!(bound(&org.id).await, Some(0));
    team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_profile_that_goes_after_the_chat_moved_does_not_say_that_nothing_moved() {
    use crate::application::{ChannelError, TransferredWork};
    use nessa_auth_ports::domain::{Owner, OwnerRef};
    let policy = crate::infrastructure::CedarConversationAccessPolicy::new().unwrap();
    let team = team_over_wired(
        policy,
        |store| TeamProfiles {
            profiles: store.clone(),
            bindings: Arc::new(GoneWhenMoved(store.clone())),
            connectors: store.clone(),
            roots: Arc::new(Groups),
            accounts: store,
            prices: Arc::new(Priced),
            models: Arc::new(Offered::default()),
        },
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    );
    let org = profile(2, "root");
    save(&team, MembershipRole::Admin, &org).await.unwrap();
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let to = Owner::new(
        OrganizationId::new("org").unwrap(),
        OwnerRef::Group(GroupId::new("root").unwrap()),
    );
    let work = TransferredWork::Conversation(chat.clone());
    let service = &team.stored.service;
    let cut_short = service
        .transfer_owner(&owner(), &work, to.clone(), Some(&org.id))
        .await;
    assert!(
        matches!(cut_short, Err(ChannelError::Unavailable)),
        "{cut_short:?}"
    );
    let moved = ConversationRepository::load(team.stored.store.as_ref(), &chat).await;
    assert_eq!(moved.unwrap().unwrap().owner(), &to);
    service.shutdown().await.unwrap();
}

struct HalfMoved {
    team: Team,
    store: nessa_artifacts::application::ArtifactStore,
    artifacts: Arc<nessa_chat_artifacts::ChatArtifacts>,
    chat: ConversationId,
    artifact: nessa_agent_ports::agent_execution::sessions::ArtifactId,
    to: nessa_auth_ports::domain::Owner,
}

impl HalfMoved {
    async fn owner(&self) -> Option<nessa_auth_ports::domain::Owner> {
        self.store
            .artifact(self.artifact)
            .await
            .unwrap()
            .map(|artifact| artifact.owner.owner)
    }

    async fn transfer(&self) -> Result<(), String> {
        let work = crate::application::TransferredWork::Conversation(self.chat.clone());
        self.team
            .stored
            .service
            .transfer_owner(&owner(), &work, self.to.clone(), None)
            .await
            .map(drop)
            .map_err(|error| format!("{error:?}"))
    }
}

async fn half_moved() -> HalfMoved {
    use crate::conversation_test_support::{artifact_store_wiring, publish_named};
    use nessa_agent_ports::agent_execution::sessions::ArtifactId;
    use nessa_artifacts::{
        application::ArtifactStore,
        infrastructure::{Faults, FaultyRecords, MemoryBytes, MemoryRecords, RecordsFault},
    };
    use nessa_auth_ports::domain::{Owner, OwnerRef};
    let faults = Faults::default();
    let store = ArtifactStore::new(
        Arc::new(FaultyRecords::new(
            Arc::new(MemoryRecords::default()),
            faults.clone(),
        )),
        Arc::new(MemoryBytes::default()),
    );
    let (chat_parts, built_artifacts) = artifact_store_wiring(store.clone());
    let team = team_with_wiring(
        crate::infrastructure::CedarConversationAccessPolicy::new().unwrap(),
        crate::application::ConversationWiring {
            chat_parts: Some(chat_parts),
            ..Default::default()
        },
    );
    let artifacts = built_artifacts.get();
    let chat = stored_owned(&team.stored, "org", ("person", "person"), 1, false, |n| {
        n + 1
    })
    .pop()
    .unwrap();
    let load = || async {
        ConversationRepository::load(team.stored.store.as_ref(), &chat)
            .await
            .unwrap()
            .unwrap()
    };
    publish_named(&store, &load().await, 1).await;
    let to = Owner::new(
        OrganizationId::new("org").unwrap(),
        OwnerRef::Group(GroupId::new("team").unwrap()),
    );
    faults.next(RecordsFault::Offline);
    let work = crate::application::TransferredWork::Conversation(chat.clone());
    let cut_short = team
        .stored
        .service
        .transfer_owner(&owner(), &work, to.clone(), None)
        .await;
    assert!(
        matches!(cut_short, Err(crate::application::ChannelError::Storage)),
        "{cut_short:?}"
    );
    assert_eq!(load().await.owner(), &to);
    let moved = HalfMoved {
        team,
        store,
        artifacts,
        chat,
        artifact: ArtifactId::from_bytes([1; 16]),
        to,
    };
    assert_ne!(moved.owner().await, Some(moved.to.clone()));
    moved
}

#[tokio::test]
async fn spec_artstore_012_a_transfer_that_failed_halfway_is_finished_when_repeated() {
    let half = half_moved().await;
    half.transfer().await.unwrap();
    assert_eq!(half.owner().await, Some(half.to.clone()));
    half.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_012_a_delete_after_a_half_done_transfer_deletes_the_artifact() {
    let half = half_moved().await;
    let service = &half.team.stored.service;
    for _ in 0..2 {
        half.artifacts
            .delete_artifact(nessa_chat_ports::ChatCaller::from(&owner()), half.artifact)
            .await
            .unwrap();
        assert_eq!(half.owner().await, None);
    }
    let kept = half.store.audit(half.artifact).await.unwrap();
    assert!(kept
        .iter()
        .any(|entry| entry.action == nessa_artifacts::application::AuditAction::OwnerMoved));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_012_a_comment_after_a_half_done_transfer_finishes_it() {
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk};
    let half = half_moved().await;
    let service = &half.team.stored.service;
    let ask = CommentAsk::Thread {
        version: 1,
        anchor: None,
        text: nessa_artifacts::domain::CommentText::new("clearer").unwrap(),
    };
    let who = nessa_chat_ports::ChatCaller::from(&owner());
    half.artifacts
        .write_artifact_comment(
            ArtifactReach::Artifact,
            who.clone(),
            who,
            half.artifact,
            ask,
        )
        .await
        .unwrap();
    assert_eq!(half.owner().await, Some(half.to.clone()));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_012_a_refused_change_by_the_artifacts_id_moves_no_owner() {
    use nessa_chat_artifacts::{ArtifactReach, CommentAsk};
    let half = half_moved().await;
    let service = &half.team.stored.service;
    let before = half.owner().await;
    let stranger = || {
        let mut caller = owner();
        caller.principal_id = PrincipalId::new("stranger").unwrap();
        nessa_chat_ports::ChatCaller::from(&caller)
    };
    let ask = CommentAsk::Thread {
        version: 1,
        anchor: None,
        text: nessa_artifacts::domain::CommentText::new("clearer").unwrap(),
    };
    assert!(half
        .artifacts
        .write_artifact_comment(
            ArtifactReach::Artifact,
            stranger(),
            stranger(),
            half.artifact,
            ask,
        )
        .await
        .is_err());
    assert!(half
        .artifacts
        .delete_artifact(stranger(), half.artifact)
        .await
        .is_err());
    assert!(half
        .artifacts
        .unlink_artifact(stranger(), half.artifact, half.chat.clone())
        .await
        .is_err());
    assert_eq!(half.owner().await, before);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_013_erasing_an_owner_spares_what_a_half_done_transfer_gave_away() {
    let half = half_moved().await;
    let service = &half.team.stored.service;
    service.delete_principal(&owner()).await.unwrap();
    assert!(half.owner().await.is_some());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_conn_008_profile_stand_ins() {
    use nessa_mcp_authorization::application::team_connectors::{
        ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, TeamConnector, TeamConnectors,
    };
    use nessa_mcp_servers::application::{TeamSession, TeamStandIn};
    async fn stand_in_team(
        audit: Option<Arc<UseAudit>>,
    ) -> (
        Team,
        ConnectorId,
        ConnectorId,
        ConnectorId,
        ConversationId,
        ConversationId,
    ) {
        let team = team_with_wiring(
            crate::infrastructure::CedarConversationAccessPolicy::new().unwrap(),
            crate::application::ConversationWiring {
                connector_use_audit: audit
                    .map(|audit| audit as Arc<dyn crate::application::ConnectorUseAudit>),
                ..Default::default()
            },
        );
        let org = OrganizationId::new("org").unwrap();
        let connector = |id: &str, name: &str, url: &str| TeamConnector {
            id: ConnectorId::new(id).unwrap(),
            owner: GroupId::new("team").unwrap(),
            kind: ConnectorKind::RemoteMcp {
                url: url.parse().unwrap(),
            },
            name: ConnectorName::new(name).unwrap(),
        };
        let linear = connector("cn_aaaaaaaaaa", "linear", "https://linear.example/mcp");
        let slack = connector("cn_bbbbbbbbbb", "slack", "https://slack.example/mcp");
        let mut foreign = connector("cn_cccccccccc", "foreign", "https://foreign.example/mcp");
        foreign.owner = GroupId::new("other").unwrap();
        for (revision, each) in [(0, &linear), (1, &slack), (2, &foreign)] {
            TeamConnectors::apply(
                team.store.as_ref(),
                &org,
                Revision::new(revision),
                &format!("create-{}", each.id.as_str()),
                ConnectorChange::Create(each.clone()),
            )
            .await
            .unwrap();
        }
        let ours = profile(1, "team");
        save(&team, MembershipRole::Admin, &ours).await.unwrap();
        let caller = owner();
        let admin = RegistryCaller {
            caller: &caller,
            role: MembershipRole::Admin,
        };
        let (revision, _) = team
            .stored
            .service
            .list_profiles(admin, None)
            .await
            .unwrap();
        team.stored
            .service
            .change_profile(
                admin,
                revision,
                "attach-linear",
                ProfileChange::Attach(ours.id.clone(), linear.id.clone()),
                false,
                Ok(()),
            )
            .await
            .unwrap();
        let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
            .pop()
            .unwrap();
        let own = stored_many(&team.stored, "org", "person", 1, false, |n| n + 2)
            .pop()
            .unwrap();
        let service = &team.stored.service;
        assert_eq!(
            service.team_session(&chat).await,
            TeamSession::Team(Vec::new())
        );
        service
            .set_profile(chat.clone(), owner(), ours.id.clone(), false)
            .await
            .unwrap();
        assert_eq!(
            service.team_session(&chat).await,
            TeamSession::Team(vec![TeamStandIn {
                organization: org.clone(),
                connector: linear.id.clone(),
                name: "linear".into(),
                url: "https://linear.example/mcp".parse().unwrap(),
            }])
        );
        assert_eq!(service.team_session(&own).await, TeamSession::Personal);
        (team, linear.id, slack.id, foreign.id, chat, own)
    }

    let (unwired, linear_id, _, _, unwired_chat, _) = stand_in_team(None).await;
    assert!(
        matches!(
            unwired
                .stored
                .service
                .connector_use(&unwired_chat, &linear_id, "tools/call")
                .await,
            Err(ConversationError::Audit)
        ),
        "a decision that cannot be recorded is refused"
    );
    unwired.stored.service.shutdown().await.unwrap();

    let audit = Arc::new(UseAudit::default());
    let (team, linear_id, slack_id, foreign_id, chat, own) =
        stand_in_team(Some(audit.clone())).await;
    let service = &team.stored.service;
    audit.1.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(
        matches!(
            service.connector_use(&chat, &linear_id, "tools/call").await,
            Err(ConversationError::Audit)
        ),
        "a decision its sink fails to record is refused"
    );
    audit.1.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(service
        .connector_use(&chat, &foreign_id, "tools/call")
        .await
        .is_err());
    assert!(service
        .connector_use(&chat, &slack_id, "tools/call")
        .await
        .is_err());
    assert!(
        service
            .connector_use(&chat, &linear_id, "tools/call")
            .await
            .is_err(),
        "no turn is running"
    );
    assert!(service
        .connector_use(&own, &linear_id, "resources/read")
        .await
        .is_err());
    let recorded = audit.0.lock().unwrap().clone();
    assert_eq!(recorded.len(), 4, "every refusal is recorded");
    assert!(recorded.iter().all(|record| !record.allowed));
    assert_eq!(recorded[2].connector, linear_id.as_str());
    assert_eq!(recorded[2].conversation, chat);
    assert_eq!(recorded[3].method, "resources/read");
    assert_eq!(recorded[3].conversation, own);
    service.shutdown().await.unwrap();
}

#[derive(Default)]
struct UseAudit(
    std::sync::Mutex<Vec<crate::application::ConnectorUseAuditRecord>>,
    std::sync::atomic::AtomicBool,
);

impl crate::application::ConnectorUseAudit for UseAudit {
    fn record(
        &self,
        record: crate::application::ConnectorUseAuditRecord,
    ) -> crate::application::ConversationFuture<'_, ()> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Audit) });
        }
        self.0.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn spec_conn_011_github_connectors_of_the_profile() {
    use nessa_mcp_authorization::application::team_connectors::{
        ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, TeamConnector, TeamConnectors,
    };
    let audit = Arc::new(UseAudit::default());
    let team = team_with_wiring(
        crate::infrastructure::CedarConversationAccessPolicy::new().unwrap(),
        crate::application::ConversationWiring {
            connector_use_audit: Some(audit.clone()),
            ..Default::default()
        },
    );
    let org = OrganizationId::new("org").unwrap();
    let github = |id: &str, owner: &str, host: &str| TeamConnector {
        id: ConnectorId::new(id).unwrap(),
        owner: GroupId::new(owner).unwrap(),
        kind: ConnectorKind::GithubApp {
            app: 7,
            installation: 42,
            host: host.into(),
        },
        name: ConnectorName::new("repos").unwrap(),
    };
    let ours = github("cn_aaaaaaaaaa", "team", "github.com");
    let foreign = github("cn_bbbbbbbbbb", "other", "ghe.example");
    for (revision, each) in [(0, &ours), (1, &foreign)] {
        TeamConnectors::apply(
            team.store.as_ref(),
            &org,
            Revision::new(revision),
            &format!("create-{}", each.id.as_str()),
            ConnectorChange::Create(each.clone()),
        )
        .await
        .unwrap();
    }
    let chosen = profile(1, "team");
    save(&team, MembershipRole::Admin, &chosen).await.unwrap();
    let caller = owner();
    let admin = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Admin,
    };
    let (revision, _) = team
        .stored
        .service
        .list_profiles(admin, None)
        .await
        .unwrap();
    team.stored
        .service
        .change_profile(
            admin,
            revision,
            "attach-github",
            ProfileChange::Attach(chosen.id.clone(), ours.id.clone()),
            false,
            Ok(()),
        )
        .await
        .unwrap();
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let own = stored_many(&team.stored, "org", "person", 1, false, |n| n + 2)
        .pop()
        .unwrap();
    let unbound = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 3)
        .pop()
        .unwrap();
    let service = &team.stored.service;
    service
        .set_profile(chat.clone(), owner(), chosen.id.clone(), false)
        .await
        .unwrap();
    assert_eq!(service.github_hosts(&chat).await.unwrap(), ["github.com"]);
    assert!(service.github_hosts(&own).await.unwrap().is_empty());
    assert!(service.github_hosts(&unbound).await.unwrap().is_empty());
    assert!(matches!(
        service.github_installation(&chat, "ghe.example").await,
        Err(ConversationError::ProfileNotUsable)
    ));
    let refused = audit
        .0
        .lock()
        .unwrap()
        .pop()
        .expect("a refusal is recorded");
    assert_eq!(
        (
            refused.connector.as_str(),
            refused.host.as_deref(),
            refused.reason.as_deref(),
            refused.allowed
        ),
        (
            "",
            Some("ghe.example"),
            Some("no_connector_for_host"),
            false
        )
    );
    assert!(
        service
            .github_installation(&chat, "github.com")
            .await
            .is_err(),
        "no turn is running"
    );
    assert!(service
        .connector_use(&chat, &ours.id, "tools/call")
        .await
        .is_err());
    let recorded = audit.0.lock().unwrap().clone();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0].method, "git/credential");
    assert_eq!(recorded[0].connector, ours.id.as_str());
    assert_eq!(recorded[0].host.as_deref(), Some("github.com"));
    assert!(!recorded[0].allowed);
    assert_eq!(recorded[1].method, "tools/call");
    assert!(!refused.undecided);
    assert!(recorded[0].undecided, "no agent of the chat was running");
    assert!(!recorded[1].undecided, "it is a connector of another kind");
    let without_profile = service.github_installation(&unbound, "github.com").await;
    assert!(matches!(
        without_profile,
        Err(ConversationError::ProfileRequired)
    ));
    let refused = audit.0.lock().unwrap().pop().unwrap();
    assert!(!refused.allowed && !refused.undecided);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_model_070_guarded_send_aligns_to_the_bound_profile_once() {
    use crate::application::model_accounts::{ModelAccountChange, ModelAccountStore};
    use nessa_agent_domain::agent_execution::executions::Initiation;
    use nessa_agent_launch::spec::EgressProvider;
    use nessa_agent_ports::agent_execution::commands::MutationFailure;
    use nessa_session_store::RecordStorage;

    let team = team(crate::infrastructure::CedarConversationAccessPolicy::new().unwrap());
    let first = AgentProfile {
        model: ConversationModelId::new("test").unwrap(),
        ..profile(1, "team")
    };
    let second = AgentProfile {
        model: ConversationModelId::new("second-model").unwrap(),
        ..profile(2, "team")
    };
    for item in [&first, &second] {
        save(&team, MembershipRole::Admin, item).await.unwrap();
    }
    ModelAccountStore::apply(
        &*team.store,
        &owner().organization_id,
        Revision::new(0),
        "key",
        ModelAccountChange::KeySet {
            group: first.owner.clone(),
            provider: EgressProvider::Anthropic,
        },
        &"ab".repeat(32),
    )
    .await
    .unwrap();
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    damage(
        &team.stored,
        "UPDATE conversations SET model = 'test' WHERE id = ?1",
        &chat,
    );
    let service = &team.stored.service;
    let storage = Arc::new(RecordStorage::new(team._directory.path().join("records")).unwrap());
    let acting = |request: &str| ConversationCaller {
        action_id: request.to_owned(),
        ..owner()
    };
    let send = |request: &str, expected: &AgentProfile| {
        service.submit_command(
            storage.clone(),
            chat.clone(),
            acting(request),
            Initiation::owner(),
            true,
            request.to_owned(),
            SubmittedMessage {
                text: request.to_owned(),
                expected_selection: Some((expected.agent, expected.model.clone())),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
    };
    service
        .set_profile(chat.clone(), acting("a"), first.id.clone(), false)
        .await
        .unwrap();
    let admitted = send("on-first", &first).await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !service
            .read(chat.clone(), owner())
            .await
            .unwrap()
            .messages
            .iter()
            .any(|row| {
                row.execution_id == "on-first"
                    && row.status == nessa_session_view::view::ConversationMessageStatus::Completed
            })
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    service
        .set_profile(chat.clone(), acting("b"), second.id.clone(), false)
        .await
        .unwrap();
    assert!(matches!(
        send("stale", &first).await,
        Err(MutationFailure::Target(ConversationError::SelectionChanged))
    ));
    assert!(team
        .stored
        .provider
        .model_updates
        .lock()
        .unwrap()
        .is_empty());
    let principal = owner();
    let who = RegistryCaller {
        caller: &principal,
        role: MembershipRole::Admin,
    };
    let (revision, _) = service.list_profiles(who, None).await.unwrap();
    let (resume, gate) = oneshot::channel();
    *team.stored.provider.model_gate.lock().unwrap() = Some(gate);
    let sending = send("on-second", &second);
    tokio::pin!(sending);
    tokio::select! {
        _= team.stored.provider.model_started.notified() => (),
        _= &mut sending => panic!("turn answered before alignment"),
    }
    let edited = AgentProfile {
        model: first.model.clone(),
        ..second.clone()
    };
    let edit = service
        .change_profile(
            who,
            revision,
            "edit-during-send",
            ProfileChange::Save(edited),
            false,
            Ok(()),
        )
        .await
        .unwrap();
    assert!(edit.applied);
    resume.send(()).unwrap();
    let changed = sending.await.unwrap();
    assert!(changed.delivery.is_some());
    let replay = send("on-second", &second).await.unwrap();
    assert_eq!(changed.progress, replay.progress);
    assert!(replay.delivery.is_none());
    let original = send("on-first", &first).await.unwrap();
    assert_eq!(original.progress, admitted.progress);
    assert!(original.delivery.is_none());
    tokio::time::timeout(Duration::from_secs(5), async {
        while !service
            .read(chat.clone(), owner())
            .await
            .unwrap()
            .messages
            .iter()
            .any(|row| {
                row.execution_id == "on-second"
                    && row.status == nessa_session_view::view::ConversationMessageStatus::Completed
            })
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let saved = team
        .stored
        .storage
        .read_committed(crate::application::conversation_session(&chat))
        .await
        .unwrap()
        .unwrap();
    let invocation = saved
        .snapshot()
        .unwrap()
        .invocations
        .iter()
        .find(|inv| inv.request.execution_id.as_str() == "on-second")
        .unwrap();
    let facts =
        crate::application::TeamTurnFacts::decode(invocation.host_facts.as_ref().unwrap()).unwrap();
    assert_eq!(facts.profile_revision, revision);
    assert_eq!(facts.profile, second.id);
    assert_eq!(facts.model, second.model);
    assert_eq!(facts.agent, second.agent);
    let record = ConversationRepository::load(&*team.stored.store, &chat)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.model(), &second.model);
    assert_eq!(team.stored.provider.model_updates.lock().unwrap().len(), 1);
    assert_eq!(team.stored.provider.messages.lock().unwrap().len(), 2);
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_artstore_012_an_edit_by_the_artifacts_id_asks_the_new_owner_and_holds_it() {
    let half = half_moved().await;
    let service = &half.team.stored.service;
    let mut stranger = owner();
    stranger.principal_id = PrincipalId::new("stranger").unwrap();
    assert!(matches!(
        half.artifacts
            .editable_artifact(
                &nessa_chat_ports::ChatCaller::from(&stranger),
                half.artifact
            )
            .await,
        Err(nessa_chat_ports::ChatPortError::ArtifactNotFound)
    ));
    let edit = half
        .artifacts
        .editable_artifact(&nessa_chat_ports::ChatCaller::from(&owner()), half.artifact)
        .await;
    let (artifact, admitted) = edit.unwrap();
    assert_eq!(artifact.owner.owner, half.to);
    let mut moving = Box::pin(half.transfer());
    let brief = std::time::Duration::from_millis(50);
    assert!(tokio::time::timeout(brief, &mut moving).await.is_err());
    drop(admitted);
    moving.await.unwrap();
    service.shutdown().await.unwrap();
}

fn profiles_with(
    store: Arc<TeamProfileStore>,
    models: Arc<dyn crate::application::TeamModels>,
) -> TeamProfiles {
    TeamProfiles {
        profiles: store.clone(),
        bindings: store.clone(),
        connectors: store.clone(),
        roots: Arc::new(Groups),
        accounts: store,
        prices: Arc::new(Priced),
        models,
    }
}

async fn team_key(team: &Team) {
    use crate::application::model_accounts::{ModelAccountChange, ModelAccountStore};
    ModelAccountStore::apply(
        &*team.store,
        &owner().organization_id,
        Revision::new(0),
        "key",
        ModelAccountChange::KeySet {
            group: GroupId::new("team").unwrap(),
            provider: nessa_agent_launch::spec::EgressProvider::Anthropic,
        },
        &"ab".repeat(32),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn spec_macc_008_a_profile_whose_model_the_key_lacks_is_not_offered_to_a_chat() {
    let offered = Arc::new(Offered::default());
    let policy = crate::infrastructure::CedarConversationAccessPolicy::new().unwrap();
    let team = team_over(policy, |store| profiles_with(store, offered.clone()));
    let kept = profile(1, "team");
    let missing = AgentProfile {
        model: ConversationModelId::new("second-model").unwrap(),
        ..profile(2, "root")
    };
    for each in [&kept, &missing] {
        save(&team, MembershipRole::Admin, each).await.unwrap();
    }
    let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
        .pop()
        .unwrap();
    let caller = owner();
    let who = RegistryCaller {
        caller: &caller,
        role: MembershipRole::Member,
    };
    let service = &team.stored.service;
    let shown = || async {
        let target = ProfileTarget::Conversation(&chat);
        let listed = service.profiles_for(who, target).await.unwrap();
        listed.profiles.len()
    };
    let ours = GroupId::new("team").unwrap();
    let models = || async {
        let listed = service
            .team_models(who, &ours, None)
            .await
            .unwrap()
            .unwrap();
        listed
            .into_iter()
            .filter(|each| each.agent == AgentId::CLAUDE)
            .map(|each| each.display_name)
            .collect::<Vec<_>>()
    };
    assert_eq!((shown().await, models().await.len()), (2, 3));
    offered.missing.lock().unwrap().push("second-model".into());
    assert_eq!(shown().await, 1);
    assert_eq!(models().await, ["claude-model", "test"]);
    assert_eq!(listed(&team, MembershipRole::Admin).await.len(), 2);
    let theirs = GroupId::new("other").unwrap();
    assert_eq!(service.team_models(who, &theirs, None).await.unwrap(), None);
    service.shutdown().await.unwrap();
}

struct OnTheKey {
    team: Team,
    offered: Arc<Offered>,
    chat: ConversationId,
    kept: AgentProfile,
    missing: AgentProfile,
}

impl OnTheKey {
    async fn new() -> Self {
        Self::with_wiring(crate::application::ConversationWiring::default()).await
    }

    async fn with_wiring(wiring: crate::application::ConversationWiring) -> Self {
        let offered = Arc::new(Offered::default());
        let policy = crate::infrastructure::CedarConversationAccessPolicy::new().unwrap();
        let team = team_over_wired(
            policy,
            |store| profiles_with(store, offered.clone()),
            wiring,
        );
        let kept = AgentProfile {
            model: ConversationModelId::new("test").unwrap(),
            ..profile(1, "team")
        };
        let missing = AgentProfile {
            model: ConversationModelId::new("second-model").unwrap(),
            ..profile(2, "team")
        };
        for each in [&kept, &missing] {
            save(&team, MembershipRole::Admin, each).await.unwrap();
        }
        team_key(&team).await;
        let chat = stored_owned(&team.stored, "org", ("group", "team"), 1, false, |n| n + 1)
            .pop()
            .unwrap();
        damage(
            &team.stored,
            "UPDATE conversations SET model = 'test' WHERE id = ?1",
            &chat,
        );
        Self {
            team,
            offered,
            chat,
            kept,
            missing,
        }
    }

    fn acting(request: &str) -> ConversationCaller {
        ConversationCaller {
            action_id: request.to_owned(),
            ..owner()
        }
    }

    async fn bind(&self, request: &str, profile: &AgentProfile) {
        self.team
            .stored
            .service
            .set_profile(
                self.chat.clone(),
                Self::acting(request),
                profile.id.clone(),
                false,
            )
            .await
            .unwrap();
    }

    async fn send(&self, request: &str) -> Result<(), ConversationError> {
        let message = SubmittedMessage {
            text: request.to_owned(),
            ..Default::default()
        };
        self.team
            .stored
            .service
            .submit(
                self.chat.clone(),
                Self::acting(request),
                request.to_owned(),
                message,
                SubmissionMode::Queue,
            )
            .await
            .map(|_| ())
    }

    fn refusal(&self, model: &str) -> String {
        let who = owner().principal_id;
        format!("{model} {} {}", self.chat, who.as_str())
    }

    async fn nothing_sent(&self) {
        let provider = &self.team.stored.provider;
        assert!(provider.model_updates.lock().unwrap().is_empty());
        assert!(provider.messages.lock().unwrap().is_empty());
        let service = &self.team.stored.service;
        let view = service.read(self.chat.clone(), owner()).await.unwrap();
        assert!(view.messages.is_empty());
    }
}

#[tokio::test]
async fn spec_macc_009_a_turn_on_a_model_the_key_lacks_is_refused_before_anything_is_sent() {
    let on = OnTheKey::new().await;
    on.offered
        .missing
        .lock()
        .unwrap()
        .push("second-model".into());
    on.bind("bind", &on.missing).await;
    assert!(matches!(
        on.send("on-missing").await,
        Err(ConversationError::ModelNotOfferedByProvider)
    ));
    let refused = [on.refusal("second-model")];
    assert_eq!(*on.offered.refused.lock().unwrap(), refused);
    on.nothing_sent().await;

    on.offered.unrecorded.store(true, Ordering::SeqCst);
    assert!(matches!(
        on.send("unrecorded").await,
        Err(ConversationError::Audit)
    ));
    on.nothing_sent().await;

    on.bind("again", &on.kept).await;
    on.send("on-kept").await.unwrap();
    assert_eq!(*on.offered.refused.lock().unwrap(), refused);
    on.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_009_a_model_that_leaves_the_key_after_the_first_check_is_still_refused() {
    let on = OnTheKey::new().await;
    on.bind("bind", &on.kept).await;
    *on.offered.gone_after_a_check.lock().unwrap() = Some("test".into());
    assert!(matches!(
        on.send("while-it-leaves").await,
        Err(ConversationError::ModelNotOfferedByProvider)
    ));
    assert_eq!(*on.offered.refused.lock().unwrap(), [on.refusal("test")]);
    assert!(on.team.stored.provider.messages.lock().unwrap().is_empty());
    on.team.stored.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_macc_009_a_send_that_names_the_missing_model_is_refused_as_not_offered() {
    let commands = tempfile::tempdir().unwrap();
    let receipts = Arc::new(RecordStorage::new(commands.path().join("receipts")).unwrap());
    let on = OnTheKey::with_wiring(crate::application::ConversationWiring {
        commands: Some(receipts.clone()),
        ..Default::default()
    })
    .await;
    let service = &on.team.stored.service;
    on.bind("bind", &on.missing).await;
    on.offered
        .missing
        .lock()
        .unwrap()
        .push("second-model".into());
    let sent = service
        .submit_command(
            receipts,
            on.chat.clone(),
            OnTheKey::acting("named"),
            Initiation::owner(),
            false,
            "named".into(),
            SubmittedMessage {
                text: "named".into(),
                expected_selection: Some((on.missing.agent, on.missing.model.clone())),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(matches!(
        sent.err().unwrap(),
        MutationFailure::Target(ConversationError::ModelNotOfferedByProvider)
    ));
    let refused = [on.refusal("second-model")];
    assert_eq!(*on.offered.refused.lock().unwrap(), refused);
    on.nothing_sent().await;
    service.shutdown().await.unwrap();
}

#[path = "team_models.rs"]
mod team_models;
