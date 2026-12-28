use crate::application::agent_profiles::{
    AgentProfile, AgentProfiles, BindingApplied, BindingRequest, ProfileApplied, ProfileBindings,
    ProfileChange, ProfileFacts, ProfileName, ProfileSet,
};
use crate::application::model_accounts::{
    ModelAccount, ModelAccountApplied, ModelAccountChange, ModelAccountStore, ModelAccounts,
};
use crate::domain::ProfileId;
use async_trait::async_trait;
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth_ports::{domain::GroupId, domain::OrganizationId};
use nessa_conversation_core::ConversationId;
use nessa_data::{params, Dialect, SqlError, SqlSchema, SqlStore, Tx};
use nessa_deployment_core::Revision;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorApplied, ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, ConnectorSet,
    TeamConnector, TeamConnectors, TeamStoreError,
};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tokio::sync::Semaphore;

pub const SCHEMA: SqlSchema = SqlSchema {
    name: "team_profiles",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE documents(
    organization TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('profiles', 'connectors', 'model_accounts')),
    revision INTEGER NOT NULL CHECK(revision > 0),
    body TEXT NOT NULL,
    PRIMARY KEY(organization, kind));
CREATE TABLE requests(
    organization TEXT NOT NULL,
    kind TEXT NOT NULL,
    request TEXT NOT NULL,
    revision INTEGER NOT NULL,
    subject TEXT NOT NULL,
    change TEXT NOT NULL,
    PRIMARY KEY(organization, kind, request));
CREATE TABLE bindings(
    conversation TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    profile TEXT NOT NULL);
CREATE INDEX bindings_by_profile ON bindings(organization, profile);",
    postgres: "CREATE TABLE documents(
    organization text NOT NULL,
    kind text NOT NULL CHECK(kind IN ('profiles', 'connectors', 'model_accounts')),
    revision bigint NOT NULL CHECK(revision > 0),
    body text NOT NULL,
    PRIMARY KEY(organization, kind));
CREATE TABLE requests(
    organization text NOT NULL,
    kind text NOT NULL,
    request text NOT NULL,
    revision bigint NOT NULL,
    subject text NOT NULL,
    change text NOT NULL,
    PRIMARY KEY(organization, kind, request));
CREATE TABLE bindings(
    conversation text PRIMARY KEY,
    organization text NOT NULL,
    profile text NOT NULL);
CREATE INDEX bindings_by_profile ON bindings(organization, profile);",
    steps: &[],
};

const KEPT_REQUESTS: u64 = 1024;
const PROFILES: &str = "profiles";
const CONNECTORS: &str = "connectors";
const MODEL_ACCOUNTS: &str = "model_accounts";

#[derive(Clone)]
pub struct TeamProfileStore {
    store: SqlStore,
    blocking: Arc<Semaphore>,
}

impl TeamProfileStore {
    pub fn new(store: SqlStore) -> Self {
        Self {
            store,
            blocking: Arc::new(Semaphore::new(4)),
        }
    }

    async fn run<T, F>(&self, work: F) -> Result<T, TeamStoreError>
    where
        T: Send + 'static,
        F: FnOnce(&SqlStore) -> Result<T, SqlError> + Send + 'static,
    {
        let permit = self
            .blocking
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| TeamStoreError::Unavailable("closed".into()))?;
        let store = self.store.clone();
        nessa_telemetry::blocking(move || {
            let _permit = permit;
            work(&store)
        })
        .await
        .map_err(|error| TeamStoreError::Unavailable(error.to_string()))?
        .map_err(store_error)
    }
}

fn store_error(error: SqlError) -> TeamStoreError {
    match error {
        SqlError::Deposed => TeamStoreError::Deposed,
        other => TeamStoreError::Unavailable(other.to_string()),
    }
}

fn unreadable(detail: impl std::fmt::Display) -> SqlError {
    SqlError::Conversion(detail.to_string())
}

