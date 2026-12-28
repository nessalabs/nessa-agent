use super::leader::{Leader, ENTERPRISE_LINK, ENTERPRISE_OF_ONE, SECRETS};
use super::stores::secrets::key_wraps;
use crate::core::RunError;
use nessa_auth::{
    application::ports::Clock,
    domain::{OrganizationId, PersonName, PrincipalId},
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_enterprise::application::{
    Authority, AuthorityCalls, AuthorityDirectorySync, EnterpriseDirectorySync, EnterpriseFeed,
    EnterpriseStore, SignedViewCheck, StoreAnswer,
};
use nessa_enterprise::domain::{
    Actor, Binding, Change, ClientId, EnterpriseId, EnterpriseRecord, Issuer, MembershipSource,
    PersonId, PinnedKeys, Revision, Subject, ViewApplied, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use nessa_enterprise::infrastructure::sql::SqlEnterpriseStore;
use nessa_enterprise::link::application::{
    of_one_start, EnterpriseLink, LinkPorts, LinkStateStore, OfOneSettings, SignInSource, ViewCache,
};
use nessa_enterprise::link::infrastructure::link_store::SqlLinkStore;
use nessa_enterprise::link::infrastructure::{
    InProcessAdmin, InProcessApply, InProcessFeed, RandomIds,
};
use nessa_enterprise::link::publication::OwnFacts;
use nessa_gateway_host::env::{Environment, HostedIdentity, HostedMembership};
use nessa_gateway_people::WaitingInvite;
use nessa_secrets::application::SecretStore;
use nessa_secrets::infrastructure::SqlSealedRows;
use nessa_types::http_origin::HttpOrigin;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct InviteFile(PathBuf);

#[async_trait::async_trait]
impl WaitingInvite for InviteFile {
    async fn token(&self) -> Option<String> {
        let path = self.0.clone();
        let read = nessa_telemetry::blocking(move || std::fs::read_to_string(path)).await;
        match read {
            Ok(Ok(token)) => Some(token.trim().to_owned()),
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => None,
            failed => {
                tracing::warn!(?failed, "the waiting enterprise invite could not be read");
                None
            }
        }
    }

    async fn used(&self, token: &str) {
        let (path, token) = (self.0.clone(), token.to_owned());
        let emptied = nessa_telemetry::blocking(move || empty_when_it_holds(&path, &token)).await;
        if !matches!(emptied, Ok(Ok(()))) {
            tracing::warn!(?emptied, "the used enterprise invite could not be emptied");
        }
    }
}

fn empty_when_it_holds(path: &Path, token: &str) -> std::io::Result<()> {
    let opened = OpenOptions::new().read(true).write(true).open(path);
    let mut file = match opened {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        opened => opened?,
    };
    let mut held = String::new();
    file.read_to_string(&mut held)?;
    if held.trim() == token {
        file.set_len(0)?;
    }
    Ok(())
}

pub(super) fn waiting_invite() -> Option<Arc<dyn WaitingInvite>> {
    let path = std::env::var_os("NESSA_ENTERPRISE_INVITE_FILE").filter(|path| !path.is_empty())?;
    Some(Arc::new(InviteFile(PathBuf::from(path))))
}

pub(super) struct OfOneLink {
    pub enterprise_id: EnterpriseId,
    pub link: Arc<EnterpriseLink>,
    pub admin_relay: Arc<dyn nessa_enterprise::application::AuthorityAdmin>,
    pub directory_sync: Option<Arc<dyn EnterpriseDirectorySync>>,
    pub initial_directory_cursor: Option<String>,
}

pub(super) struct OfOne<'a> {
    pub organization: &'a OrganizationId,
    pub organization_name: Option<&'a str>,
    pub key: DeviceKey,
    pub hosted: Option<&'a HostedIdentity>,
    pub gateway: &'a str,
    pub origin: Option<HttpOrigin>,
    pub clock: Arc<dyn Clock>,
    pub registry_members: &'a [PrincipalId],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum OfOneStartError {
    InvalidSettings(String),
    StoreUnavailable(String),
    EnterpriseMismatch {
        pinned: EnterpriseId,
        found: Option<EnterpriseId>,
    },
    RevisionRollback {
        held: Revision,
        record: Revision,
    },
    InvalidStoredView(nessa_enterprise::domain::Dropped),
    KeyUnreachable,
    MissingMember {
        person: PrincipalId,
    },
}

impl fmt::Display for OfOneStartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSettings(reason) => write!(f, "enterprise of one settings: {reason}"),
            Self::StoreUnavailable(reason) => write!(f, "enterprise of one store: {reason}"),
            Self::EnterpriseMismatch { pinned, found } => write!(
                f,
                "enterprise-of-one.sqlite3 and enterprise-link.sqlite3 are out of step: \
                 link pins enterprise '{}' but record holds {:?}; \
                 restore matching copies from the same moment or reset the deployment's people",
                pinned.as_str(),
                found.as_ref().map(|id| id.as_str())
            ),
            Self::RevisionRollback { held, record } => write!(
                f,
                "enterprise-of-one.sqlite3 and enterprise-link.sqlite3 are out of step: \
                 link holds view revision {} but record is at older revision {}; \
                 restore matching copies from the same moment or reset the deployment's people",
                held.get(),
                record.get()
            ),
            Self::InvalidStoredView(reason) => write!(
                f,
                "enterprise-link.sqlite3 holds a view that failed verification ({}); \
                 restore a matching copy or reset the deployment's people",
                reason.as_str()
            ),
            Self::KeyUnreachable => write!(
                f,
                "secrets.sqlite3 and enterprise-link.sqlite3 are out of step: \
                 the signing keyring's current key is not pinned or reachable by kept rotations; \
                 restore matching copies from the same moment or reset the deployment's people"
            ),
            Self::MissingMember { person } => write!(
                f,
                "enterprise-of-one.sqlite3 and auth registry are out of step: \
                 registry member '{}' is not a person in the enterprise-of-one record; \
                 restore matching copies from the same moment or reset the deployment's people",
                person.as_str()
            ),
        }
    }
}

