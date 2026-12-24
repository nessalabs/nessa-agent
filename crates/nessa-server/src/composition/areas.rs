use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_auth::application::org_link::{OrgLink, OrgLinks};
use nessa_auth::application::org_publication::OrganizationRegistry;
use nessa_auth::application::ports::{AccessError, Clock, PortFuture};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{CredentialId, PrincipalId};
use nessa_browser_sessions::application::{LoginCodeRefusal, LoginCodes};
use nessa_browser_sessions::domain::value_objects::LoginGrant;
use nessa_contract_people::shapes::SharesListSessionsResult;
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, GrantedShare, ReviewBoard,
};
use nessa_device_pairing::tunnel::application::{DeviceTunnelSecrets, SecretRevocation};
use nessa_gateway::browser_session::entrypoint::new_login_code;
use nessa_gateway::guest_bridge::application::{DialRefusal, GuestBridges};
use nessa_gateway::product::visitor::VisitorRuntime;
use nessa_gateway::product::{bridge_path, wire_summary, ProductRouteState, ServiceLinks};
use nessa_gateway::webhooks::application::{AdmitDelivery, ShareWebhookConversation};
use nessa_gateway::webhooks::infrastructure::WebhookRuntime;
use nessa_gateway_cloud::live_docs::DocHub;
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_people::{
    AttestArea, BrowserLoginCodes, ChatGrant, ChatGrants, ChatGrantsArea, ChatRevoke,
    ConnectorSignIns, CredentialsArea, EnterpriseArea, EnterpriseOffers, FolderGrants, FoldersArea,
    GatewayProver, GroupsArea, GuestSessionArea, GuestSessions, GuestVisits, LinkingArea,
    MintedCode, NotMinted, NotShared, OfferedModels, OrgAttest, OrgLinkKeeper, OrgPolicyArea,
    OrganizationApp, OwnerTransfers, OwnersArea, PeopleArea, Roster, RuleFollower, SharedChats,
    SharingArea, SignerSeal, StillKept, TeamArea, TeamGithub, TeamRegistry, ThisGateway,
    TransferArea, TunnelSecrets, VisitRefusal, Voucher, VouchingArea, WebhookGrants, WhoReaches,
    Withdrawn, WorkShares,
};
use nessa_types::agents::AgentId;

pub(super) struct GroupWork {
    pub owned: OwnerWorkStores,
    pub documents: Option<DocHub>,
}

