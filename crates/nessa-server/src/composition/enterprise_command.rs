use super::identity::Https;
use super::leader::{self, Leader, ENTERPRISE, SECRETS};
use super::local_auth::SystemClock;
use super::stores::secrets::key_wraps;
use crate::core::RunError;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::PersonName;
use nessa_deployment::application::{Initiator, WorkloadIdentity};
use nessa_enterprise::application::{
    operator_of, reconcile_rotation_audit, rotate_key_audited, Authority, AuthorityCalls,
    EnterpriseIdSource, EnterpriseSigner, EnterpriseStore, RotationAuditError, RotationOutcome,
    StoreAnswer,
};
use nessa_enterprise::domain::{
    Actor, AuthorityAddress, Binding, Change, ClientId, EnterpriseId, EnterpriseName, Founder,
    IdentitySource, InviteRef, InviteToken, Issuer, MembershipSource, Milliseconds, Operator,
    OrgName, ServedEnterprise, Subject, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::served::caller::ServedCallerCheck;
use nessa_enterprise::infrastructure::served::oidc::OidcAdminSessions;
use nessa_enterprise::infrastructure::served::server::{serve_on, ServedEndpoint};
use nessa_enterprise::infrastructure::served::tls;
use nessa_enterprise::infrastructure::signer::AuthoritySigner;
use nessa_enterprise::infrastructure::sql::SqlEnterpriseStore;
use nessa_enterprise::infrastructure::wire::encode_invite_token;
use nessa_gateway::cli::entrypoint::{
    EnterpriseCommand, EnterpriseFoundOptions, EnterpriseInviteOptions,
    EnterpriseRegisterOrgOptions, ENTERPRISE_HELP,
};
use nessa_gateway::enterprise::infrastructure::RandomIds;
use nessa_gateway::env::Environment;
use nessa_gateway::leader_relay::FileIdentity;
use nessa_secrets::application::SecretStore;
use nessa_secrets::infrastructure::SqlSealedRows;
use nessa_types::http_origin::HttpOrigin;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

const DEFAULT_INVITE_TTL_SECS: u64 = 7 * 24 * 60 * 60;
const LEASE_POLL_INTERVAL: Duration = Duration::from_millis(250);

fn variable(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

fn failed(what: &str) -> impl Fn(&dyn std::fmt::Display) -> RunError + '_ {
    move |error| RunError::Agent(format!("nessa enterprise: {what}: {error}"))
}

fn configured_max_age_ms() -> Result<u64, RunError> {
    #[cfg(feature = "eval")]
    if let Some(raw) = variable("NESSA_ENTERPRISE_MAX_AGE_MS") {
        return raw
            .parse::<u64>()
            .ok()
            .filter(|&value| value > 0)
            .ok_or_else(|| {
                RunError::Agent(
                    "nessa enterprise: NESSA_ENTERPRISE_MAX_AGE_MS must be a positive integer"
                        .into(),
                )
            });
    }
    Ok(DEFAULT_MAX_AGE_MS)
}

fn open_enterprise_store(
    leader: &Leader,
    clock: Arc<dyn Clock>,
) -> Result<Arc<SqlEnterpriseStore>, RunError> {
    let max_age_ms = configured_max_age_ms()?;
    let opened = leader.sql(&ENTERPRISE).ok_or_else(|| {
        RunError::Agent("nessa enterprise: enterprise SQL store unavailable".into())
    })?;
    Ok(Arc::new(SqlEnterpriseStore::new(
        opened.store,
        max_age_ms,
        clock,
    )))
}

async fn open_signer(
    config: &Environment,
    leader: &Leader,
) -> Result<Arc<AuthoritySigner>, RunError> {
    let opened = leader
        .sql(&SECRETS)
        .ok_or_else(|| RunError::Agent("nessa enterprise: secrets store unavailable".into()))?;
    let auth = config
        .auth_directory
        .clone()
        .ok_or_else(|| RunError::Agent("nessa enterprise: no namespace directory".into()))?;
    let config = config.clone();
    let epoch = leader.epoch();
    let held = leader.key_wraps();
    tokio::task::spawn_blocking(move || {
        let wraps = match held {
            Some(wraps) => wraps,
            None => key_wraps(&config, &auth)?,
        };
        let secrets = SecretStore::new(Arc::new(SqlSealedRows::new(opened.store)), wraps);
        let signer = AuthoritySigner::ensure(secrets, epoch)
            .map_err(|error| failed("authority view signer")(&error))?;
        Ok(Arc::new(signer))
    })
    .await
    .map_err(|error| failed("authority view signer task")(&error))?
}

async fn workload_credentials(
    config: &Environment,
) -> Result<nessa_deployment::application::WorkloadCredentials, RunError> {
    let (directory, peer_name) = if let Some(shared) = config.shared_deployment() {
        (
            shared.identity_directory.clone(),
            shared.deployment.replica_name(),
        )
    } else if let Some(dir) = variable("NESSA_ENTERPRISE_IDENTITY_DIR") {
        (PathBuf::from(dir), "localhost".to_owned())
    } else {
        return Err(RunError::Agent(
            "nessa enterprise: workload identity directory not configured (set NESSA_ENTERPRISE_IDENTITY_DIR or shared deployment)".into(),
        ));
    };
    let identity = FileIdentity::new(directory, peer_name);
    identity
        .credentials()
        .await
        .map_err(|error| failed("workload credentials")(&error))
}

fn parse_public_origin() -> Result<HttpOrigin, RunError> {
    let raw = variable("NESSA_ENTERPRISE_PUBLIC_ORIGIN").ok_or_else(|| {
        RunError::Agent("nessa enterprise: NESSA_ENTERPRISE_PUBLIC_ORIGIN is not set".into())
    })?;
    HttpOrigin::parse(&raw).ok_or_else(|| {
        RunError::Agent(format!(
            "nessa enterprise: NESSA_ENTERPRISE_PUBLIC_ORIGIN is invalid: {raw}"
        ))
    })
}

fn parse_membership_source(raw: &str) -> Result<MembershipSource, RunError> {
    match raw.to_ascii_lowercase().as_str() {
        "token_claim" | "token-claim" | "claim" => Ok(MembershipSource::TokenClaim),
        "roster" => Ok(MembershipSource::Roster),
        "feed" => Ok(MembershipSource::Feed),
        "listing" => Ok(MembershipSource::Listing),
        _ => Err(RunError::Agent(format!(
            "nessa enterprise: unknown membership source '{raw}' (expected claim, roster, feed, or listing)"
        ))),
    }
}

pub(super) async fn execute(command: EnterpriseCommand) -> Result<(), RunError> {
    match command {
        EnterpriseCommand::Help => {
            let _ = std::io::stdout().write_all(ENTERPRISE_HELP.as_bytes());
            Ok(())
        }
        EnterpriseCommand::Serve => serve().await,
        EnterpriseCommand::Found(options) => found(options).await,
        EnterpriseCommand::Invite(options) => invite(options).await,
        EnterpriseCommand::RegisterOrg(options) => register_org(options).await,
        EnterpriseCommand::RotateKey => rotate_key().await,
    }
}

async fn wait_for_stop(leading: Arc<dyn Fn() -> bool + Send + Sync>) {
    let ctrl_c = tokio::signal::ctrl_c();
    tokio::pin!(ctrl_c);
    loop {
        tokio::select! {
            _ = &mut ctrl_c => break,
            () = nessa_timer::clock::sleep(LEASE_POLL_INTERVAL) => {
                if !leading() {
                    break;
                }
            }
        }
    }
}

trait PemFiles {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>>;
}

struct FsPemFiles;

impl PemFiles for FsPemFiles {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

fn load_tls_roots(
    files: &dyn PemFiles,
    client_roots_path: &str,
    next_tls_root_path: Option<&str>,
) -> Result<(Vec<u8>, Option<[u8; 32]>), RunError> {
    let client_roots_pem = files
        .read(client_roots_path)
        .map_err(|error| failed("read NESSA_ENTERPRISE_CLIENT_ROOTS")(&error))?;
    let next_tls_root = match next_tls_root_path {
        Some(path) => {
            let pem = files
                .read(path)
                .map_err(|error| failed("read NESSA_ENTERPRISE_NEXT_TLS_ROOT")(&error))?;
            Some(
                tls::root_spki_sha256(&pem)
                    .map_err(|error| failed("parse NESSA_ENTERPRISE_NEXT_TLS_ROOT")(&error))?,
            )
        }
        None => None,
    };
    Ok((client_roots_pem, next_tls_root))
}

async fn serve() -> Result<(), RunError> {
    let listen = variable("NESSA_ENTERPRISE_LISTEN").ok_or_else(|| {
        RunError::Agent("nessa enterprise serve: NESSA_ENTERPRISE_LISTEN is not set".into())
    })?;
    let public_origin = parse_public_origin()?;
    let client_roots_path = variable("NESSA_ENTERPRISE_CLIENT_ROOTS").ok_or_else(|| {
        RunError::Agent("nessa enterprise serve: NESSA_ENTERPRISE_CLIENT_ROOTS is not set".into())
    })?;
    let next_tls_root_path = variable("NESSA_ENTERPRISE_NEXT_TLS_ROOT");

    let config = Environment::from_system()?;
    let leader = leader::lead(&config).await?;
    let result = async {
        let (client_roots_pem, next_tls_root) = load_tls_roots(
            &FsPemFiles,
            &client_roots_path,
            next_tls_root_path.as_deref(),
        )?;
        let credentials = workload_credentials(&config).await?;
        let (accepting, root_spki) = tls::accepting_with_client_roots(
            &credentials.certificate_chain_pem,
            &credentials.private_key_pem,
            &client_roots_pem,
        )
        .map_err(|error| failed("configure mTLS")(&error))?;
        serve_leading(
            &config,
            &leader,
            &listen,
            public_origin,
            root_spki,
            next_tls_root,
            accepting,
        )
        .await
    }
    .await;
    let _ = leader.release().await;
    result
}

async fn serve_leading(
    config: &Environment,
    leader: &Leader,
    listen: &str,
    public_origin: HttpOrigin,
    root_spki: [u8; 32],
    next_tls_root: Option<[u8; 32]>,
    accepting: tls::Accepting,
) -> Result<(), RunError> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let store = open_enterprise_store(leader, clock.clone())?;
    let signer = Arc::new(open_signer(config, leader).await?);
    let kept = {
        let signer = Arc::clone(&signer);
        tokio::task::spawn_blocking(move || signer.kept_rotations())
            .await
            .map_err(|error| failed("read authority signer rotations")(&error))?
            .map_err(|error| failed("read authority signer rotations")(&error))?
    };
    reconcile_rotation_audit(store.as_ref(), &kept)
        .await
        .map_err(serve_reconcile_error)?;

    let policy = Arc::new(
        CedarEnterprisePolicy::new().map_err(|error| failed("enterprise Cedar policy")(&error))?,
    );
    let ids = Arc::new(RandomIds);
    let authority = Arc::new(Authority::new(store.clone(), policy.clone(), ids.clone()));
    let (finisher, leave_wake) = nessa_enterprise::application::LeaveFinisher::new(
        authority,
        store.clone(),
        ids.clone(),
        clock.clone(),
    );
    let address = AuthorityAddress::new(public_origin.clone(), root_spki);
    let mut calls = AuthorityCalls::new(store.clone(), store.clone(), policy, ids, signer, address)
        .with_leave_wake(leave_wake);
    if let Some(next_root) = next_tls_root {
        calls = calls
            .with_next_tls_root(next_root)
            .map_err(|error| failed("next tls root")(&error))?;
    }
    let fetch = Arc::new(Https::new().map_err(|error| failed("http client")(&error))?);
    #[cfg(feature = "eval")]
    let store_for_eval = store.clone();
    let checker = Arc::new(ServedCallerCheck::for_term(
        public_origin,
        store,
        Arc::new(OidcAdminSessions::new(fetch)),
    ));

    let listener = TcpListener::bind(listen)
        .await
        .map_err(|error| RunError::Agent(format!("{listen}: cannot listen: {error}")))?;
    let leading: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(leader.leading());
    #[cfg(feature = "eval")]
    let eval_boot = variable("NESSA_ENTERPRISE_EVAL_BOOT")
        .unwrap_or_else(|| format!("boot-{}-{}", std::process::id(), clock.unix_milliseconds()));
    let endpoint = Arc::new(ServedEndpoint {
        checker,
        calls: Arc::new(calls),
        clock: clock.clone(),
        leading: leading.clone(),
        #[cfg(feature = "eval")]
        eval_boot: Some(eval_boot.clone()),
    });

    #[cfg(feature = "eval")]
    let eval_server = match variable("NESSA_ENTERPRISE_EVAL_LISTEN") {
        Some(eval_listen) => {
            let eval_listener = TcpListener::bind(&eval_listen).await.map_err(|error| {
                RunError::Agent(format!("{eval_listen}: cannot listen: {error}"))
            })?;
            let max_age_ms = configured_max_age_ms()?;
            Some((eval_listener, store_for_eval, eval_boot, max_age_ms))
        }
        None => None,
    };

    let (_shutdown_tx, shutdown_rx) = oneshot::channel();
    #[cfg(feature = "eval")]
    if let Some((eval_listener, eval_store, boot, max_age_ms)) = eval_server {
        let (_eval_shutdown_tx, eval_shutdown_rx) = oneshot::channel();
        tokio::select! {
            () = serve_on(listener, accepting, endpoint, shutdown_rx) => {}
            () = nessa_enterprise::infrastructure::served::eval_records::serve_eval_on(
                eval_listener,
                eval_store,
                boot,
                max_age_ms,
                eval_shutdown_rx,
            ) => {}
            () = finisher.run() => {}
            () = wait_for_stop(leading) => {}
        }
        return Ok(());
    }

    tokio::select! {
        () = serve_on(listener, accepting, endpoint, shutdown_rx) => {}
        () = finisher.run() => {}
        () = wait_for_stop(leading) => {}
    }
    Ok(())
}

struct InviteContext {
    public_origin: HttpOrigin,
    root_spki: [u8; 32],
    signer: Arc<AuthoritySigner>,
}

async fn prepare_invite_context(
    config: &Environment,
    leader: &Leader,
) -> Result<InviteContext, RunError> {
    let public_origin = parse_public_origin()?;
    let credentials = workload_credentials(config).await?;
    let root_spki = tls::root_spki_sha256(&credentials.certificate_chain_pem)
        .map_err(|error| failed("serving chain root SPKI")(&error))?;
    let signer = open_signer(config, leader).await?;
    Ok(InviteContext {
        public_origin,
        root_spki,
        signer,
    })
}

async fn issue_authority_invite(
    context: InviteContext,
    store: Arc<SqlEnterpriseStore>,
    enterprise: &EnterpriseId,
    organization_name: OrgName,
    ttl_secs: u64,
    clock: Arc<dyn Clock>,
) -> Result<serde_json::Value, RunError> {
    let policy = Arc::new(
        CedarEnterprisePolicy::new().map_err(|error| failed("enterprise Cedar policy")(&error))?,
    );
    let address = AuthorityAddress::new(context.public_origin, context.root_spki);
    let calls = AuthorityCalls::new(
        store.clone(),
        store,
        policy,
        Arc::new(RandomIds),
        Arc::new(context.signer),
        address,
    );
    let now_ms = clock.unix_milliseconds();
    let expires_at_ms = Milliseconds::new(now_ms.saturating_add(ttl_secs.saturating_mul(1_000)))
        .map_err(|error| failed("invite expiry")(&error))?;
    match calls
        .invite_as_authority(enterprise, organization_name, expires_at_ms, now_ms)
        .await
    {
        nessa_enterprise::application::Answer::Invited {
            revision,
            invite,
            token,
        } => {
            let fingerprint = token.fingerprint();
            let encoded = encode_invite_token(&token).map_err(|error| {
                RunError::Agent(format!("nessa enterprise: encode invite token: {error:?}"))
            })?;
            Ok(serde_json::json!({
                "revision": revision.get(),
                "invite": invite.as_str(),
                "token": encoded,
                "fingerprint": fingerprint.as_str(),
                "expiresAtMs": expires_at_ms.get(),
            }))
        }
        other => Err(RunError::Agent(format!(
            "nessa enterprise: invite did not commit: {other:?}"
        ))),
    }
}

async fn register_of_one_in_store(
    store: &dyn EnterpriseStore,
    raw_org: &str,
    raw_key: &str,
    explicit_of_one: Option<&str>,
    identity: &IdentitySource,
) -> Result<(nessa_auth::domain::OrganizationId, EnterpriseId), RunError> {
    use base64::Engine as _;
    let org_id = nessa_auth::domain::OrganizationId::new(raw_org.to_owned())
        .map_err(|error| failed("of-one organization id")(&error))?;
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(raw_key)
        .map_err(|error| failed("of-one key base64url")(&error))?;
    let key_bytes: [u8; nessa_auth::domain::pairing::DeviceKey::LENGTH] = decoded
        .try_into()
        .map_err(|_| RunError::Agent("nessa enterprise: of-one key must be 32 bytes".into()))?;
    let device_key = nessa_auth::domain::pairing::DeviceKey::new(key_bytes);
    let of_one_id = match explicit_of_one {
        Some(raw) => EnterpriseId::new(raw.to_owned())
            .map_err(|error| failed("of-one enterprise id")(&error))?,
        None => EnterpriseId::new(format!("of-one-{}", org_id.as_str()))
            .map_err(|error| failed("of-one enterprise id")(&error))?,
    };
    let of_one_name = EnterpriseName::new(org_id.as_str())
        .map_err(|error| failed("of-one enterprise name")(&error))?;
    let of_one_org_name =
        OrgName::new(org_id.as_str()).map_err(|error| failed("of-one org name")(&error))?;
    let of_one_keys = nessa_enterprise::domain::OrgKeys::new(vec![device_key])
        .map_err(|error| failed("of-one org keys")(&error))?;
    let of_one_record = nessa_enterprise::domain::EnterpriseRecord::of_one(
        nessa_enterprise::domain::EnterpriseOfOne {
            id: of_one_id.clone(),
            name: of_one_name,
            identity: identity.clone(),
            organization: org_id.clone(),
            organization_name: of_one_org_name,
            keys: of_one_keys,
            origin: None,
        },
    );
    match store.found(of_one_record, &Actor::Authority).await {
        StoreAnswer::Committed(_) => Ok((org_id, of_one_id)),
        StoreAnswer::Refused(refusal) => Err(RunError::Agent(format!(
            "nessa enterprise: register of-one {} refused ({})",
            org_id.as_str(),
            refusal.as_str()
        ))),
        other => Err(RunError::Agent(format!(
            "nessa enterprise: register of-one {} failed ({other:?})",
            org_id.as_str()
        ))),
    }
}

async fn found(options: EnterpriseFoundOptions) -> Result<(), RunError> {
    let enterprise_id =
        EnterpriseId::new(options.id).map_err(|error| failed("enterprise id")(&error))?;
    let enterprise_name =
        EnterpriseName::new(options.name).map_err(|error| failed("enterprise name")(&error))?;
    let issuer = Issuer::new(options.issuer).map_err(|error| failed("issuer")(&error))?;
    let client = ClientId::new(options.client).map_err(|error| failed("client")(&error))?;
    let membership = parse_membership_source(&options.membership)?;
    let founder_subject =
        Subject::new(options.founder_subject).map_err(|error| failed("founder subject")(&error))?;
    let founder_name = PersonName::new(founder_subject.as_str())
        .or_else(|_| PersonName::new("Founder"))
        .map_err(|error| failed("founder display name")(&error))?;
    let first_org = options
        .first_organization_name
        .map(|name| OrgName::new(name).map_err(|error| failed("first organization name")(&error)))
        .transpose()?;

    let config = Environment::from_system()?;
    let leader = leader::lead_now(&config).await?;
    let result = async {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let store = open_enterprise_store(&leader, clock.clone())?;
        let invite_context = if first_org.is_some() {
            Some(prepare_invite_context(&config, &leader).await?)
        } else {
            None
        };
        let founder_id = RandomIds.person_id();
        let record = nessa_enterprise::domain::EnterpriseRecord::served(ServedEnterprise {
            id: enterprise_id.clone(),
            name: enterprise_name,
            identity: IdentitySource {
                issuer: issuer.clone(),
                client: client.clone(),
                membership,
            },
            founder: Founder {
                person: founder_id.clone(),
                binding: Binding {
                    issuer,
                    client,
                    subject: founder_subject,
                },
                email: None,
                display_name: founder_name,
            },
        });
        let of_one_identity = record.identity().clone();
        let revision = match store.found(record, &Actor::Authority).await {
            StoreAnswer::Committed(revision) => revision,
            StoreAnswer::Refused(refusal) => {
                return Err(RunError::Agent(format!(
                    "nessa enterprise found: refused ({})",
                    refusal.as_str()
                )));
            }
            other => {
                return Err(RunError::Agent(format!(
                    "nessa enterprise found: failed ({other:?})"
                )));
            }
        };
        let mut seeded_of_ones = Vec::new();
        for (raw_org, raw_key) in &options.of_ones {
            let (org_id, of_one_id) =
                register_of_one_in_store(store.as_ref(), raw_org, raw_key, None, &of_one_identity)
                    .await?;
            seeded_of_ones.push(serde_json::json!({
                "organization": org_id.as_str(),
                "ofOne": of_one_id.as_str(),
            }));
        }
        let invite_json = match (first_org, invite_context) {
            (Some(org_name), Some(context)) => Some(
                issue_authority_invite(
                    context,
                    store,
                    &enterprise_id,
                    org_name,
                    options.invite_ttl_secs.unwrap_or(DEFAULT_INVITE_TTL_SECS),
                    clock,
                )
                .await?,
            ),
            _ => None,
        };
        let mut output = serde_json::json!({
            "enterprise": enterprise_id.as_str(),
            "revision": revision.get(),
            "founder": founder_id.as_str(),
        });
        if let Some(invite) = invite_json {
            output["invite"] = invite;
        }
        if !seeded_of_ones.is_empty() {
            output["ofOnes"] = serde_json::Value::Array(seeded_of_ones);
        }
        let line = format!("{output}\n");
        let _ = std::io::stdout().write_all(line.as_bytes());
        Ok(())
    }
    .await;
    let _ = leader.release().await;
    result
}

async fn invite(options: EnterpriseInviteOptions) -> Result<(), RunError> {
    let enterprise_id =
        EnterpriseId::new(options.enterprise).map_err(|error| failed("enterprise id")(&error))?;
    let org_name = OrgName::new(options.organization_name)
        .map_err(|error| failed("organization name")(&error))?;
    let config = Environment::from_system()?;
    let leader = leader::lead_now(&config).await?;
    let result = async {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let store = open_enterprise_store(&leader, clock.clone())?;
        let context = prepare_invite_context(&config, &leader).await?;
        let output = issue_authority_invite(
            context,
            store,
            &enterprise_id,
            org_name,
            options.ttl_secs.unwrap_or(DEFAULT_INVITE_TTL_SECS),
            clock,
        )
        .await?;
        let line = format!("{output}\n");
        let _ = std::io::stdout().write_all(line.as_bytes());
        Ok(())
    }
    .await;
    let _ = leader.release().await;
    result
}

async fn register_org(options: EnterpriseRegisterOrgOptions) -> Result<(), RunError> {
    let enterprise_id =
        EnterpriseId::new(options.enterprise).map_err(|error| failed("enterprise id")(&error))?;
    let config = Environment::from_system()?;
    let leader = leader::lead_now(&config).await?;
    let result = async {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let store = open_enterprise_store(&leader, clock)?;
        let record = store
            .read(&enterprise_id)
            .await
            .map_err(|_| {
                RunError::Agent(
                    "nessa enterprise register-org: enterprise store unavailable".into(),
                )
            })?
            .ok_or_else(|| {
                RunError::Agent(format!(
                    "nessa enterprise register-org: enterprise '{}' not found",
                    enterprise_id.as_str()
                ))
            })?;
        let (org_id, of_one_id) = register_of_one_in_store(
            store.as_ref(),
            &options.organization,
            &options.key,
            options.of_one.as_deref(),
            record.identity(),
        )
        .await?;
        let output = serde_json::json!({
            "organization": org_id.as_str(),
            "ofOne": of_one_id.as_str(),
        });
        let line = format!("{output}\n");
        let _ = std::io::stdout().write_all(line.as_bytes());
        Ok(())
    }
    .await;
    let _ = leader.release().await;
    result
}

fn serve_reconcile_error(error: RotationAuditError) -> RunError {
    match error {
        RotationAuditError::AuditUnavailable => {
            RunError::Agent("nessa enterprise serve: authority audit store is unavailable".into())
        }
        RotationAuditError::Deposed => RunError::Agent(
            "nessa enterprise serve: lost leadership before reconciling audit".into(),
        ),
        RotationAuditError::ImpossibleAudit(err) => RunError::Agent(format!(
            "nessa enterprise serve: impossible authority audit history: {}",
            err.0
        )),
        RotationAuditError::SignerUnavailable => {
            RunError::Agent("nessa enterprise serve: authority signer is unavailable".into())
        }
    }
}

fn rotation_audit_error(error: RotationAuditError) -> RunError {
    match error {
        RotationAuditError::AuditUnavailable => RunError::Agent(
            "nessa enterprise rotate-key: authority audit store is unavailable".into(),
        ),
        RotationAuditError::Deposed => RunError::Agent(
            "nessa enterprise rotate-key: another replica leads this deployment; stop all replicas before rotating keys"
                .into(),
        ),
        RotationAuditError::ImpossibleAudit(err) => RunError::Agent(format!(
            "nessa enterprise rotate-key: impossible authority audit history: {}",
            err.0
        )),
        RotationAuditError::SignerUnavailable => {
            RunError::Agent("nessa enterprise rotate-key: authority signer is unavailable".into())
        }
    }
}

fn resolve_operator(login: Option<String>) -> Result<Operator, RunError> {
    let initiator = login
        .as_deref()
        .and_then(Initiator::operator)
        .ok_or_else(|| {
            RunError::Agent(
                "nessa enterprise rotate-key: no operator login available; refusing to rotate"
                    .into(),
            )
        })?;
    Ok(operator_of(&initiator))
}

async fn rotate_key() -> Result<(), RunError> {
    let config = Environment::from_system()?;
    let output = rotate_key_for_config(&config, super::account_name::login()).await?;
    let line = format!("{output}\n");
    let _ = std::io::stdout().write_all(line.as_bytes());
    Ok(())
}

async fn rotate_key_for_config(
    config: &Environment,
    login: Option<String>,
) -> Result<serde_json::Value, RunError> {
    let operator = resolve_operator(login)?;
    let leader = leader::lead_now(config).await.map_err(|error| match error {
        RunError::NamespaceInUse(lock) => RunError::Agent(format!(
            "nessa enterprise rotate-key: another replica leads this deployment; stop all serve replicas before rotating keys ({})",
            lock.display()
        )),
        other => other,
    })?;
    let result = async {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let store = open_enterprise_store(&leader, clock)?;
        let signer = Arc::new(open_signer(config, &leader).await?);
        let rotator = signer.rotator(leader.epoch());
        let outcome = rotate_key_audited(store.as_ref(), operator.clone(), &rotator)
            .await
            .map_err(rotation_audit_error)?;
        let output = match outcome {
            RotationOutcome::Rotated {
                asked,
                settled,
                evidence,
            } => {
                use base64::Engine as _;
                let encode =
                    |bytes: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
                serde_json::json!({
                    "status": "rotated",
                    "asked": asked.get(),
                    "settled": settled.get(),
                    "epoch": evidence.epoch.get(),
                    "from": encode(evidence.rotation.from.bytes()),
                    "to": encode(evidence.rotation.to.bytes()),
                    "before": evidence.before,
                    "after": evidence.after,
                    "initiator": operator.as_str(),
                })
            }
            RotationOutcome::Moved { asked, settled } => serde_json::json!({
                "status": "moved",
                "asked": asked.get(),
                "settled": settled.get(),
                "initiator": operator.as_str(),
            }),
        };
        Ok(output)
    }
    .await;
    let _ = leader.release().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct FakePemFiles(BTreeMap<String, Vec<u8>>);

    impl PemFiles for FakePemFiles {
        fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
            self.0.get(path).cloned().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, format!("missing {path}"))
            })
        }
    }

    #[test]
    fn load_tls_roots_refuses_missing_client_roots_file() {
        let files = FakePemFiles(BTreeMap::new());
        let err = load_tls_roots(&files, "/missing/roots.pem", None).unwrap_err();
        assert!(err.to_string().contains("NESSA_ENTERPRISE_CLIENT_ROOTS"));
    }

    #[test]
    fn load_tls_roots_refuses_missing_next_tls_root_file() {
        let mut map = BTreeMap::new();
        map.insert("/roots.pem".to_owned(), b"client-roots".to_vec());
        let files = FakePemFiles(map);
        let err = load_tls_roots(&files, "/roots.pem", Some("/missing/next.pem")).unwrap_err();
        assert!(err.to_string().contains("NESSA_ENTERPRISE_NEXT_TLS_ROOT"));
    }

    #[test]
    fn load_tls_roots_refuses_malformed_next_tls_root_pem() {
        let mut map = BTreeMap::new();
        map.insert("/roots.pem".to_owned(), b"client-roots".to_vec());
        map.insert("/next.pem".to_owned(), b"not-a-valid-pem".to_vec());
        let files = FakePemFiles(map);
        let err = load_tls_roots(&files, "/roots.pem", Some("/next.pem")).unwrap_err();
        assert!(err.to_string().contains("NESSA_ENTERPRISE_NEXT_TLS_ROOT"));
    }

    fn test_config(dir: &std::path::Path) -> Environment {
        let env = nessa_gateway::env::MockEnv::new().set("NESSA_DATA_DIR", dir.to_string_lossy());
        Environment::load(&env).unwrap()
    }

    #[tokio::test]
    async fn spec_entorg_026_no_login_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let config = test_config(dir.path());
        let err = rotate_key_for_config(&config, None).await.unwrap_err();
        assert!(err.to_string().contains("no operator login"));
        let err_blank = rotate_key_for_config(&config, Some("   ".to_owned()))
            .await
            .unwrap_err();
        assert!(err_blank.to_string().contains("no operator login"));
    }

    #[tokio::test]
    async fn spec_entorg_026_replica_running_refused() {
        let dir = tempfile::TempDir::new().unwrap();
        let config = test_config(dir.path());
        let held = leader::lead(&config).await.unwrap();
        let err = rotate_key_for_config(&config, Some("alice".to_owned()))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("another replica leads"));
        let _ = held.release().await;
    }

    #[tokio::test]
    async fn rotate_key_emits_json_and_releases_lease() {
        let dir = tempfile::TempDir::new().unwrap();
        let config = test_config(dir.path());
        let output = rotate_key_for_config(&config, Some("alice".to_owned()))
            .await
            .unwrap();
        assert_eq!(output["status"], "rotated");
        assert_eq!(output["asked"], 1);
        assert_eq!(output["settled"], 2);
        assert_eq!(output["initiator"], "operator:alice");
        assert_ne!(output["from"], output["to"]);
        assert!(output["after"].as_u64().unwrap() > output["before"].as_u64().unwrap());

        let mut next = None;
        for _ in 0..20 {
            match leader::lead_now(&config).await {
                Ok(acquired) => {
                    next = Some(acquired);
                    break;
                }
                Err(_) => nessa_timer::clock::sleep(Duration::from_millis(10)).await,
            }
        }
        let next = next.expect("lease should be released after rotate-key");
        let store = open_enterprise_store(&next, Arc::new(SystemClock)).unwrap();
        let history = nessa_enterprise::application::AuthorityAudit::read(store.as_ref())
            .await
            .unwrap();
        assert_eq!(history.entries().len(), 2);
        let _ = next.release().await;
    }

    #[tokio::test]
    async fn register_of_one_creates_holder_and_rejects_duplicate() {
        use base64::Engine as _;
        let store = nessa_enterprise::infrastructure::memory::MemoryAuthority::new(
            DEFAULT_MAX_AGE_MS,
            Arc::new(SystemClock),
        );
        let identity = IdentitySource {
            issuer: Issuer::new("https://idp.example").unwrap(),
            client: ClientId::new("client-1").unwrap(),
            membership: MembershipSource::Roster,
        };
        let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]);
        let (org_id, of_one_id) =
            register_of_one_in_store(&store, "org-alpha", &key, None, &identity)
                .await
                .unwrap();
        assert_eq!(org_id.as_str(), "org-alpha");
        assert_eq!(of_one_id.as_str(), "of-one-org-alpha");
        assert_eq!(
            store.holder_of(&org_id).await.unwrap(),
            Some(of_one_id.clone())
        );

        let dup = register_of_one_in_store(&store, "org-alpha", &key, None, &identity).await;
        assert!(dup.is_err());

        let (org_beta, custom_id) =
            register_of_one_in_store(&store, "org-beta", &key, Some("solo-custom"), &identity)
                .await
                .unwrap();
        assert_eq!(custom_id.as_str(), "solo-custom");
        assert_eq!(store.holder_of(&org_beta).await.unwrap(), Some(custom_id));
    }
}