fn document<T: DeserializeOwned>(
    tx: &mut dyn Tx,
    organization: &str,
    kind: &str,
) -> Result<Option<(u64, T)>, SqlError> {
    let Some(row) = tx.query_opt(
        "SELECT revision, body FROM documents WHERE organization = ? AND kind = ?",
        params![organization, kind],
    )?
    else {
        return Ok(None);
    };
    let revision: u64 = row.get(0)?;
    let body: String = row.get(1)?;
    let value = serde_json::from_str(&body).map_err(unreadable)?;
    Ok(Some((revision, value)))
}

fn save_document<T: Serialize>(
    tx: &mut dyn Tx,
    organization: &str,
    kind: &str,
    revision: u64,
    value: &T,
) -> Result<(), SqlError> {
    let body = serde_json::to_string(value).map_err(unreadable)?;
    tx.execute(
        "INSERT INTO documents(organization, kind, revision, body) VALUES (?, ?, ?, ?)
         ON CONFLICT(organization, kind) DO UPDATE SET revision = excluded.revision, body = excluded.body",
        params![organization, kind, revision, body],
    )?;
    Ok(())
}

enum Kept {
    Fresh,
    Repeated { revision: u64, subject: String },
    Reused,
}

fn kept_request(
    tx: &mut dyn Tx,
    organization: &str,
    kind: &str,
    request: &str,
    change: &str,
) -> Result<Kept, SqlError> {
    let Some(row) = tx.query_opt(
        "SELECT revision, subject, change FROM requests WHERE organization = ? AND kind = ? AND request = ?",
        params![organization, kind, request],
    )?
    else {
        return Ok(Kept::Fresh);
    };
    let kept_change: String = row.get(2)?;
    if kept_change != change {
        return Ok(Kept::Reused);
    }
    Ok(Kept::Repeated {
        revision: row.get(0)?,
        subject: row.get(1)?,
    })
}

