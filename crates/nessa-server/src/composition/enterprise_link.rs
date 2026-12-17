use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{pairing::DeviceKey, OrganizationId};
use nessa_enterprise::application::{Authority, EnterpriseStore, StoreAnswer};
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
    let authority = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS));
    match authority
        .found(record, &Actor::Authority, start.clock.unix_milliseconds())
        .await
    {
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
    let apply = Arc::new(InProcessApply::new(
        Authority::new(authority.clone(), Arc::new(policy), Arc::new(RandomIds)),
        authority.clone(),
        start.clock.clone(),
    ));
    let feed = Arc::new(InProcessFeed::new(
        authority,
        Arc::new(Arc::new(signer)),
        start.clock.clone(),
    ));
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