fn sign_in(hosted: &HostedIdentity) -> SignInSource {
    SignInSource {
        issuer: hosted.issuer().to_owned(),
        client: hosted.client_id().to_owned(),
        membership: match hosted.membership() {
            HostedMembership::Token { .. } => MembershipSource::TokenClaim,
            HostedMembership::Roster { .. } => MembershipSource::Roster,
            HostedMembership::Feed(_) => MembershipSource::Feed,
            HostedMembership::Listing(_) => MembershipSource::Listing,
        },
    }
}

pub(super) async fn durable_of_one_with_stores<S>(
    start: OfOne<'_>,
    store: Arc<S>,
    signer: Arc<AuthoritySigner>,
    link_store: Arc<dyn LinkStateStore>,
) -> Result<OfOneLink, OfOneStartError>
where
    S: EnterpriseStore + EnterpriseFeed + 'static,
{
    let settings = OfOneSettings {
        organization: start.organization,
        organization_name: start.organization_name,
        key: start.key,
        sign_in: start.hosted.map(sign_in),
        gateway: start.gateway,
        origin: start.origin.clone(),
    };
    let desired = of_one_start(&settings)
        .map_err(|error| OfOneStartError::InvalidSettings(error.to_string()))?;
    let own = OwnFacts {
        keys: desired.keys.clone(),
        origin: desired.origin.clone(),
        local_issuer: settings
            .sign_in
            .is_none()
            .then(|| desired.identity.issuer.clone()),
    };

    let persisted = link_store
        .load()
        .map_err(OfOneStartError::StoreUnavailable)?;
    let existing = match store.holder_of(start.organization).await {
        Ok(Some(holder)) => store
            .read(&holder)
            .await
            .map_err(|_| OfOneStartError::StoreUnavailable("read enterprise record".into()))?,
        Ok(None) => None,
        Err(_) => {
            return Err(OfOneStartError::StoreUnavailable(
                "read enterprise holder".into(),
            ))
        }
    };
    let (current_key, kept_rotations) = signer
        .snapshot()
        .map_err(|error| OfOneStartError::StoreUnavailable(error.to_string()))?;

    let check = Arc::new(Ed25519ViewCheck);
    if let Some(link_state) = &persisted {
        let Some(record) = &existing else {
            return Err(OfOneStartError::EnterpriseMismatch {
                pinned: link_state.pinned.enterprise().clone(),
                found: None,
            });
        };
        if record.id() != link_state.pinned.enterprise() {
            return Err(OfOneStartError::EnterpriseMismatch {
                pinned: link_state.pinned.enterprise().clone(),
                found: Some(record.id().clone()),
            });
        }
        if let Some(last_view) = &link_state.last_view {
            match check.receive(None, last_view, &link_state.pinned).view {
                ViewApplied::Applied(view) => {
                    if view.revision() > record.revision() {
                        return Err(OfOneStartError::RevisionRollback {
                            held: view.revision(),
                            record: record.revision(),
                        });
                    }
                }
                ViewApplied::Dropped(reason) => {
                    return Err(OfOneStartError::InvalidStoredView(reason));
                }
            }
        }
        if !link_state.pinned.reaches(&current_key, &kept_rotations) {
            return Err(OfOneStartError::KeyUnreachable);
        }
    }
    if !start.registry_members.is_empty() {
        match &existing {
            None => {
                return Err(OfOneStartError::MissingMember {
                    person: start.registry_members[0].clone(),
                });
            }
            Some(record) => {
                for member in start.registry_members {
                    let known = PersonId::new(member.as_str())
                        .ok()
                        .and_then(|id| record.person(&id))
                        .is_some()
                        || own.local_issuer.as_ref().is_some_and(|issuer| {
                            Subject::new(member.as_str())
                                .ok()
                                .map(|subject| Binding {
                                    issuer: issuer.clone(),
                                    client: desired.identity.client.clone(),
                                    subject,
                                })
                                .and_then(|binding| record.resolve(&binding))
                                .is_some()
                        });
                    if !known {
                        return Err(OfOneStartError::MissingMember {
                            person: member.clone(),
                        });
                    }
                }
            }
        }
    }

    let policy = Arc::new(
        CedarEnterprisePolicy::new()
            .map_err(|error| OfOneStartError::StoreUnavailable(error.to_string()))?,
    );
    let ids = Arc::new(RandomIds);

    let record = match existing {
        Some(record) => {
            if record.identity() != &desired.identity {
                let authority = Authority::new(store.clone(), policy.clone(), ids.clone());
                let change = Change::SetOwnIdentity {
                    identity: desired.identity.clone(),
                };
                match authority
                    .apply_current(record.id(), &Actor::Authority, &change)
                    .await
                {
                    StoreAnswer::Committed(_) | StoreAnswer::Unchanged => {}
                    StoreAnswer::Refused(refusal) => {
                        return Err(OfOneStartError::StoreUnavailable(format!(
                            "set own identity refused: {}",
                            refusal.as_str()
                        )));
                    }
                    other => {
                        return Err(OfOneStartError::StoreUnavailable(format!(
                            "set own identity failed: {other:?}"
                        )));
                    }
                }
            }
            record
        }
        None => {
            let founded = EnterpriseRecord::of_one(desired);
            match store.found(founded.clone(), &Actor::Authority).await {
                StoreAnswer::Committed(_) => founded,
                StoreAnswer::Refused(refusal) => {
                    return Err(OfOneStartError::StoreUnavailable(format!(
                        "founding refused: {}",
                        refusal.as_str()
                    )));
                }
                other => {
                    return Err(OfOneStartError::StoreUnavailable(format!(
                        "founding failed: {other:?}"
                    )));
                }
            }
        }
    };

    let (initial_pins, initial_tls_root, initial_origin, initial_view) = match persisted {
        Some(link_state) => (
            link_state.pinned,
            link_state.tls_root,
            link_state.authority_origin,
            link_state.last_view,
        ),
        None => (
            PinnedKeys::new(
                record.id().clone(),
                start.organization.clone(),
                [current_key],
            ),
            None,
            None,
            None,
        ),
    };

    let authority = Arc::new(Authority::new(store.clone(), policy.clone(), ids.clone()));
    let directory_sync: Arc<dyn EnterpriseDirectorySync> =
        Arc::new(AuthorityDirectorySync::new(authority));
    let enterprise_id = record.id().clone();
    let initial_directory_cursor = record
        .directory()
        .cursor
        .as_ref()
        .map(|cursor| cursor.as_str().to_owned());
    let calls = Arc::new(AuthorityCalls::in_process(
        store.clone(),
        store,
        policy,
        ids,
        Arc::new(signer),
    ));
    let apply = Arc::new(InProcessApply::new(calls.clone(), start.clock.clone()));
    let feed = Arc::new(InProcessFeed::new(calls.clone(), start.clock.clone()));
    let admin_relay = Arc::new(InProcessAdmin::new(
        calls,
        start.organization.clone(),
        start.clock.clone(),
    ));
    let cache = Arc::new(
        ViewCache::with_store(
            initial_pins,
            initial_tls_root,
            initial_origin,
            initial_view,
            check,
            link_store,
        )
        .map_err(OfOneStartError::StoreUnavailable)?,
    );
    let link = Arc::new(EnterpriseLink::new(
        start.organization.clone(),
        LinkPorts { feed, apply },
        cache,
        own,
    ));
    link.refresh().await;
    if link.cache().held().is_none() {
        return Err(OfOneStartError::StoreUnavailable(
            "initial enterprise view refresh produced no view".into(),
        ));
    }
    Ok(OfOneLink {
        enterprise_id,
        link,
        admin_relay,
        directory_sync: Some(directory_sync),
        initial_directory_cursor,
    })
}

