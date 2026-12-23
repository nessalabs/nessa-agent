use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_auth::application::org_publication::OrganizationRegistry;
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{CredentialId, PrincipalId};
use nessa_conversation::application::{ConversationCaller, ConversationService};
use nessa_device_pairing::tunnel::application::{DeviceTunnelSecrets, SecretRevocation};
use nessa_gateway::browser_session::application::{LoginCodeRefusal, LoginCodes};
use nessa_gateway::browser_session::domain::value_objects::LoginGrant;
use nessa_gateway::browser_session::entrypoint::new_login_code;
use nessa_gateway::guest_bridge::application::{DialRefusal, GuestBridges};
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::visitor::VisitorRuntime;
use nessa_gateway::product::{bridge_path, wire_summary, ProductRouteState, ServiceLinks};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_people::{
    AttestArea, BrowserLoginCodes, CredentialsArea, EnterpriseArea, EnterpriseOffers, FoldersArea,
    GatewayProver, GroupsArea, GuestVisits, LinkingArea, MintedCode, NotMinted, NotShared,
    OrgAttest, OrgLinkKeeper, OrgPolicyArea, OwnersArea, PeopleArea, Roster, RuleFollower,
    SharedChats, SharingArea, StillKept, ThisGateway, TunnelSecrets, VisitRefusal, WhoReaches,
    Withdrawn,
};
use nessa_protocol::product::generated::ShareChatsResult;

pub(super) fn people(
    product: &ProductRouteState,
    owned_work: OwnerWorkStores,
    roster: Option<Roster>,
    registry: Arc<dyn OrganizationRegistry>,
    attest: Option<OrgAttest>,
    prover: Option<Arc<dyn GatewayProver>>,
    offers: Option<Arc<EnterpriseOffers>>,
) -> Option<Routes> {
    let groups = product.accounts.groups.clone()?;
    let people = product.accounts.people.clone()?;
    let owners = OwnersArea {
        groups: groups.clone(),
    };
    let groups = GroupsArea {
        groups,
        owned_work,
        people: people.clone(),
        clock: product.clock.clone(),
        reaches: Arc::new(LiveDocuments(product.live_docs.clone())),
    };
    let people = PeopleArea {
        names: people,
        roster,
        clock: product.clock.clone(),
    };
    let enterprise = EnterpriseArea {
        linked: product.accounts.enterprise.clone(),
        access: product.access.clone(),
        clock: product.clock.clone(),
    };
    let org_policy = OrgPolicyArea {
        registry,
        linked: product.accounts.enterprise.clone(),
        follower: Arc::new(Visitors(product.accounts.visitor.clone())),
        clock: product.clock.clone(),
    };
    let attest = attest.map(|attest| AttestArea {
        attest,
        clock: product.clock.clone(),
    });
    let service = product.conversation.service.clone();
    let guests = product.accounts.guests.as_ref();
    let linking =
        LinkingArea {
            links: service
                .clone()
                .map(|service| service as Arc<dyn OrgLinkKeeper>),
            this_gateway: guests.zip(prover).map(|(guests, prover)| ThisGateway {
                key: guests.this_gateway,
                prover,
                guests: guests.roster.clone(),
            }),
            visits: product.accounts.bridges.clone().zip(service.clone()).map(
                |(bridges, service)| Arc::new(Bridges { bridges, service }) as Arc<dyn GuestVisits>,
            ),
            clock: product.clock.clone(),
        };
    let sharing = SharingArea {
        shares: service
            .clone()
            .map(|service| service as Arc<dyn WorkShares>),
        chats: service
            .clone()
            .map(|service| Arc::new(ProjectChats(service)) as Arc<dyn SharedChats>),
        groups: groups.groups.clone(),
        admission: product.accounts.group_admission.clone(),
        offers,
        clock: product.clock.clone(),
    };
    let read = product.reads.passive_read.as_ref();
    let folders = FoldersArea {
        grants: service.map(|service| service as Arc<dyn FolderGrants>),
        devices: read.map(|(devices, _, _)| devices.clone()),
    };
    let own = groups.routes().join(owners.routes()).join(people.routes());
    let own = own.join(enterprise.routes()).join(org_policy.routes());
    let own = own.join(linking.routes());
    let own = own.join(credentials(product));
    let own = own.join(sharing.routes());
    let own = own.join(folders.routes());
    Some(own.join(attest.map_or_else(Routes::new, AttestArea::routes)))
}

pub(super) fn credentials(product: &ProductRouteState) -> Routes {
    let area = CredentialsArea {
        admin: product.accounts.admin.clone(),
        windows: product.accounts.windows.clone(),
        access: product.access.clone(),
        audience: product.audience().clone(),
        login_codes: Arc::new(LoginPageCodes(product.browser.login_codes.clone())),
        tunnel_secrets: product
            .linking
            .tunnel_secrets
            .clone()
            .map(|secrets| Arc::new(PairedSecrets(secrets)) as Arc<dyn TunnelSecrets>),
        linked: product.accounts.enterprise.clone(),
        clock: product.clock.clone(),
    };
    area.routes()
}

