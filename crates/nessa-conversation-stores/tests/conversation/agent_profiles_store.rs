use super::*;
use crate::application::agent_profiles::{profile_id_from_entropy, ProfileRefusal};
use nessa_auth_ports::domain::PrincipalId;
use nessa_data::Epoch;
use nessa_mcp_authorization::application::team_connectors::ConnectorRefusal;
use std::path::Path;

fn organization() -> OrganizationId {
    OrganizationId::new("org-1").unwrap()
}

fn team() -> GroupId {
    GroupId::new("group-red").unwrap()
}

fn profile(seed: u8, agent: AgentId) -> AgentProfile {
    AgentProfile {
        id: profile_id_from_entropy([seed & 31, seed >> 5, 1, 1, 1, 1, 1, 1, 1, 1]),
        owner: team(),
        name: ProfileName::new("Red reviewers").unwrap(),
        agent,
        model: ConversationModelId::new("sonnet").unwrap(),
        approval_mode: ConversationApprovalMode::Auto,
        connectors: BTreeSet::new(),
    }
}

fn connector(seed: u8) -> TeamConnector {
    TeamConnector {
        id: ConnectorId::from_entropy([seed; 10]),
        owner: team(),
        kind: ConnectorKind::remote_mcp("https://mcp.example.test/mcp").unwrap(),
        name: ConnectorName::new("Slack").unwrap(),
    }
}

fn conversation(n: u8) -> ConversationId {
    ConversationId::new(&format!("00000000-0000-4000-8000-0000000000{n:02x}")).unwrap()
}

fn sqlite(path: &Path, epoch: u64) -> TeamProfileStore {
    TeamProfileStore::new(SqlStore::sqlite(path, SCHEMA, Epoch::new(epoch).unwrap()).unwrap())
}