pub(super) async fn of_one(
    start: OfOne<'_>,
    leader: &Leader,
    config: &Environment,
    statement_signer: Arc<dyn nessa_auth_pairing::adapters::org_statement::StatementSigner>,
) -> Result<OfOneLink, RunError> {
    let opened_link = leader
        .sql(&ENTERPRISE_LINK)
        .ok_or_else(|| RunError::Agent("enterprise-link SQL store unavailable".into()))?;
    let link_store: Arc<dyn LinkStateStore> = Arc::new(SqlLinkStore::new(opened_link.store));
    let persisted = link_store.load().map_err(RunError::Agent)?;

    if let Some(link_state) = persisted.as_ref() {
        if let (Some(raw_origin), Some(tls_root)) =
            (link_state.authority_origin.as_deref(), link_state.tls_root)
        {
            if let Some(hosted) = start.hosted {
                let matches_persisted = link_state
                    .last_view
                    .as_ref()
                    .and_then(|signed| {
                        match Ed25519ViewCheck
                            .receive(None, signed, &link_state.pinned)
                            .view
                        {
                            ViewApplied::Applied(view) => Some(view),
                            ViewApplied::Dropped(_) => None,
                        }
                    })
                    .is_some_and(|view| {
                        view.identity().issuer.as_str() == hosted.issuer()
                            && view.identity().client.as_str() == hosted.client_id()
                    });
                if !matches_persisted {
                    return Err(RunError::Agent(
                        "served enterprise refuses NESSA_IDENTITY_* settings".into(),
                    ));
                }
                tracing::warn!(
                    "reconnecting joined served enterprise while NESSA_IDENTITY_* is still set; the served enterprise view owns identity"
                );
            }
            let origin = HttpOrigin::parse(raw_origin).ok_or_else(|| {
                RunError::Agent(format!("invalid persisted authority origin: {raw_origin}"))
            })?;
            let address = nessa_enterprise::domain::AuthorityAddress::new(origin, tls_root);
            let served_enterprise = link_state.pinned.enterprise().clone();
            let cache = Arc::new(
                ViewCache::with_store(
                    link_state.pinned.clone(),
                    link_state.tls_root,
                    link_state.authority_origin.clone(),
                    link_state.last_view.clone(),
                    Arc::new(Ed25519ViewCheck),
                    link_store,
                )
                .map_err(RunError::Agent)?,
            );
            let pin_cache = cache.clone();
            let pins =
                nessa_enterprise::infrastructure::served::tls::TlsRootPins::dynamic(move || {
                    pin_cache.tls_roots_for(&served_enterprise, tls_root)
                });
            let client = Arc::new(
                nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
                    address,
                    pins,
                    statement_signer,
                    start.organization.clone(),
                    start.clock.clone(),
                ),
            );
            let own = OwnFacts {
                keys: nessa_enterprise::domain::OrgKeys::new(vec![start.key])
                    .map_err(|error| RunError::Agent(error.to_string()))?,
                origin: start.origin,
                local_issuer: None,
            };
            let link = Arc::new(EnterpriseLink::new(
                start.organization.clone(),
                LinkPorts {
                    feed: client.clone(),
                    apply: client.clone(),
                },
                cache,
                own,
            ));
            link.refresh().await;
            let enterprise_id = link.cache().enterprise();
            return Ok(OfOneLink {
                enterprise_id,
                link,
                admin_relay: client,
                directory_sync: None,
                initial_directory_cursor: None,
            });
        }
    }

    let opened_record = leader
        .sql(&ENTERPRISE_OF_ONE)
        .ok_or_else(|| RunError::Agent("enterprise-of-one SQL store unavailable".into()))?;
    let store = Arc::new(
        SqlEnterpriseStore::new(opened_record.store, DEFAULT_MAX_AGE_MS, start.clock.clone())
            .with_unavailable_probe(Arc::new(|| {
                nessa_eval_control::flag(nessa_eval_control::Flag::EnterpriseStoreUnavailable)
            })),
    );
    if let Some(link_state) = &persisted {
        let existing = match store.holder_of(start.organization).await {
            Ok(Some(holder)) => store
                .read(&holder)
                .await
                .map_err(|_| RunError::Agent("enterprise-of-one store unavailable".into()))?,
            Ok(None) => None,
            Err(_) => {
                return Err(RunError::Agent(
                    "enterprise-of-one store unavailable".into(),
                ))
            }
        };
        let Some(record) = existing else {
            return Err(RunError::Agent(
                OfOneStartError::EnterpriseMismatch {
                    pinned: link_state.pinned.enterprise().clone(),
                    found: None,
                }
                .to_string(),
            ));
        };
        if record.id() != link_state.pinned.enterprise() {
            return Err(RunError::Agent(
                OfOneStartError::EnterpriseMismatch {
                    pinned: link_state.pinned.enterprise().clone(),
                    found: Some(record.id().clone()),
                }
                .to_string(),
            ));
        }
    }
    let opened_secrets = leader
        .sql(&SECRETS)
        .ok_or_else(|| RunError::Agent("enterprise-of-one secrets store unavailable".into()))?;
    let auth = config
        .auth_directory
        .clone()
        .ok_or_else(|| RunError::Agent("enterprise-of-one: no namespace directory".into()))?;
    let config = config.clone();
    let epoch = leader.epoch();
    let held = leader.key_wraps();
    let signer = nessa_telemetry::blocking(move || {
        let wraps = match held {
            Some(wraps) => wraps,
            None => key_wraps(&config, &auth)?,
        };
        let secrets = SecretStore::new(Arc::new(SqlSealedRows::new(opened_secrets.store)), wraps);
        AuthoritySigner::ensure(secrets, epoch)
            .map_err(|error| RunError::Agent(format!("enterprise-of-one signer: {error}")))
    })
    .await
    .map_err(|error| RunError::Agent(format!("enterprise-of-one signer task: {error}")))??;
    durable_of_one_with_stores(start, store, Arc::new(signer), link_store)
        .await
        .map_err(|error| RunError::Agent(error.to_string()))
}