fn keep_request(
    tx: &mut dyn Tx,
    organization: &str,
    kind: &str,
    request: &str,
    revision: u64,
    subject: &str,
    change: &str,
) -> Result<(), SqlError> {
    tx.execute(
        "INSERT INTO requests(organization, kind, request, revision, subject, change) VALUES (?, ?, ?, ?, ?, ?)",
        params![organization, kind, request, revision, subject, change],
    )?;
    let floor = revision.saturating_sub(KEPT_REQUESTS);
    tx.execute(
        "DELETE FROM requests WHERE organization = ? AND kind = ? AND revision < ?",
        params![organization, kind, floor],
    )?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredProfile {
    owner: String,
    name: String,
    agent: String,
    model: String,
    approval_mode: String,
    connectors: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum StoredKind {
    RemoteMcp {
        url: String,
    },
    GithubApp {
        app: u64,
        installation: u64,
        host: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredConnector {
    owner: String,
    name: String,
    kind: StoredKind,
}

fn stored_profile(profile: &AgentProfile) -> StoredProfile {
    StoredProfile {
        owner: profile.owner.as_str().to_owned(),
        name: profile.name.as_str().to_owned(),
        agent: profile.agent.name().to_owned(),
        model: profile.model.as_str().to_owned(),
        approval_mode: profile.approval_mode.as_str().to_owned(),
        connectors: profile
            .connectors
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect(),
    }
}

fn read_profile(id: &str, stored: StoredProfile) -> Result<AgentProfile, SqlError> {
    let invalid = |field: &str| unreadable(format!("a stored profile has an invalid {field}"));
    Ok(AgentProfile {
        id: ProfileId::new(id).ok_or_else(|| invalid("id"))?,
        owner: GroupId::new(stored.owner).map_err(|_| invalid("owner"))?,
        name: ProfileName::new(stored.name).ok_or_else(|| invalid("name"))?,
        agent: AgentId::parse(&stored.agent).ok_or_else(|| invalid("agent"))?,
        model: ConversationModelId::new(stored.model).map_err(|_| invalid("model"))?,
        approval_mode: ConversationApprovalMode::parse(&stored.approval_mode)
            .ok_or_else(|| invalid("approval mode"))?,
        connectors: stored
            .connectors
            .into_iter()
            .map(|id| ConnectorId::new(id).ok_or_else(|| invalid("connector")))
            .collect::<Result<BTreeSet<_>, _>>()?,
    })
}

fn stored_connector(connector: &TeamConnector) -> StoredConnector {
    StoredConnector {
        owner: connector.owner.as_str().to_owned(),
        name: connector.name.as_str().to_owned(),
        kind: match &connector.kind {
            ConnectorKind::RemoteMcp { url } => StoredKind::RemoteMcp {
                url: url.as_str().to_owned(),
            },
            ConnectorKind::GithubApp {
                app,
                installation,
                host,
            } => StoredKind::GithubApp {
                app: *app,
                installation: *installation,
                host: host.clone(),
            },
        },
    }
}

fn read_connector(id: &str, stored: StoredConnector) -> Result<TeamConnector, SqlError> {
    let invalid = |field: &str| unreadable(format!("a stored connector has an invalid {field}"));
    Ok(TeamConnector {
        id: ConnectorId::new(id).ok_or_else(|| invalid("id"))?,
        owner: GroupId::new(stored.owner).map_err(|_| invalid("owner"))?,
        name: ConnectorName::new(stored.name).ok_or_else(|| invalid("name"))?,
        kind: match stored.kind {
            StoredKind::RemoteMcp { url } => {
                ConnectorKind::remote_mcp(&url).ok_or_else(|| invalid("url"))?
            }
            StoredKind::GithubApp {
                app,
                installation,
                host,
            } => ConnectorKind::GithubApp {
                app,
                installation,
                host,
            },
        },
    })
}

fn hold_organization(tx: &mut dyn Tx, organization: &str) -> Result<(), SqlError> {
    match tx.dialect() {
        Dialect::Sqlite => Ok(()),
        Dialect::Postgres => tx
            .query(
                "SELECT pg_advisory_xact_lock(hashtextextended(?, 0))::text",
                params![format!("nessa-team-profiles:{organization}")],
            )
            .map(|_| ()),
    }
}

fn profiles_in(tx: &mut dyn Tx, organization: &str) -> Result<ProfileSet, SqlError> {
    let Some((revision, stored)) =
        document::<BTreeMap<String, StoredProfile>>(tx, organization, PROFILES)?
    else {
        return Ok(ProfileSet::empty());
    };
    let profiles = stored
        .into_iter()
        .map(|(id, stored)| read_profile(&id, stored).map(|profile| (profile.id.clone(), profile)))
        .collect::<Result<_, _>>()?;
    Ok(ProfileSet {
        revision: Revision::new(revision),
        profiles,
    })
}

fn connectors_in(tx: &mut dyn Tx, organization: &str) -> Result<ConnectorSet, SqlError> {
    let Some((revision, stored)) =
        document::<BTreeMap<String, StoredConnector>>(tx, organization, CONNECTORS)?
    else {
        return Ok(ConnectorSet::empty());
    };
    let connectors = stored
        .into_iter()
        .map(|(id, stored)| {
            read_connector(&id, stored).map(|connector| (connector.id.clone(), connector))
        })
        .collect::<Result<_, _>>()?;
    Ok(ConnectorSet {
        revision: Revision::new(revision),
        connectors,
    })
}

fn save_profiles(tx: &mut dyn Tx, organization: &str, set: &ProfileSet) -> Result<(), SqlError> {
    let stored: BTreeMap<&str, StoredProfile> = set
        .profiles
        .values()
        .map(|profile| (profile.id.as_str(), stored_profile(profile)))
        .collect();
    save_document(tx, organization, PROFILES, set.revision.get(), &stored)
}

fn save_connectors(
    tx: &mut dyn Tx,
    organization: &str,
    set: &ConnectorSet,
) -> Result<(), SqlError> {
    let stored: BTreeMap<&str, StoredConnector> = set
        .connectors
        .values()
        .map(|connector| (connector.id.as_str(), stored_connector(connector)))
        .collect();
    save_document(tx, organization, CONNECTORS, set.revision.get(), &stored)
}

fn bound_profiles(
    tx: &mut dyn Tx,
    organization: &str,
) -> Result<BTreeMap<ProfileId, u64>, SqlError> {
    let rows = tx.query(
        "SELECT profile, COUNT(*) FROM bindings WHERE organization = ? GROUP BY profile",
        params![organization],
    )?;
    let mut counts = BTreeMap::new();
    for row in rows {
        let profile: String = row.get(0)?;
        let count: u64 = row.get(1)?;
        let id = ProfileId::new(profile)
            .ok_or_else(|| unreadable("a binding names an invalid profile"))?;
        counts.insert(id, count);
    }
    Ok(counts)
}

fn change_text(change: &ProfileChange) -> String {
    match change {
        ProfileChange::Save(profile) => {
            let stored = stored_profile(profile);
            format!(
                "save {} {}",
                profile.id.as_str(),
                serde_json::to_string(&stored).unwrap_or_default()
            )
        }
        ProfileChange::Remove(id) => format!("remove {}", id.as_str()),
        ProfileChange::Attach(id, connector) => {
            format!("attach {} {}", id.as_str(), connector.as_str())
        }
        ProfileChange::Detach(id, connector) => {
            format!("detach {} {}", id.as_str(), connector.as_str())
        }
    }
}

fn connector_change_text(change: &ConnectorChange) -> String {
    match change {
        ConnectorChange::Create(connector) => format!(
            "create {} {}",
            connector.id.as_str(),
            serde_json::to_string(&stored_connector(connector)).unwrap_or_default()
        ),
        ConnectorChange::Remove(id) => format!("remove {}", id.as_str()),
    }
}

#[async_trait]
impl AgentProfiles for TeamProfileStore {
    async fn read(&self, organization: &OrganizationId) -> Result<ProfileSet, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        self.run(move |store| store.read(|tx| profiles_in(tx, &organization)))
            .await
    }

    async fn bound_counts(
        &self,
        organization: &OrganizationId,
    ) -> Result<BTreeMap<ProfileId, u64>, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        self.run(move |store| store.read(|tx| bound_profiles(tx, &organization)))
            .await
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ProfileChange,
    ) -> Result<ProfileApplied, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let request = request.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                hold_organization(tx, &organization)?;
                let text = change_text(&change);
                match kept_request(tx, &organization, PROFILES, &request, &text)? {
                    Kept::Repeated { revision, subject } => {
                        let profile = ProfileId::new(subject)
                            .ok_or_else(|| unreadable("a kept request names an invalid profile"))?;
                        return Ok(ProfileApplied::Repeated {
                            revision: Revision::new(revision),
                            profile,
                        });
                    }
                    Kept::Reused => return Ok(ProfileApplied::Reused),
                    Kept::Fresh => {}
                }
                let current = profiles_in(tx, &organization)?;
                if current.revision != expected {
                    return Ok(ProfileApplied::Stale(current.revision));
                }
                let bound = bound_profiles(tx, &organization)?;
                let connectors = connectors_in(tx, &organization)?;
                let is_bound = |id: &ProfileId| bound.get(id).is_some_and(|count| *count > 0);
                let exists = |id: &ConnectorId| connectors.connectors.contains_key(id);
                let facts = ProfileFacts {
                    bound: &is_bound,
                    connector_exists: &exists,
                };
                let next = match current.apply(&change, &facts) {
                    Ok(next) => next,
                    Err(refusal) => return Ok(ProfileApplied::Refused(refusal)),
                };
                save_profiles(tx, &organization, &next)?;
                keep_request(
                    tx,
                    &organization,
                    PROFILES,
                    &request,
                    next.revision.get(),
                    change.profile().as_str(),
                    &text,
                )?;
                Ok(ProfileApplied::Committed(next.revision))
            })
        })
        .await
    }
}