async fn suite(open: impl Fn(u64) -> TeamProfileStore) {
    let store = open(1);
    let org = organization();
    let red = profile(1, AgentId::CLAUDE);
    let first = AgentProfiles::apply(
        &store,
        &org,
        Revision::new(0),
        "save-1",
        ProfileChange::Save(red.clone()),
    )
    .await
    .unwrap();
    assert_eq!(first, ProfileApplied::Committed(Revision::new(1)));
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(0),
            "save-1",
            ProfileChange::Save(red.clone())
        )
        .await
        .unwrap(),
        ProfileApplied::Repeated {
            revision: Revision::new(1),
            profile: red.id.clone()
        }
    );
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(1),
            "save-1",
            ProfileChange::Remove(red.id.clone())
        )
        .await
        .unwrap(),
        ProfileApplied::Reused
    );
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(0),
            "save-2",
            ProfileChange::Save(profile(2, AgentId::CLAUDE))
        )
        .await
        .unwrap(),
        ProfileApplied::Stale(Revision::new(1))
    );
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(1),
            "save-3",
            ProfileChange::Save(profile(3, AgentId::OPENCODE))
        )
        .await
        .unwrap(),
        ProfileApplied::Refused(ProfileRefusal::AgentUnsupported)
    );
    let missing = ConnectorId::from_entropy([9; 10]);
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(1),
            "attach-missing",
            ProfileChange::Attach(red.id.clone(), missing)
        )
        .await
        .unwrap(),
        ProfileApplied::Refused(ProfileRefusal::ConnectorNotFound)
    );
    let slack = connector(1);
    assert_eq!(
        TeamConnectors::apply(
            &store,
            &org,
            Revision::new(0),
            "create-1",
            ConnectorChange::Create(slack.clone())
        )
        .await
        .unwrap(),
        ConnectorApplied::Committed(Revision::new(1))
    );
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(1),
            "attach-1",
            ProfileChange::Attach(red.id.clone(), slack.id.clone())
        )
        .await
        .unwrap(),
        ProfileApplied::Committed(Revision::new(2))
    );
    assert_eq!(
        TeamConnectors::apply(
            &store,
            &org,
            Revision::new(1),
            "remove-1",
            ConnectorChange::Remove(slack.id.clone())
        )
        .await
        .unwrap(),
        ConnectorApplied::Refused(ConnectorRefusal::InUse)
    );
    let read = AgentProfiles::read(&store, &org).await.unwrap();
    assert_eq!(read.revision, Revision::new(2));
    assert!(read.profiles[&red.id].connectors.contains(&slack.id));
    let request = BindingRequest {
        principal: PrincipalId::new("reviewer").unwrap(),
        id: "bind-red".into(),
        if_unbound: false,
    };
    assert_eq!(
        ProfileBindings::bind(
            &store,
            &org,
            &conversation(1),
            &red.id,
            &team(),
            Some(&request)
        )
        .await
        .unwrap(),
        BindingApplied::Committed
    );
    assert_eq!(
        ProfileBindings::bind(
            &store,
            &org,
            &conversation(2),
            &profile(7, AgentId::CODEX).id,
            &team(),
            None,
        )
        .await
        .unwrap(),
        BindingApplied::ProfileGone
    );
    assert_eq!(
        ProfileBindings::bind(
            &store,
            &org,
            &conversation(2),
            &red.id,
            &GroupId::new("group-blue").unwrap(),
            None,
        )
        .await
        .unwrap(),
        BindingApplied::ProfileGone,
        "a bind decided on another owner of the profile is refused"
    );
    assert_eq!(
        ProfileBindings::bound(&store, &conversation(1))
            .await
            .unwrap(),
        Some(red.id.clone())
    );
    assert_eq!(
        AgentProfiles::bound_counts(&store, &org).await.unwrap()[&red.id],
        1
    );
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(2),
            "remove-red",
            ProfileChange::Remove(red.id.clone())
        )
        .await
        .unwrap(),
        ProfileApplied::Refused(ProfileRefusal::InUse)
    );
    let successor = open(2);
    assert_eq!(
        AgentProfiles::apply(
            &store,
            &org,
            Revision::new(2),
            "zombie",
            ProfileChange::Detach(red.id.clone(), slack.id.clone())
        )
        .await,
        Err(TeamStoreError::Deposed)
    );
    assert_eq!(
        ProfileBindings::unbind(&store, &conversation(1)).await,
        Err(TeamStoreError::Deposed)
    );
    ProfileBindings::unbind(&successor, &conversation(1))
        .await
        .unwrap();
    assert_eq!(
        AgentProfiles::apply(
            &successor,
            &org,
            Revision::new(2),
            "remove-red",
            ProfileChange::Remove(red.id.clone())
        )
        .await
        .unwrap(),
        ProfileApplied::Committed(Revision::new(3))
    );
    assert_eq!(
        TeamConnectors::apply(
            &successor,
            &org,
            Revision::new(1),
            "remove-1",
            ConnectorChange::Remove(slack.id.clone())
        )
        .await
        .unwrap(),
        ConnectorApplied::Committed(Revision::new(2))
    );
    assert!(TeamConnectors::read(&successor, &org)
        .await
        .unwrap()
        .connectors
        .is_empty());
    assert_eq!(
        successor
            .binding_reply(&org, &conversation(1), &red.id, &request)
            .await
            .unwrap(),
        Some(BindingApplied::Committed),
    );
    assert_eq!(successor.bound(&conversation(1)).await.unwrap(), None,);
    successor.erase(&org, &conversation(1)).await.unwrap();
    assert_eq!(
        successor
            .binding_reply(&org, &conversation(1), &red.id, &request)
            .await
            .unwrap(),
        None,
    );
}

#[tokio::test]
async fn spec_tprof_005_store_rules() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("private")).unwrap();
    let path = directory.path().join("private/team-profiles.sqlite3");
    suite(|epoch| sqlite(&path, epoch)).await;
}

#[tokio::test]
async fn the_team_profile_store_holds_its_rules_on_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let target = nessa_data::PostgresTarget {
        database: nessa_data::BlockingDatabase::open(&url, nessa_data::PoolOptions::default())
            .unwrap(),
        schema: format!("team_profiles_{}", std::process::id()),
    };
    suite(|epoch| {
        TeamProfileStore::new(
            SqlStore::postgres(&target, SCHEMA, Epoch::new(epoch).unwrap()).unwrap(),
        )
    })
    .await;
}