pub(super) fn people(
    product: &ProductRouteState,
    group_work: GroupWork,
    roster: Option<Roster>,
    registry: Arc<dyn OrganizationRegistry>,
    attest: Option<OrgAttest>,
    prover: Option<Arc<dyn GatewayProver>>,
    offers: Arc<EnterpriseOffers>,
) -> Option<Routes> {
    let groups = product.accounts.groups.clone()?;
    let people = product.accounts.people.clone()?;
    let owners = OwnersArea {
        groups: groups.clone(),
    };
    let groups = GroupsArea {
        groups,
        owned_work: group_work.owned,
        people: people.clone(),
        clock: product.clock.clone(),
        reaches: Arc::new(LiveDocuments(group_work.documents)),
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
        offers: Some(offers),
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
    let own = own.join(transfers(product)).join(visits(product));
    let own = own.join(credentials(product));
    let own = own.join(chat_grants(product));
    let own = own.join(sharing.routes());
    let own = own.join(folders.routes());
    Some(own.join(attest.map_or_else(Routes::new, AttestArea::routes)))
}

pub(super) fn chat_grants(product: &ProductRouteState) -> Routes {
    let read = product.reads.passive_read.as_ref();
    let policy = product.reads.conversation_access.as_ref();
    let grants = read
        .zip(policy)
        .map(|((devices, conversations, grants), policy)| {
            Arc::new(ChatGrants {
                conversations: conversations.clone(),
                devices: devices.clone(),
                grants: grants.clone(),
                access: product.access.clone(),
                gateway: product.gateway.clone(),
                policy: policy.clone(),
                inventory: product.conversation.fence_capture.clone(),
            })
        });
    let webhooks = product.accounts.webhooks.clone();
    let webhooks = webhooks.map(|runtime| {
        Arc::new(RegisteredWebhooks {
            runtime,
            clock: product.clock.clone(),
        }) as Arc<dyn WebhookGrants>
    });
    let rules = product.conversation.permission_rules.clone();
    let area = ChatGrantsArea {
        grants,
        webhooks,
        reviews: rules.map(|rules| rules as Arc<dyn ReviewBoard>),
        clock: product.clock.clone(),
    };
    area.routes()
}

pub(super) fn team(product: &ProductRouteState) -> Routes {
    let registry = product.conversation.service.clone();
    let sign_ins = product.mcp.team.clone();
    let github = product.mcp.github_app.clone();
    let github = github.zip(product.mcp.github_tokens.clone());
    let area = TeamArea {
        registry: registry.map(|service| service as Arc<dyn TeamRegistry>),
        access: product.access.clone(),
        admission: product.accounts.group_admission.clone(),
        models: Arc::new(ListedModels(product.clone())),
        sign_ins: sign_ins.map(|team| team as Arc<dyn ConnectorSignIns>),
        github: github.map(|(registrations, tokens)| {
            Arc::new(OrganizationApp {
                registrations,
                tokens,
            }) as Arc<dyn TeamGithub>
        }),
        clock: product.clock.clone(),
    };
    area.routes()
}

struct ListedModels(ProductRouteState);

impl OfferedModels for ListedModels {
    fn offers(&self, agent: AgentId, model: &str) -> Option<bool> {
        let listed = self.0.agents.listed().ok()?;
        let mut offered = listed.items.iter();
        Some(offered.any(|option| {
            let mut models = option.models.iter();
            option.agent == agent.name() && models.any(|listed| listed.model_id == model)
        }))
    }
}

fn transfers(product: &ProductRouteState) -> Routes {
    let service = product.conversation.service.clone();
    let area = TransferArea {
        transfers: service.map(|service| service as Arc<dyn OwnerTransfers>),
        admission: product.accounts.group_admission.clone(),
    };
    area.routes()
}

fn visits(product: &ProductRouteState) -> Routes {
    let accounts = &product.accounts;
    let journal = accounts.sessions.as_ref();
    let service = product.conversation.service.as_ref();
    let guests = accounts.guests.as_ref().zip(journal).zip(service);
    let sessions = guests.map(|((guests, journal), service)| {
        Arc::new(GuestSessions {
            roster: guests.roster.clone(),
            this_gateway: guests.this_gateway,
            organization: guests.organization.clone(),
            audience: product.audience().clone(),
            links: Arc::new(HeldLink(service.clone())),
            journal: journal.clone(),
            clock: product.clock.clone(),
        })
    });
    let visitors = accounts.enterprise.as_ref().zip(accounts.visitor.as_ref());
    let voucher = visitors
        .zip(journal)
        .map(|((linked, visitors), journal)| Voucher {
            linked: linked.clone(),
            policy: visitors.policy.clone(),
            seal: Arc::new(SignerSeal(visitors.statement_signer.clone())),
            journal: journal.clone(),
        });
    let vouching = VouchingArea {
        voucher,
        clock: product.clock.clone(),
    };
    GuestSessionArea { sessions }
        .routes()
        .join(vouching.routes())
}

struct HeldLink(Arc<ConversationService>);

impl OrgLinks for HeldLink {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async move { ServiceLinks(&self.0).current().await })
    }
}

struct RegisteredWebhooks {
    runtime: Arc<WebhookRuntime>,
    clock: Arc<dyn Clock>,
}

#[async_trait]
impl WebhookGrants for RegisteredWebhooks {
    async fn is_webhook(&self, credential: &CredentialId) -> Result<bool, ConversationError> {
        let kept = self.runtime.is_webhook(credential).await;
        kept.map_err(|_| ConversationError::Metadata)
    }

    async fn share(
        &self,
        grants: Arc<ChatGrants>,
        grant: ChatGrant,
    ) -> Result<GrantedShare, ConversationError> {
        let (runtime, clock) = (self.runtime.clone(), self.clock.clone());
        let work = async move {
            let admission = AdmitDelivery {
                credentials: runtime.credentials(),
                grants: grants.grants.as_ref(),
                conversations: grants.conversations.as_ref(),
                policy: grants.policy.as_ref(),
                clock: clock.as_ref(),
                gateway: &grants.gateway,
            };
            let share = ShareWebhookConversation {
                registrations: runtime.store(),
                admission,
            };
            let shared = share.execute(
                grant.caller,
                grant.chat,
                grant.credential,
                grant.capabilities,
                grant.policy,
                grant.expected_revision,
                grant.at_ms,
            );
            shared.await
        };
        self.runtime.retain_grant(false, work).await
    }

    async fn unshare(
        &self,
        grants: Arc<ChatGrants>,
        revoke: ChatRevoke,
    ) -> Result<bool, ConversationError> {
        let work = async move { grants.unshare(revoke).await };
        self.runtime.retain_grant(true, work).await
    }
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

struct ProjectChats(Arc<ConversationService>);

#[async_trait]
impl SharedChats for ProjectChats {
    async fn in_project(
        &self,
        caller: &Caller,
        project: &str,
    ) -> Result<SharesListSessionsResult, NotShared> {
        let by = ConversationCaller::signed_in(caller.session(), caller.frame().to_owned());
        let read = self.0.shared_chats(&by, project).await?;
        Ok(SharesListSessionsResult {
            items: read.chats.into_iter().map(wire_summary).collect(),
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

#[cfg(test)]
#[path = "../../tests/composition/areas.rs"]
mod tests;