pub(super) fn local_owner_binding(gateway: &str) -> Result<Binding, RunError> {
    Ok(Binding {
        issuer: Issuer::new(format!("nessa-local:{gateway}"))
            .map_err(|error| RunError::Agent(format!("owner issuer: {error}")))?,
        client: ClientId::new("owner")
            .map_err(|error| RunError::Agent(format!("owner client: {error}")))?,
        subject: Subject::new("owner")
            .map_err(|error| RunError::Agent(format!("owner subject: {error}")))?,
    })
}

pub(super) async fn bind_local_owner_in_of_one(
    leader: &Leader,
    clock: Arc<dyn Clock>,
    organization: &OrganizationId,
    gateway: &str,
    owner_person: PersonId,
    display_name: &str,
    key: DeviceKey,
) -> Result<(), RunError> {
    let policy = Arc::new(
        CedarEnterprisePolicy::new()
            .map_err(|error| RunError::Agent(format!("enterprise policy: {error}")))?,
    );
    let ids = Arc::new(RandomIds);
    let settings = OfOneSettings {
        organization,
        organization_name: None,
        key,
        sign_in: None,
        gateway,
        origin: None,
    };
    let desired = of_one_start(&settings)
        .map_err(|error| RunError::Agent(format!("enterprise-of-one settings: {error}")))?;
    let owner_name = PersonName::new(display_name)
        .or_else(|_| PersonName::new("Owner"))
        .map_err(|error| RunError::Agent(format!("owner display name: {error}")))?;
    let owner_binding = local_owner_binding(gateway)?;
    let opened = leader
        .sql(&ENTERPRISE_OF_ONE)
        .ok_or_else(|| RunError::Agent("enterprise-of-one SQL store unavailable".into()))?;
    let store = Arc::new(
        SqlEnterpriseStore::new(opened.store, DEFAULT_MAX_AGE_MS, clock).with_unavailable_probe(
            Arc::new(|| {
                nessa_eval_control::flag(nessa_eval_control::Flag::EnterpriseStoreUnavailable)
            }),
        ),
    );
    let enterprise_id = match store.holder_of(organization).await {
        Ok(Some(id)) => id,
        Ok(None) => {
            let id = desired.id.clone();
            let record = EnterpriseRecord::of_one(desired);
            match store.found(record, &Actor::Authority).await {
                StoreAnswer::Committed(_) => id,
                other => {
                    return Err(RunError::Agent(format!(
                        "enterprise-of-one founding failed: {other:?}"
                    )));
                }
            }
        }
        Err(_) => {
            return Err(RunError::Agent(
                "enterprise-of-one store unavailable".into(),
            ));
        }
    };
    let authority = Authority::new(store, policy, ids);
    let change = Change::Bind {
        binding: owner_binding,
        email: None,
        display_name: owner_name,
        minted: owner_person,
    };
    match authority
        .apply_current(
            &enterprise_id,
            &Actor::Organization(organization.clone()),
            &change,
        )
        .await
    {
        StoreAnswer::Committed(_) | StoreAnswer::Unchanged => Ok(()),
        other => Err(RunError::Agent(format!(
            "enterprise-of-one owner bind failed: {other:?}"
        ))),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ServedStartError {
    IdentityEnvRefused,
}

#[allow(dead_code)]
pub(super) struct ServedLink {
    pub link: Arc<EnterpriseLink>,
    pub join_target: Arc<dyn nessa_enterprise::application::JoinTarget>,
    pub admin_relay: Arc<dyn nessa_enterprise::application::AuthorityAdmin>,
}

#[allow(dead_code)]
pub(super) struct Served<'a> {
    pub organization: OrganizationId,
    pub token: nessa_enterprise::domain::InviteToken,
    pub hosted: Option<&'a HostedIdentity>,
    pub signer: Arc<dyn nessa_auth_pairing::adapters::org_statement::StatementSigner>,
    pub clock: Arc<dyn Clock>,
    pub own: OwnFacts,
}

#[allow(dead_code)]
pub(super) async fn served(start: Served<'_>) -> Result<ServedLink, ServedStartError> {
    if start.hosted.is_some() {
        return Err(ServedStartError::IdentityEnvRefused);
    }
    let cache = Arc::new(ViewCache::new(
        start.token.pins(start.organization.clone()),
        Arc::new(Ed25519ViewCheck),
    ));
    let served_enterprise = start.token.enterprise.clone();
    let initial_root = *start.token.authority.tls_root_sha256();
    let pin_cache = cache.clone();
    let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::dynamic(move || {
        pin_cache.tls_roots_for(&served_enterprise, initial_root)
    });
    let client = Arc::new(
        nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
            start.token.authority.clone(),
            pins,
            start.signer,
            start.organization.clone(),
            start.clock,
        ),
    );
    let link = Arc::new(EnterpriseLink::new(
        start.organization,
        LinkPorts {
            feed: client.clone(),
            apply: client.clone(),
        },
        cache,
        start.own,
    ));
    link.refresh().await;
    Ok(ServedLink {
        link,
        join_target: client.clone(),
        admin_relay: client,
    })
}