const BIND_PROFILE: &str = "bind_profile";

struct BindingReceipt {
    key: String,
    change: String,
}

impl BindingReceipt {
    fn new(conversation: &ConversationId, profile: &ProfileId, request: &BindingRequest) -> Self {
        Self {
            key: serde_json::json!([request.principal.as_str(), request.id]).to_string(),
            change: serde_json::json!([
                conversation.to_string(),
                profile.as_str(),
                request.if_unbound
            ])
            .to_string(),
        }
    }

    fn read(
        &self,
        tx: &mut dyn Tx,
        organization: &str,
    ) -> Result<Option<BindingApplied>, SqlError> {
        Ok(
            match kept_request(tx, organization, BIND_PROFILE, &self.key, &self.change)? {
                Kept::Fresh => None,
                Kept::Repeated { revision: 0, .. } => Some(BindingApplied::Unchanged),
                Kept::Repeated { revision: 1, .. } => Some(BindingApplied::Committed),
                Kept::Repeated { .. } => return Err(unreadable("invalid profile binding receipt")),
                Kept::Reused => Some(BindingApplied::RequestReused),
            },
        )
    }

    fn save(
        &self,
        tx: &mut dyn Tx,
        organization: &str,
        conversation: &str,
        changed: bool,
    ) -> Result<(), SqlError> {
        tx.execute(
            "INSERT INTO requests(organization, kind, request, revision, subject, change) VALUES (?, ?, ?, ?, ?, ?)",
            params![organization, BIND_PROFILE, self.key, u64::from(changed), conversation, self.change],
        )?;
        Ok(())
    }
}