pub(super) fn offers(product: &ProductRouteState) -> Option<Arc<EnterpriseOffers>> {
    let linked = product.accounts.enterprise.clone()?;
    let visitors = product.accounts.visitor.as_ref()?;
    let (ledger, policy) = (visitors.offers.clone(), visitors.policy.clone());
    Some(Arc::new(EnterpriseOffers::new(linked, ledger, policy)))
}

struct ProjectChats(Arc<ConversationService>);

#[async_trait]
impl SharedChats for ProjectChats {
    async fn in_project(
        &self,
        caller: &Caller,
        project: &str,
    ) -> Result<ShareChatsResult, NotShared> {
        let by = ConversationCaller::signed_in(caller.session(), caller.frame().to_owned());
        let read = self.0.shared_chats(&by, project).await?;
        Ok(ShareChatsResult {
            chats: read.chats.into_iter().map(wire_summary).collect(),
            complete: read.complete,
        })
    }
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}

struct Visitors(Option<Arc<VisitorRuntime>>);

impl RuleFollower for Visitors {
    fn rule_changed(&self) {
        if let Some(visitors) = &self.0 {
            visitors.roster.wake_sweep();
        }
    }
}

struct Bridges {
    bridges: Arc<GuestBridges>,
    service: Arc<ConversationService>,
}

#[async_trait]
impl GuestVisits for Bridges {
    async fn key(&self, caller: &PrincipalId) -> Result<DeviceKey, VisitRefusal> {
        let links = ServiceLinks(&self.service);
        self.bridges.key(&links, caller).await.map_err(refused)
    }

    async fn dial(
        &self,
        caller: &PrincipalId,
        gateway: DeviceKey,
        statement: String,
    ) -> Result<String, VisitRefusal> {
        let links = ServiceLinks(&self.service);
        let dialed = self.bridges.dial(&links, caller, gateway, statement).await;
        dialed.map_err(refused)?;
        Ok(bridge_path(&gateway))
    }

    async fn hang_up(&self, caller: &PrincipalId, gateway: &DeviceKey) -> Result<(), VisitRefusal> {
        let links = ServiceLinks(&self.service);
        let hung_up = self.bridges.hang_up(&links, gateway, caller).await;
        hung_up.map_err(refused)
    }

    async fn link_may_have_changed(&self) {
        self.bridges.follow_link(&ServiceLinks(&self.service)).await;
    }
}

fn refused(refusal: DialRefusal) -> VisitRefusal {
    match refusal {
        DialRefusal::NotLinked => VisitRefusal::NotLinked,
        DialRefusal::NotTheLinker => VisitRefusal::NotTheLinker,
        DialRefusal::Capacity => VisitRefusal::Capacity,
        DialRefusal::NotDialed | DialRefusal::Unavailable => VisitRefusal::Unavailable,
        DialRefusal::Statement(refusal) => VisitRefusal::Statement(refusal),
    }
}

struct LoginPageCodes(Arc<LoginCodes>);

#[async_trait]
impl BrowserLoginCodes for LoginPageCodes {
    fn mint(&self, credential: &str, by: &CredentialId, now: u64) -> Result<MintedCode, NotMinted> {
        let code = new_login_code().map_err(|_| NotMinted::Unavailable)?;
        let grant = LoginGrant {
            credential_id: credential.to_owned(),
            minter_credential_id: by.as_str().to_owned(),
        };
        let minted = self.0.mint(&code, now, grant);
        let expires_at = minted.map_err(|LoginCodeRefusal::TooMany| NotMinted::TooMany)?;
        Ok(MintedCode {
            code: code.as_str().to_owned(),
            expires_at,
        })
    }

    async fn withdraw(&self, credential: &CredentialId, by: &CredentialId) -> Withdrawn<'_> {
        let withdrawal = self.0.withdraw(credential.as_str(), by.as_str()).await;
        Withdrawn {
            withdrew: withdrawal.withdrew,
            no_claim_until_dropped: Box::new(withdrawal),
        }
    }
}

struct PairedSecrets(Arc<dyn DeviceTunnelSecrets>);

impl TunnelSecrets for PairedSecrets {
    fn revoke(&self, credential: &CredentialId, by: &str) -> Result<(), StillKept> {
        let cause = SecretRevocation::CredentialRevoked;
        let revoked = self.0.revoke(credential.as_str(), cause, by);
        revoked.map_err(|error| {
            tracing::warn!(?error, "the device tunnel secret was not revoked");
            StillKept
        })
    }
}
