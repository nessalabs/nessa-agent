use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{pairing::DeviceKey, OrganizationId};
use nessa_enterprise::application::{AuthorityCalls, EnterpriseStore, StoreAnswer};
use nessa_enterprise::domain::{
    Actor, EnterpriseRecord, MembershipSource, PinnedKeys, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use nessa_gateway::enterprise::application::{
    of_one_start, EnterpriseLink, LinkPorts, OfOneSettings, SignInSource, ViewCache,
};
use nessa_gateway::enterprise::infrastructure::{InProcessApply, InProcessFeed, RandomIds};
use nessa_gateway::enterprise::publication::OwnFacts;
use nessa_gateway::env::{HostedIdentity, HostedMembership};
use std::sync::Arc;

pub(super) struct OfOne<'a> {
    pub organization: &'a OrganizationId,
    pub organization_name: Option<&'a str>,
    pub key: DeviceKey,
    pub hosted: Option<&'a HostedIdentity>,
    pub gateway: &'a str,
    pub clock: Arc<dyn Clock>,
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

pub(super) async fn of_one(start: OfOne<'_>) -> Option<Arc<EnterpriseLink>> {
    let settings = OfOneSettings {
        organization: start.organization,
        organization_name: start.organization_name,
        key: start.key,
        sign_in: start.hosted.map(sign_in),
        gateway: start.gateway,
    };
    let (record, own) = match of_one_start(&settings) {
        Ok(start) => {
            let own = OwnFacts {
                keys: start.keys.clone(),
                origin: start.origin.clone(),
                local_issuer: settings
                    .sign_in
                    .is_none()
                    .then(|| start.identity.issuer.clone()),
            };
            (EnterpriseRecord::of_one(start), own)
        }
        Err(error) => {
            tracing::warn!(%error, "no enterprise of one: its settings do not make one");
            return None;
        }
    };
    let enterprise = record.id().clone();
    let authority = Arc::new(MemoryAuthority::new(
        DEFAULT_MAX_AGE_MS,
        start.clock.clone(),
    ));
    match authority.found(record, &Actor::Authority).await {
        StoreAnswer::Committed(_) => {}
        StoreAnswer::Refused(refusal) => {
            tracing::warn!(
                refusal = refusal.as_str(),
                "no enterprise of one: founding refused"
            );
            return None;
        }
        other => {
            tracing::warn!(answer = ?other, "no enterprise of one: founding did not commit");
            return None;
        }
    }
    let signer = match AuthoritySigner::ephemeral(start.organization.as_str()) {
        Ok(signer) => signer,
        Err(error) => {
            tracing::warn!(%error, "no enterprise of one: its view signer did not start");
            return None;
        }
    };
    let authority_key = match signer.key() {
        Ok(key) => key,
        Err(error) => {
            tracing::warn!(%error, "no enterprise of one: its view signer has no key");
            return None;
        }
    };
    let policy = match CedarEnterprisePolicy::new() {
        Ok(policy) => policy,
        Err(error) => {
            tracing::warn!(%error, "no enterprise of one: its policy did not load");
            return None;
        }
    };
    let calls = Arc::new(AuthorityCalls::in_process(
        authority.clone(),
        authority,
        Arc::new(policy),
        Arc::new(RandomIds),
        Arc::new(Arc::new(signer)),
    ));
    let apply = Arc::new(InProcessApply::new(calls.clone(), start.clock.clone()));
    let feed = Arc::new(InProcessFeed::new(calls, start.clock.clone()));
    let cache = Arc::new(ViewCache::new(
        PinnedKeys::new(enterprise, start.organization.clone(), [authority_key]),
        Arc::new(Ed25519ViewCheck),
    ));
    let link = Arc::new(EnterpriseLink::new(
        start.organization.clone(),
        LinkPorts { feed, apply },
        cache,
        own,
    ));
    link.refresh().await;
    Some(link)
}

#[allow(dead_code)]
pub(super) struct Served {
    pub organization: OrganizationId,
    pub token: nessa_enterprise::domain::InviteToken,
    pub identity: Arc<dyn nessa_deployment::application::WorkloadIdentity>,
    pub signer: Arc<dyn nessa_auth::adapters::org_statement::StatementSigner>,
    pub clock: Arc<dyn Clock>,
    pub own: OwnFacts,
}

#[allow(dead_code)]
pub(super) async fn served(start: Served) -> Arc<EnterpriseLink> {
    let cache = Arc::new(ViewCache::new(
        start.token.pins(start.organization.clone()),
        Arc::new(Ed25519ViewCheck),
    ));
    let initial_root = *start.token.authority.tls_root_sha256();
    let pin_cache = cache.clone();
    let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::dynamic(move || {
        pin_cache
            .held()
            .map(|view| view.authority_tls_roots().clone())
            .unwrap_or_else(|| nessa_enterprise::domain::AuthorityTlsRoots::single(initial_root))
    });
    let client = Arc::new(
        nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
            start.token.authority.clone(),
            pins,
            start.identity,
            start.signer,
            start.organization.clone(),
            start.clock,
        ),
    );
    let link = Arc::new(EnterpriseLink::new(
        start.organization,
        LinkPorts {
            feed: client.clone(),
            apply: client,
        },
        cache,
        start.own,
    ));
    link.refresh().await;
    link
}