pub(super) struct ServedAuthorityConnector {
    organization: OrganizationId,
    signer: Arc<dyn nessa_auth_pairing::adapters::org_statement::StatementSigner>,
    clock: Arc<dyn Clock>,
}

pub(super) fn served_connector(
    organization: OrganizationId,
    signer: Arc<dyn nessa_auth_pairing::adapters::org_statement::StatementSigner>,
    clock: Arc<dyn Clock>,
) -> Arc<dyn nessa_enterprise::link::application::AuthorityConnector> {
    Arc::new(ServedAuthorityConnector {
        organization,
        signer,
        clock,
    })
}

impl nessa_enterprise::link::application::AuthorityConnector for ServedAuthorityConnector {
    fn connect(
        &self,
        enterprise: nessa_enterprise::domain::EnterpriseId,
        address: nessa_enterprise::domain::AuthorityAddress,
        cache: Arc<ViewCache>,
    ) -> nessa_enterprise::link::application::ConnectedAuthority {
        let initial_root = *address.tls_root_sha256();
        let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::dynamic(move || {
            cache.tls_roots_for(&enterprise, initial_root)
        });
        let client = Arc::new(
            nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
                address,
                pins,
                self.signer.clone(),
                self.organization.clone(),
                self.clock.clone(),
            ),
        );
        nessa_enterprise::link::application::ConnectedAuthority {
            feed: client.clone(),
            apply: client.clone(),
            join: client.clone(),
            admin: client,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_auth::domain::org_statement::StatementKind;
    use nessa_auth_pairing::{
        adapters::org_statement::{SignerError, StatementSigner},
        domain::pairing::DeviceKey,
    };
    use nessa_enterprise::domain::{
        AuthorityAddress, EnterpriseId, EnterpriseName, InviteId, InviteToken, Milliseconds,
        OrgKeys, OrgName,
    };
    use nessa_enterprise::link::application::PersistedLinkState;

    struct DummySigner(DeviceKey);

    impl StatementSigner for DummySigner {
        fn public_key(&self) -> DeviceKey {
            self.0
        }

        fn sign(&self, _kind: StatementKind, _body: &[u8]) -> Result<[u8; 64], SignerError> {
            Ok([0u8; 64])
        }
    }

    struct FixedClock;

    impl Clock for FixedClock {
        fn unix_seconds(&self) -> u64 {
            1_000
        }

        fn unix_milliseconds(&self) -> u64 {
            1_000_000
        }
    }

    #[tokio::test]
    async fn spec_entorg_028_served_enterprise_refuses_identity_env() {
        let env = nessa_gateway_host::env::Environment::load(
            &crate::env::MockEnv::new()
                .set("NESSA_IDENTITY_PROVIDER", "oidc")
                .set("NESSA_IDENTITY_ISSUER", "https://id.example")
                .set("NESSA_IDENTITY_CLIENT_ID", "client-1")
                .set("NESSA_IDENTITY_MEMBERS", "roster")
                .set("NESSA_IDENTITY_FIRST_ADMIN", "admin@example.com"),
        )
        .unwrap();
        let hosted = env.hosted_identity().expect("hosted identity configured");
        let key = DeviceKey::new([7u8; DeviceKey::LENGTH]);
        let signer = DummySigner(key);
        let token = InviteToken {
            enterprise: EnterpriseId::new("ent-1").unwrap(),
            enterprise_name: EnterpriseName::new("Acme").unwrap(),
            invite: InviteId::new("inv-1").unwrap(),
            organization_name: OrgName::new("Org A").unwrap(),
            expires_at_ms: Milliseconds::new(2_000_000).unwrap(),
            issued_at_ms: Milliseconds::new(1_000_000).unwrap(),
            authority: AuthorityAddress::new(
                HttpOrigin::parse("https://ent.example").unwrap(),
                [0x11; 32],
            ),
            view_key: key,
        };
        let signer = Arc::new(signer);
        let result = served(Served {
            organization: OrganizationId::new("org-a").unwrap(),
            token,
            hosted: Some(hosted),
            signer: signer.clone(),
            clock: Arc::new(FixedClock),
            own: OwnFacts {
                keys: OrgKeys::new(vec![key]).unwrap(),
                origin: None,
                local_issuer: None,
            },
        })
        .await;
        assert!(matches!(result, Err(ServedStartError::IdentityEnvRefused)));
        let _connector = served_connector(
            OrganizationId::new("org-a").unwrap(),
            signer,
            Arc::new(FixedClock),
        );
    }

    struct TestClock(std::sync::atomic::AtomicU64);

    impl Clock for TestClock {
        fn unix_seconds(&self) -> u64 {
            self.0.load(std::sync::atomic::Ordering::SeqCst) / 1_000
        }

        fn unix_milliseconds(&self) -> u64 {
            self.0.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    struct DurableFixture {
        _dir: tempfile::TempDir,
        state: std::path::PathBuf,
        record_path: std::path::PathBuf,
        link_path: std::path::PathBuf,
        secrets_path: std::path::PathBuf,
        org: OrganizationId,
        key: DeviceKey,
        clock: Arc<TestClock>,
    }

    impl DurableFixture {
        fn new() -> Self {
            let dir = tempfile::TempDir::new().unwrap();
            let env =
                crate::env::MockEnv::new().set("NESSA_DATA_DIR", dir.path().to_string_lossy());
            let config = Environment::load(&env).unwrap();
            let state = config.auth_directory.clone().unwrap();
            let record_path = state.join(ENTERPRISE_OF_ONE.file());
            let link_path = state.join(ENTERPRISE_LINK.file());
            let secrets_path = state.join(SECRETS.file());
            Self {
                _dir: dir,
                state,
                record_path,
                link_path,
                secrets_path,
                org: OrganizationId::new("org-a").unwrap(),
                key: DeviceKey::new([7u8; DeviceKey::LENGTH]),
                clock: Arc::new(TestClock(std::sync::atomic::AtomicU64::new(1_000_000))),
            }
        }

        fn config(&self) -> Environment {
            let env = crate::env::MockEnv::new()
                .set("NESSA_DATA_DIR", self._dir.path().to_string_lossy());
            Environment::load(&env).unwrap()
        }

        fn advance_ms(&self, delta: u64) {
            self.clock
                .0
                .fetch_add(delta, std::sync::atomic::Ordering::SeqCst);
        }

        async fn lead(&self) -> Leader {
            let config = self.config();
            for _ in 0..40 {
                if let Ok(leader) = super::super::leader::lead_now(&config).await {
                    return leader;
                }
                nessa_timer::clock::sleep(std::time::Duration::from_millis(10)).await;
            }
            super::super::leader::lead_now(&config).await.unwrap()
        }

        fn open_record(&self, leader: &Leader) -> Arc<SqlEnterpriseStore> {
            let opened = leader.sql(&ENTERPRISE_OF_ONE).unwrap();
            Arc::new(SqlEnterpriseStore::new(
                opened.store,
                DEFAULT_MAX_AGE_MS,
                self.clock.clone(),
            ))
        }

        fn open_link(&self, leader: &Leader) -> Arc<dyn LinkStateStore> {
            let opened = leader.sql(&ENTERPRISE_LINK).unwrap();
            Arc::new(SqlLinkStore::new(opened.store))
        }

        fn open_signer(&self, leader: &Leader) -> Arc<AuthoritySigner> {
            let opened = leader.sql(&SECRETS).unwrap();
            let wraps = key_wraps(&self.config(), &self.state).unwrap();
            let secrets = SecretStore::new(Arc::new(SqlSealedRows::new(opened.store)), wraps);
            Arc::new(AuthoritySigner::ensure(secrets, leader.epoch()).unwrap())
        }

        async fn start_with_hosted(
            &self,
            leader: &Leader,
            hosted: Option<&HostedIdentity>,
        ) -> Result<OfOneLink, OfOneStartError> {
            durable_of_one_with_stores(
                OfOne {
                    organization: &self.org,
                    organization_name: Some("Org A"),
                    key: self.key,
                    hosted,
                    gateway: "gw-1",
                    origin: None,
                    clock: self.clock.clone(),
                    registry_members: &[],
                },
                self.open_record(leader),
                self.open_signer(leader),
                self.open_link(leader),
            )
            .await
        }
    }

    #[tokio::test]
    async fn spec_entid_011_restart_keeps_bound_person_id() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        let ent_id = first.link.cache().enterprise();
        let binding = Binding {
            issuer: Issuer::new("nessa-local:gw-1").unwrap(),
            client: ClientId::new("owner").unwrap(),
            subject: Subject::new("owner").unwrap(),
        };
        let store = fx.open_record(&l1);
        let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
        let ids = Arc::new(RandomIds);
        let minted = PersonId::of(&binding);
        let authority = Authority::new(store, policy, ids);
        assert!(matches!(
            authority
                .apply_current(
                    &ent_id,
                    &Actor::Organization(fx.org.clone()),
                    &Change::Bind {
                        binding: binding.clone(),
                        email: None,
                        display_name: PersonName::new("Owner").unwrap(),
                        minted: minted.clone(),
                    },
                )
                .await,
            StoreAnswer::Committed(_)
        ));
        first.link.refresh().await;
        drop(first);
        let _ = l1.release().await;

        let l2 = fx.lead().await;
        let second = fx.start_with_hosted(&l2, None).await.unwrap();
        let record = fx.open_record(&l2).read(&ent_id).await.unwrap().unwrap();
        assert_eq!(record.resolve(&binding).map(|p| p.id()), Some(&minted));
        assert_eq!(second.link.cache().held().unwrap().enterprise(), &ent_id);
        let _ = l2.release().await;
    }

    #[tokio::test]
    async fn spec_entid_011_record_lost_with_link_refused() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        drop(first);
        let _ = l1.release().await;
        std::fs::remove_file(&fx.record_path).unwrap();

        let l2 = fx.lead().await;
        let err = fx.start_with_hosted(&l2, None).await.err().unwrap();
        let _ = l2.release().await;
        assert!(matches!(
            err,
            OfOneStartError::EnterpriseMismatch { found: None, .. }
        ));
    }

    #[tokio::test]
    async fn spec_entid_011_revision_rollback_refused() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        let backup = fx._dir.path().join("record-backup.sqlite3");
        std::fs::copy(&fx.record_path, &backup).unwrap();

        let ent_id = first.link.cache().enterprise();
        let store = fx.open_record(&l1);
        let policy = Arc::new(CedarEnterprisePolicy::new().unwrap());
        let ids = Arc::new(RandomIds);
        let authority = Authority::new(store, policy, ids.clone());
        let _ = authority
            .apply_current(
                &ent_id,
                &Actor::Organization(fx.org.clone()),
                &Change::Bind {
                    binding: local_owner_binding("gw-1").unwrap(),
                    email: None,
                    display_name: PersonName::new("Owner").unwrap(),
                    minted: PersonId::of(&local_owner_binding("gw-1").unwrap()),
                },
            )
            .await;
        first.link.refresh().await;
        drop(first);
        let _ = l1.release().await;

        std::fs::copy(&backup, &fx.record_path).unwrap();
        let l2 = fx.lead().await;
        let err = fx.start_with_hosted(&l2, None).await.err().unwrap();
        let _ = l2.release().await;
        assert!(matches!(err, OfOneStartError::RevisionRollback { .. }));
    }

