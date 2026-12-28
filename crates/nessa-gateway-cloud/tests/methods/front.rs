use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::{
    application::ports::AccessReader, application::ports::AccessSnapshot,
    application::ports::Clock, application::ports::PolicyEvaluator, application::ports::PortFuture,
};
use nessa_auth_ports::{
    domain::CredentialId, domain::MembershipRole, domain::OrganizationId, domain::Resource,
    domain::ResourceId,
};
use nessa_contract_cloud::methods::{
    AccountKeyGetStatus, AccountKeyListApprovals, AccountKeyListDevices, AccountKeySetServerAccess,
    CopiesFind, CopiesGetStatus, CopiesSet,
};
use nessa_gateway_frame::testing::{
    ask, connected, owner, person, KeptEnds, StandInGate, StandInWire, Told,
};
use nessa_gateway_frame::{Caller, Connected, Happened, LaneSizes, Lanes, Routes, WayIn};
use nessa_product_values::SharedRefusal;
use nessa_publish::application::Pages;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

use crate::live_docs::DocHub;
use crate::nessa_cloud::copies::application::CopyKeeper;
use crate::nessa_cloud::directory::application::{DirectoryInputs, NessaCloudDirectory};
use crate::nessa_cloud::directory::domain::Reached;
use crate::nessa_cloud::directory::infrastructure::CloudDevices;
use crate::nessa_cloud::seat::Seat;
use crate::nessa_cloud::usage::{infrastructure::CloudAccountRecord, CloudUsageReader};
use crate::nessa_cloud::webhooks::application::NessaCloudWebhooks;
use crate::{
    AccountArea, AccountKeyArea, AccountKeyParts, ChatClosed, ConnectedCloud, CopiesArea, DocsArea,
    HookChats, ItsPerson, LibraryDoor, NoCopies, PageBuilding, PagesArea, WebhooksArea,
};

const UNLISTED: &str = "busy";

pub(super) const ORGANIZATION: &str = "organization";

pub(super) fn signed_in(principal: &str) -> AuthenticatedSession {
    person(principal, ORGANIZATION)
}

pub(super) fn cloud_of(seat: &Seat) -> ConnectedCloud {
    let devices = CloudDevices {
        cloud: seat.cloud.clone(),
        calls: seat.calls.clone(),
    };
    let record = CloudAccountRecord(seat.calls.clone());
    let directory = NessaCloudDirectory::new(DirectoryInputs {
        connections: seat.held(),
        devices: Arc::new(devices),
        reach: Ok(Reached {
            relay: "tcp://relay.nessalabs.ai:443".into(),
            native_key: [7; 32],
        }),
        machine: seat.machine.clone(),
        audit: seat.audit.clone(),
        clock: seat.clock.clone(),
    });
    ConnectedCloud {
        connections: seat.connections.clone(),
        directory: Arc::new(directory),
        usage: Arc::new(CloudUsageReader::new(seat.held(), Arc::new(record))),
    }
}

pub(super) struct Standing {
    pub(super) role: MembershipRole,
    pub(super) grants: Vec<&'static str>,
}

impl Standing {
    pub(super) fn owner() -> Self {
        Self {
            role: MembershipRole::Admin,
            grants: nessa_types::permissions::owner(),
        }
    }

    fn of(&self, principal: &str) -> nessa_gateway_frame::testing::SignedIn {
        nessa_gateway_frame::testing::SignedIn::granted(
            principal,
            &gateway(),
            self.role,
            &self.grants,
        )
    }
}

impl AccessReader for Standing {
    fn read<'a>(&'a self, credential: &'a CredentialId) -> PortFuture<'a, AccessSnapshot> {
        let principal = credential.as_str().strip_prefix("credential-");
        let standing = self.of(principal.expect("a stand-in's credential"));
        Box::pin(async move { standing.read(credential).await })
    }
}

impl Clock for Standing {
    fn unix_milliseconds(&self) -> u64 {
        self.of("anybody").unix_milliseconds()
    }
}

pub(super) fn gateway() -> Resource {
    let organization = OrganizationId::new(ORGANIZATION).unwrap();
    Resource::new(organization, ResourceId::new("gateway-resource").unwrap())
}

struct OpenDoor;

#[async_trait]
impl LibraryDoor for OpenDoor {
    async fn open(&self, _: &Caller) -> Result<(), SharedRefusal> {
        Ok(())
    }
}

pub(super) struct Shut(pub(super) SharedRefusal);

#[async_trait]
impl LibraryDoor for Shut {
    async fn open(&self, _: &Caller) -> Result<(), SharedRefusal> {
        Err(self.0)
    }
}

pub(super) struct Chat(pub(super) Result<(), ChatClosed>);

#[async_trait]
impl HookChats for Chat {
    async fn may_act(&self, _: &Caller, _: &ConversationId) -> Result<(), ChatClosed> {
        self.0
    }
}

pub(super) struct Front {
    pub(super) policy: Arc<dyn PolicyEvaluator>,
    pub(super) standing: Arc<Standing>,
    pub(super) cloud: Option<ConnectedCloud>,
    pub(super) webhooks: Option<Arc<NessaCloudWebhooks>>,
    pub(super) chat: Result<(), ChatClosed>,
    pub(super) account_key: Option<Arc<AccountKeyParts>>,
    pub(super) copies: Result<Arc<CopyKeeper>, NoCopies>,
    pub(super) documents: Arc<DocsArea>,
    pub(super) pages: Option<Arc<Pages>>,
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
}