#[test]
fn spec_tprof_005_profile_set_rules() {
    let set = ProfileSet::empty();
    let never = |_: &ProfileId| false;
    let none = |_: &ConnectorId| false;
    let any = |_: &ConnectorId| true;
    let facts = ProfileFacts {
        bound: &never,
        connector_exists: &any,
    };
    let red = profile(1, AgentId::CLAUDE);
    let saved = set
        .apply(&ProfileChange::Save(red.clone()), &facts)
        .unwrap();
    let moved = AgentProfile {
        owner: GroupId::new("group-blue").unwrap(),
        ..red.clone()
    };
    assert_eq!(
        saved.apply(&ProfileChange::Save(moved), &facts),
        Err(ProfileRefusal::OwnerFixed)
    );
    let mut full = saved.clone();
    for seed in 0..=255u8 {
        let next = profile(seed, AgentId::CODEX);
        full = match full.apply(&ProfileChange::Save(next), &facts) {
            Ok(next) => next,
            Err(refusal) => {
                assert_eq!(refusal, ProfileRefusal::Capacity);
                break;
            }
        };
    }
    assert_eq!(
        full.profiles.len(),
        crate::application::agent_profiles::MAX_PROFILES
    );
    let missing = ProfileFacts {
        bound: &never,
        connector_exists: &none,
    };
    assert_eq!(
        saved.apply(
            &ProfileChange::Attach(red.id.clone(), ConnectorId::from_entropy([3; 10])),
            &missing
        ),
        Err(ProfileRefusal::ConnectorNotFound)
    );
    let attached = saved
        .apply(
            &ProfileChange::Attach(red.id.clone(), ConnectorId::from_entropy([3; 10])),
            &facts,
        )
        .unwrap();
    let resaved = attached
        .apply(&ProfileChange::Save(red.clone()), &facts)
        .unwrap();
    assert_eq!(resaved.profiles[&red.id].connectors.len(), 1);
}

async fn concurrent_saves_commit_once(store: TeamProfileStore) {
    let store = Arc::new(store);
    let org = organization();
    AgentProfiles::apply(
        &*store,
        &org,
        Revision::new(0),
        "race-first",
        ProfileChange::Save(profile(39, AgentId::CLAUDE)),
    )
    .await
    .unwrap();
    let saves = (0..8u8).map(|seed| {
        let store = store.clone();
        let org = org.clone();
        tokio::spawn(async move {
            AgentProfiles::apply(
                &*store,
                &org,
                Revision::new(1),
                &format!("race-{seed}"),
                ProfileChange::Save(profile(seed + 40, AgentId::CLAUDE)),
            )
            .await
            .unwrap()
        })
    });
    let mut committed = 0;
    for save in saves {
        match save.await.unwrap() {
            ProfileApplied::Committed(revision) => {
                assert_eq!(revision, Revision::new(2));
                committed += 1;
            }
            ProfileApplied::Stale(revision) => assert_eq!(revision, Revision::new(2)),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(committed, 1);
    assert_eq!(
        AgentProfiles::read(&*store, &org)
            .await
            .unwrap()
            .profiles
            .len(),
        2
    );
}

#[tokio::test]
async fn spec_tprof_005_concurrent_saves_sqlite() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("private")).unwrap();
    concurrent_saves_commit_once(sqlite(&directory.path().join("private/race.sqlite3"), 1)).await;
}

#[tokio::test]
async fn spec_tprof_005_concurrent_saves_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let target = nessa_data::PostgresTarget {
        database: nessa_data::BlockingDatabase::open(&url, nessa_data::PoolOptions::default())
            .unwrap(),
        schema: format!("team_profiles_race_{}", std::process::id()),
    };
    concurrent_saves_commit_once(TeamProfileStore::new(
        SqlStore::postgres(&target, SCHEMA, Epoch::new(1).unwrap()).unwrap(),
    ))
    .await;
}