#[async_trait]
impl ProfileBindings for TeamProfileStore {
    async fn bind(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        owner: &GroupId,
        request: Option<&BindingRequest>,
    ) -> Result<BindingApplied, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let receipt = request.map(|request| BindingReceipt::new(conversation, profile, request));
        let replace = !request.is_some_and(|request| request.if_unbound);
        let conversation = conversation.to_string();
        let profile = profile.clone();
        let owner = owner.clone();
        self.run(move |store| {
            store.write(|tx| {
                hold_organization(tx, &organization)?;
                if let Some(receipt) = &receipt {
                    if let Some(reply) = receipt.read(tx, &organization)? {
                        return Ok(reply);
                    }
                }
                let profiles = profiles_in(tx, &organization)?;
                if profiles.profiles.get(&profile).map(|kept| &kept.owner) != Some(&owner) {
                    return Ok(BindingApplied::ProfileGone);
                }
                let changed = tx.execute(
                    "INSERT INTO bindings(conversation, organization, profile) VALUES (?, ?, ?)
                     ON CONFLICT(conversation) DO UPDATE SET organization = excluded.organization, profile = excluded.profile
                     WHERE ? AND bindings.profile <> excluded.profile",
                    params![conversation, organization, profile.as_str(), replace],
                )? != 0;
                if let Some(receipt) = &receipt {
                    receipt.save(tx, &organization, &conversation, changed)?;
                }
                Ok(if changed {
                    BindingApplied::Committed
                } else {
                    BindingApplied::Unchanged
                })
            })
        })
        .await
    }

    async fn binding_reply(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
        profile: &ProfileId,
        request: &BindingRequest,
    ) -> Result<Option<BindingApplied>, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let receipt = BindingReceipt::new(conversation, profile, request);
        self.run(move |store| store.read(|tx| receipt.read(tx, &organization)))
            .await
    }

    async fn unbind(&self, conversation: &ConversationId) -> Result<(), TeamStoreError> {
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.write(|tx| {
                tx.execute(
                    "DELETE FROM bindings WHERE conversation = ?",
                    params![conversation],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn erase(
        &self,
        organization: &OrganizationId,
        conversation: &ConversationId,
    ) -> Result<(), TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.write(|tx| {
                hold_organization(tx, &organization)?;
                tx.execute(
                    "DELETE FROM bindings WHERE conversation = ?",
                    params![conversation],
                )?;
                tx.execute(
                    "DELETE FROM requests WHERE organization = ? AND kind = ? AND subject = ?",
                    params![organization, BIND_PROFILE, conversation],
                )?;
                Ok(())
            })
        })
        .await
    }

    async fn bound(
        &self,
        conversation: &ConversationId,
    ) -> Result<Option<ProfileId>, TeamStoreError> {
        let conversation = conversation.to_string();
        self.run(move |store| {
            store.read(|tx| {
                let Some(row) = tx.query_opt(
                    "SELECT profile FROM bindings WHERE conversation = ?",
                    params![conversation],
                )?
                else {
                    return Ok(None);
                };
                let profile: String = row.get(0)?;
                ProfileId::new(profile)
                    .map(Some)
                    .ok_or_else(|| unreadable("a binding names an invalid profile"))
            })
        })
        .await
    }
}