impl Default for Front {
    fn default() -> Self {
        Self {
            policy: Arc::new(CedarPolicyEvaluator::new().unwrap()),
            standing: Arc::new(Standing::owner()),
            cloud: None,
            webhooks: None,
            chat: Ok(()),
            account_key: None,
            copies: Err(NoCopies::NotConfigured),
            documents: DocsArea::new(None, Arc::new(OpenDoor)),
            pages: None,
            builders: None,
        }
    }
}

impl Front {
    pub(super) fn with_documents(hub: DocHub) -> Self {
        Self {
            documents: DocsArea::new(Some(hub), Arc::new(OpenDoor)),
            ..Self::default()
        }
    }

    fn its_person(&self) -> ItsPerson {
        ItsPerson {
            access: self.standing.clone(),
            clock: self.standing.clone(),
            policy: self.policy.clone(),
            gateway: gateway(),
        }
    }

    fn copies_area(&self) -> CopiesArea {
        CopiesArea {
            keeper: self.copies.clone(),
            its_person: self.its_person(),
        }
    }

    fn account_key_area(&self) -> AccountKeyArea {
        AccountKeyArea {
            key: self.account_key.clone(),
            its_person: self.its_person(),
        }
    }

    pub(super) async fn answers_step_by_step(
        &self,
        session: &AuthenticatedSession,
        method: &str,
        params: Value,
    ) -> Value {
        let caller = owner(session.clone());
        let copies = self.copies_area();
        let account_key = self.account_key_area();
        let answer = match method {
            "accountKey.getStatus" => {
                ask::<AccountKeyGetStatus>(&account_key, &caller, params).await
            }
            "accountKey.listDevices" => {
                ask::<AccountKeyListDevices>(&account_key, &caller, params).await
            }
            "accountKey.listApprovals" => {
                ask::<AccountKeyListApprovals>(&account_key, &caller, params).await
            }
            "copies.getStatus" => ask::<CopiesGetStatus>(&copies, &caller, params).await,
            "copies.find" => ask::<CopiesFind>(&copies, &caller, params).await,
            "copies.set" => ask::<CopiesSet>(&copies, &caller, params).await,
            "accountKey.setServerAccess" => {
                ask::<AccountKeySetServerAccess>(&account_key, &caller, params).await
            }
            _ => panic!("{method} is not asked step by step"),
        };
        match answer {
            Ok(payload) => json!({"ok": true, "payload": payload}),
            Err((_, UNLISTED, _)) => panic!("{method} gave a reason it does not list"),
            Err((_, code, _)) => json!({"ok": false, "error": {"code": code}}),
        }
    }

    pub(super) fn routes(&self) -> Routes {
        let cloud = self.cloud.as_ref().map(|cloud| ConnectedCloud {
            connections: cloud.connections.clone(),
            directory: cloud.directory.clone(),
            usage: cloud.usage.clone(),
        });
        let account = Arc::new(AccountArea {
            cloud,
            its_person: self.its_person(),
        });
        let webhooks = Arc::new(WebhooksArea {
            webhooks: self.webhooks.clone(),
            chats: Arc::new(Chat(self.chat)),
        });
        let pages = Arc::new(PagesArea {
            pages: self.pages.clone(),
            builders: self.builders.clone(),
        });
        let copies = Arc::new(self.copies_area());
        let account_key = Arc::new(self.account_key_area());
        account
            .routes()
            .join(webhooks.routes())
            .join(self.documents.routes())
            .join(pages.routes())
            .join(copies.routes())
            .join(account_key.routes())
    }

    pub(super) async fn answers(
        &self,
        session: &AuthenticatedSession,
        method: &str,
        params: Value,
    ) -> Value {
        self.answers_on(connected(session.clone()), method, params)
            .await
    }

    pub(super) async fn answers_on(
        &self,
        connected: Connected,
        method: &str,
        params: Value,
    ) -> Value {
        let way_in = WayIn::new(self.routes(), StandInWire::default());
        let ends = Arc::new(KeptEnds::default());
        let request = way_in
            .request(method, "asked".into(), params, connected, ends)
            .unwrap_or_else(|| panic!("the area answers {method}"));
        let Ok(admitted) = way_in.admit(&room(), request) else {
            panic!("a place is free");
        };
        match way_in.answer(admitted, &StandInGate::default()).await {
            Told::Answer(payload) => json!({"ok": true, "payload": payload}),
            Told::Refusal(refusal) => {
                assert_ne!(
                    refusal.code, UNLISTED,
                    "{method} gave a reason it does not list"
                );
                let mut error = json!({
                    "code": refusal.code,
                    "applied": match refusal.happened {
                        Happened::No => "no",
                        Happened::Unknown => "unknown",
                    },
                });
                if let Some(details) = refusal.details {
                    error["details"] = details;
                }
                json!({"ok": false, "error": error})
            }
        }
    }
}

fn room() -> Lanes {
    Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    })
}
