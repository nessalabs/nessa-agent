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
use nessa_gateway::enterprise::infrastructure::{
    InProcessAdmin, InProcessApply, InProcessFeed, RandomIds,
};
use nessa_gateway::enterprise::publication::OwnFacts;
use nessa_gateway::env::{HostedIdentity, HostedMembership};
use std::sync::Arc;

pub(super) struct OfOneLink {
    pub link: Arc<EnterpriseLink>,
    pub admin_relay: Arc<dyn nessa_enterprise::application::AuthorityAdmin>,
}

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

pub(super) async fn of_one(start: OfOne<'_>) -> Option<OfOneLink> {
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
    let feed = Arc::new(InProcessFeed::new(calls.clone(), start.clock.clone()));
    let admin_relay = Arc::new(InProcessAdmin::new(
        calls,
        start.organization.clone(),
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
    Some(OfOneLink { link, admin_relay })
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
    pub identity: Arc<dyn nessa_deployment::application::WorkloadIdentity>,
    pub signer: Arc<dyn nessa_auth::adapters::org_statement::StatementSigner>,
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
    identity: Arc<dyn nessa_deployment::application::WorkloadIdentity>,
    signer: Arc<dyn nessa_auth::adapters::org_statement::StatementSigner>,
    clock: Arc<dyn Clock>,
}

pub(super) fn served_connector(
    organization: OrganizationId,
    hosted: Option<&HostedIdentity>,
    identity: Arc<dyn nessa_deployment::application::WorkloadIdentity>,
    signer: Arc<dyn nessa_auth::adapters::org_statement::StatementSigner>,
    clock: Arc<dyn Clock>,
) -> Option<Arc<dyn nessa_gateway::enterprise::application::AuthorityConnector>> {
    if hosted.is_some() {
        return None;
    }
    Some(Arc::new(ServedAuthorityConnector {
        organization,
        identity,
        signer,
        clock,
    }))
}

impl nessa_gateway::enterprise::application::AuthorityConnector for ServedAuthorityConnector {
    fn connect(
        &self,
        enterprise: nessa_enterprise::domain::EnterpriseId,
        address: nessa_enterprise::domain::AuthorityAddress,
        cache: Arc<ViewCache>,
    ) -> nessa_gateway::enterprise::application::ConnectedAuthority {
        let initial_root = *address.tls_root_sha256();
        let pins = nessa_enterprise::infrastructure::served::tls::TlsRootPins::dynamic(move || {
            cache.tls_roots_for(&enterprise, initial_root)
        });
        let client = Arc::new(
            nessa_enterprise::infrastructure::served::client::ServedAuthority::new(
                address,
                pins,
                self.identity.clone(),
                self.signer.clone(),
                self.organization.clone(),
                self.clock.clone(),
            ),
        );
        nessa_gateway::enterprise::application::ConnectedAuthority {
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
    use nessa_auth::adapters::org_statement::{SignerError, StatementSigner};
    use nessa_auth::domain::org_statement::StatementKind;
    use nessa_auth::domain::pairing::DeviceKey;
    use nessa_deployment::application::{
        IdentityUnavailable, WorkloadCredentials, WorkloadIdentity,
    };
    use nessa_enterprise::domain::{
        AuthorityAddress, EnterpriseId, EnterpriseName, InviteId, InviteToken, Milliseconds,
        OrgKeys, OrgName,
    };
    use nessa_types::http_origin::HttpOrigin;

    struct DummyIdentity;

    #[async_trait::async_trait]
    impl WorkloadIdentity for DummyIdentity {
        async fn credentials(&self) -> Result<WorkloadCredentials, IdentityUnavailable> {
            Err(IdentityUnavailable("unused".to_owned()))
        }
    }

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
        let env = nessa_gateway::env::Environment::load(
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
            identity: Arc::new(DummyIdentity),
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
        assert!(served_connector(
            OrganizationId::new("org-a").unwrap(),
            Some(hosted),
            Arc::new(DummyIdentity),
            signer.clone(),
            Arc::new(FixedClock),
        )
        .is_none());
        assert!(served_connector(
            OrganizationId::new("org-a").unwrap(),
            None,
            Arc::new(DummyIdentity),
            signer,
            Arc::new(FixedClock),
        )
        .is_some());
    }
}