    #[tokio::test]
    async fn spec_entid_011_keyring_missing_with_link_refused() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        drop(first);
        let _ = l1.release().await;
        std::fs::remove_file(&fx.secrets_path).unwrap();

        let l2 = fx.lead().await;
        let err = fx.start_with_hosted(&l2, None).await.err().unwrap();
        let _ = l2.release().await;
        assert!(matches!(err, OfOneStartError::KeyUnreachable));
    }

    #[tokio::test]
    async fn spec_entid_011_keyring_rotated_reaches_new_key_and_rollback_refused() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        let secrets_backup = fx._dir.path().join("secrets-backup.sqlite3");
        std::fs::copy(&fx.secrets_path, &secrets_backup).unwrap();
        let signer = fx.open_signer(&l1);
        let old_key = signer.key().unwrap();
        assert!(signer.rotate(l1.epoch(), &old_key).unwrap().is_some());
        drop(first);
        let _ = l1.release().await;

        fx.advance_ms(DEFAULT_MAX_AGE_MS);
        let l2 = fx.lead().await;
        let rotated_start = fx.start_with_hosted(&l2, None).await.unwrap();
        assert!(rotated_start.link.cache().held().is_some());
        drop(rotated_start);
        let _ = l2.release().await;

        std::fs::copy(&secrets_backup, &fx.secrets_path).unwrap();
        let l3 = fx.lead().await;
        let err = fx.start_with_hosted(&l3, None).await.err().unwrap();
        let _ = l3.release().await;
        assert!(matches!(err, OfOneStartError::KeyUnreachable));
    }

    #[tokio::test]
    async fn spec_entid_011_link_lost_alone_repins() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        let ent_id = first.link.cache().enterprise();
        drop(first);
        let _ = l1.release().await;

        std::fs::remove_file(&fx.link_path).unwrap();
        let l2 = fx.lead().await;
        let restarted = fx.start_with_hosted(&l2, None).await.unwrap();
        assert_eq!(restarted.link.cache().enterprise(), ent_id);
        assert!(restarted.link.cache().held().is_some());
        let _ = l2.release().await;
    }

    #[tokio::test]
    async fn spec_visit_018_restart_keeps_the_address() {
        let fx = DurableFixture::new();
        let leader = fx.lead().await;
        fx.open_link(&leader)
            .save(&PersistedLinkState {
                pinned: PinnedKeys::new(
                    EnterpriseId::new("ent-1").unwrap(),
                    fx.org.clone(),
                    [fx.key],
                ),
                tls_root: Some([0x11; 32]),
                authority_origin: Some("https://127.0.0.1:1".to_owned()),
                last_view: None,
            })
            .unwrap();
        let address = HttpOrigin::parse("https://team.example.com").unwrap();
        let started = of_one(
            OfOne {
                organization: &fx.org,
                organization_name: Some("Org A"),
                key: fx.key,
                hosted: None,
                gateway: "gw-1",
                origin: Some(address.clone()),
                clock: fx.clock.clone(),
                registry_members: &[],
            },
            &leader,
            &fx.config(),
            Arc::new(DummySigner(fx.key)),
        )
        .await
        .unwrap();
        let _ = leader.release().await;
        assert_eq!(started.link.own().origin, Some(address));
    }

    #[tokio::test]
    async fn spec_entid_011_settings_change_updates_identity() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        let ent_id = first.link.cache().enterprise();
        drop(first);
        let _ = l1.release().await;

        let env = nessa_gateway_host::env::Environment::load(
            &crate::env::MockEnv::new()
                .set("NESSA_IDENTITY_PROVIDER", "oidc")
                .set("NESSA_IDENTITY_ISSUER", "https://new-idp.example")
                .set("NESSA_IDENTITY_CLIENT_ID", "client-2")
                .set("NESSA_IDENTITY_MEMBERS", "roster")
                .set("NESSA_IDENTITY_FIRST_ADMIN", "admin@example.com"),
        )
        .unwrap();
        let hosted = env.hosted_identity().unwrap();
        let l2 = fx.lead().await;
        let restarted = fx.start_with_hosted(&l2, Some(hosted)).await.unwrap();
        let view = restarted.link.cache().held().unwrap();
        assert_eq!(view.enterprise(), &ent_id);
        assert_eq!(view.identity().issuer.as_str(), "https://new-idp.example");
        assert_eq!(view.identity().client.as_str(), "client-2");
        let _ = l2.release().await;
    }

    #[tokio::test]
    async fn spec_entid_011_missing_member_refused() {
        let fx = DurableFixture::new();
        let l1 = fx.lead().await;
        let first = fx.start_with_hosted(&l1, None).await.unwrap();
        drop(first);
        let _ = l1.release().await;

        let l2 = fx.lead().await;
        let missing = PrincipalId::new("pe_missing_member_from_record").unwrap();
        let store = fx.open_record(&l2);
        let signer = fx.open_signer(&l2);
        let link_store = fx.open_link(&l2);
        let err = durable_of_one_with_stores(
            OfOne {
                organization: &fx.org,
                organization_name: Some("Solo"),
                key: fx.key,
                hosted: None,
                gateway: "gw-local",
                origin: None,
                clock: fx.clock.clone(),
                registry_members: std::slice::from_ref(&missing),
            },
            store,
            signer,
            link_store,
        )
        .await
        .err()
        .unwrap();
        let _ = l2.release().await;
        assert_eq!(err, OfOneStartError::MissingMember { person: missing });
    }

    #[tokio::test]
    async fn spec_entorg_035_only_the_invite_that_was_used_is_put_away() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("invite");
        let kept = InviteFile(path.clone());
        kept.used("first").await;
        assert!(!path.exists());
        std::fs::write(&path, "second\n").unwrap();
        kept.used("first").await;
        assert_eq!(kept.token().await.as_deref(), Some("second"));
        kept.used("second").await;
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    }
}