async fn model_account_suite(open: impl Fn(u64) -> TeamProfileStore) {
    let store = open(1);
    let org = organization();
    let set = ModelAccountChange::KeySet {
        group: team(),
        provider: EgressProvider::Anthropic,
    };
    assert_eq!(
        ModelAccountStore::read(&store, &org).await.unwrap(),
        ModelAccounts::empty()
    );
    assert_eq!(
        ModelAccountStore::replayed(&store, &org, "key-1", &set, "fp-1")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        ModelAccountStore::apply(&store, &org, Revision::new(0), "key-1", set.clone(), "fp-1")
            .await
            .unwrap(),
        ModelAccountApplied::Committed(Revision::new(1))
    );
    assert_eq!(
        ModelAccountStore::replayed(&store, &org, "key-1", &set, "fp-1")
            .await
            .unwrap(),
        Some(ModelAccountApplied::Repeated(Revision::new(1)))
    );
    assert_eq!(
        ModelAccountStore::apply(&store, &org, Revision::new(7), "key-1", set.clone(), "fp-1")
            .await
            .unwrap(),
        ModelAccountApplied::Repeated(Revision::new(1))
    );
    assert_eq!(
        ModelAccountStore::replayed(&store, &org, "key-1", &set, "fp-2")
            .await
            .unwrap(),
        Some(ModelAccountApplied::Reused)
    );
    let clear = ModelAccountChange::KeyCleared {
        group: team(),
        provider: EgressProvider::Anthropic,
    };
    assert_eq!(
        ModelAccountStore::replayed(&store, &org, "key-1", &clear, "fp-1")
            .await
            .unwrap(),
        Some(ModelAccountApplied::Reused)
    );
    assert_eq!(
        ModelAccountStore::apply(
            &store,
            &org,
            Revision::new(0),
            "key-2",
            clear.clone(),
            "fp-1"
        )
        .await
        .unwrap(),
        ModelAccountApplied::Stale(Revision::new(1))
    );
    let profiles = AgentProfiles::read(&store, &org).await.unwrap();
    assert_eq!(profiles.revision, Revision::new(0));
    use nessa_auth_ports::application::group_admin::GroupResources;
    let owner = |group: GroupId| {
        nessa_auth_ports::domain::Owner::new(
            org.clone(),
            nessa_auth_ports::domain::OwnerRef::Group(group),
        )
    };
    assert_eq!(
        store.keeps(&owner(team())).unwrap(),
        Some(nessa_auth_ports::domain::GroupRefusal::OwnsResources),
        "a team holding a model key is not deleted"
    );
    assert_eq!(
        store
            .keeps(&owner(GroupId::new("group-blue").unwrap()))
            .unwrap(),
        None
    );
    drop(store);
    let successor = open(2);
    let read = ModelAccountStore::read(&successor, &org).await.unwrap();
    assert_eq!(read.revision, Revision::new(1));
    assert_eq!(
        read.keys(&team()),
        [EgressProvider::Anthropic].into_iter().collect()
    );
    assert_eq!(
        ModelAccountStore::apply(&successor, &org, Revision::new(1), "key-2", clear, "fp-1")
            .await
            .unwrap(),
        ModelAccountApplied::Committed(Revision::new(2))
    );
    assert!(ModelAccountStore::read(&successor, &org)
        .await
        .unwrap()
        .accounts
        .is_empty());
    {
        use nessa_auth_ports::application::group_admin::GroupResources;
        let owner = nessa_auth_ports::domain::Owner::new(
            org.clone(),
            nessa_auth_ports::domain::OwnerRef::Group(team()),
        );
        assert_eq!(successor.keeps(&owner).unwrap(), None);
    }
    assert_eq!(
        ModelAccountStore::read(&successor, &OrganizationId::new("org-2").unwrap())
            .await
            .unwrap(),
        ModelAccounts::empty()
    );
}

#[tokio::test]
async fn spec_macc_002_account_store_sqlite() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("private")).unwrap();
    let path = directory.path().join("private/accounts.sqlite3");
    model_account_suite(|epoch| sqlite(&path, epoch)).await;
}

#[tokio::test]
async fn spec_macc_002_account_store_postgres() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        return;
    };
    let target = nessa_data::PostgresTarget {
        database: nessa_data::BlockingDatabase::open(&url, nessa_data::PoolOptions::default())
            .unwrap(),
        schema: format!("team_profiles_accounts_{}", std::process::id()),
    };
    model_account_suite(|epoch| {
        TeamProfileStore::new(
            SqlStore::postgres(&target, SCHEMA, Epoch::new(epoch).unwrap()).unwrap(),
        )
    })
    .await;
}