#[async_trait]
impl TeamConnectors for TeamProfileStore {
    async fn read(&self, organization: &OrganizationId) -> Result<ConnectorSet, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        self.run(move |store| store.read(|tx| connectors_in(tx, &organization)))
            .await
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ConnectorChange,
    ) -> Result<ConnectorApplied, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let request = request.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                hold_organization(tx, &organization)?;
                let text = connector_change_text(&change);
                match kept_request(tx, &organization, CONNECTORS, &request, &text)? {
                    Kept::Repeated { revision, subject } => {
                        let connector = ConnectorId::new(subject).ok_or_else(|| {
                            unreadable("a kept request names an invalid connector")
                        })?;
                        return Ok(ConnectorApplied::Repeated {
                            revision: Revision::new(revision),
                            connector,
                        });
                    }
                    Kept::Reused => return Ok(ConnectorApplied::Reused),
                    Kept::Fresh => {}
                }
                let current = connectors_in(tx, &organization)?;
                if current.revision != expected {
                    return Ok(ConnectorApplied::Stale(current.revision));
                }
                let profiles = profiles_in(tx, &organization)?;
                let attached = |id: &ConnectorId| profiles.attaching(id).next().is_some();
                let next = match current.apply(&change, attached) {
                    Ok(next) => next,
                    Err(refusal) => return Ok(ConnectorApplied::Refused(refusal)),
                };
                save_connectors(tx, &organization, &next)?;
                keep_request(
                    tx,
                    &organization,
                    CONNECTORS,
                    &request,
                    next.revision.get(),
                    change.connector().as_str(),
                    &text,
                )?;
                Ok(ConnectorApplied::Committed(next.revision))
            })
        })
        .await
    }
}

fn provider_name(provider: EgressProvider) -> &'static str {
    match provider {
        EgressProvider::Anthropic => "anthropic",
        EgressProvider::Openai => "openai",
    }
}

fn provider_named(name: &str) -> Option<EgressProvider> {
    match name {
        "anthropic" => Some(EgressProvider::Anthropic),
        "openai" => Some(EgressProvider::Openai),
        _ => None,
    }
}

fn accounts_in(tx: &mut dyn Tx, organization: &str) -> Result<ModelAccounts, SqlError> {
    let Some((revision, stored)) =
        document::<BTreeMap<String, BTreeSet<String>>>(tx, organization, MODEL_ACCOUNTS)?
    else {
        return Ok(ModelAccounts::empty());
    };
    let invalid =
        |field: &str| unreadable(format!("a stored model account has an invalid {field}"));
    let accounts = stored
        .into_iter()
        .map(|(group, keys)| {
            let group = GroupId::new(group).map_err(|_| invalid("group"))?;
            let keys = keys
                .iter()
                .map(|name| provider_named(name).ok_or_else(|| invalid("provider")))
                .collect::<Result<BTreeSet<_>, _>>()?;
            Ok((group.clone(), ModelAccount { group, keys }))
        })
        .collect::<Result<_, SqlError>>()?;
    Ok(ModelAccounts {
        revision: Revision::new(revision),
        accounts,
    })
}

fn save_accounts(tx: &mut dyn Tx, organization: &str, set: &ModelAccounts) -> Result<(), SqlError> {
    let stored: BTreeMap<&str, BTreeSet<&str>> = set
        .accounts
        .values()
        .map(|account| {
            (
                account.group.as_str(),
                account.keys.iter().map(|key| provider_name(*key)).collect(),
            )
        })
        .collect();
    save_document(
        tx,
        organization,
        MODEL_ACCOUNTS,
        set.revision.get(),
        &stored,
    )
}

fn account_change_text(change: &ModelAccountChange, fingerprint: &str) -> String {
    let verb = match change {
        ModelAccountChange::KeySet { .. } => "set",
        ModelAccountChange::KeyCleared { .. } => "clear",
    };
    format!(
        "{verb} {} {} {fingerprint}",
        change.group().as_str(),
        provider_name(change.provider())
    )
}

fn account_replay(
    tx: &mut dyn Tx,
    organization: &str,
    request: &str,
    change: &ModelAccountChange,
    fingerprint: &str,
) -> Result<Option<ModelAccountApplied>, SqlError> {
    let text = account_change_text(change, fingerprint);
    Ok(
        match kept_request(tx, organization, MODEL_ACCOUNTS, request, &text)? {
            Kept::Fresh => None,
            Kept::Repeated { revision, .. } => {
                Some(ModelAccountApplied::Repeated(Revision::new(revision)))
            }
            Kept::Reused => Some(ModelAccountApplied::Reused),
        },
    )
}

#[async_trait]
impl ModelAccountStore for TeamProfileStore {
    async fn read(&self, organization: &OrganizationId) -> Result<ModelAccounts, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        self.run(move |store| store.read(|tx| accounts_in(tx, &organization)))
            .await
    }

    async fn replayed(
        &self,
        organization: &OrganizationId,
        request: &str,
        change: &ModelAccountChange,
        fingerprint: &str,
    ) -> Result<Option<ModelAccountApplied>, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let request = request.to_owned();
        let change = change.clone();
        let fingerprint = fingerprint.to_owned();
        self.run(move |store| {
            store.read(|tx| account_replay(tx, &organization, &request, &change, &fingerprint))
        })
        .await
    }

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ModelAccountChange,
        fingerprint: &str,
    ) -> Result<ModelAccountApplied, TeamStoreError> {
        let organization = organization.as_str().to_owned();
        let request = request.to_owned();
        let fingerprint = fingerprint.to_owned();
        self.run(move |store| {
            store.write(|tx| {
                hold_organization(tx, &organization)?;
                if let Some(replayed) =
                    account_replay(tx, &organization, &request, &change, &fingerprint)?
                {
                    return Ok(replayed);
                }
                let current = accounts_in(tx, &organization)?;
                if current.revision != expected {
                    return Ok(ModelAccountApplied::Stale(current.revision));
                }
                let next = current.apply(&change);
                save_accounts(tx, &organization, &next)?;
                keep_request(
                    tx,
                    &organization,
                    MODEL_ACCOUNTS,
                    &request,
                    next.revision.get(),
                    change.group().as_str(),
                    &account_change_text(&change, &fingerprint),
                )?;
                Ok(ModelAccountApplied::Committed(next.revision))
            })
        })
        .await
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../tests/conversation/agent_profiles_store.rs"]
mod tests;

impl nessa_auth_ports::application::group_admin::GroupResources for TeamProfileStore {
    fn keeps(
        &self,
        owner: &nessa_auth_ports::domain::Owner,
    ) -> Result<
        Option<nessa_auth_ports::domain::GroupRefusal>,
        nessa_auth_ports::application::ports::AccessError,
    > {
        let nessa_auth_ports::domain::OwnerRef::Group(group) = owner.subject() else {
            return Ok(None);
        };
        let organization = owner.organization().as_str();
        let owned = self
            .store
            .read(|tx| {
                let profiles = profiles_in(tx, organization)?;
                let connectors = connectors_in(tx, organization)?;
                let accounts = accounts_in(tx, organization)?;
                Ok(accounts.accounts.contains_key(group)
                    || profiles
                        .profiles
                        .values()
                        .any(|profile| &profile.owner == group)
                    || connectors
                        .connectors
                        .values()
                        .any(|connector| &connector.owner == group))
            })
            .map_err(|_: SqlError| {
                nessa_auth_ports::application::ports::AccessError::Unavailable
            })?;
        Ok(owned.then_some(nessa_auth_ports::domain::GroupRefusal::OwnsResources))
    }
}
