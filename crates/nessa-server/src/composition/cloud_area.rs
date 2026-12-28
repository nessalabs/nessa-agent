use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway::product::{self, ChatsForHooks, ProductRouteState, WhoseLibrary};
use nessa_gateway_cloud::live_docs::DocHub;
use nessa_gateway_cloud::nessa_cloud::application::CloudConnectionWatcher;
use nessa_gateway_cloud::nessa_cloud::copies::application::CopyKeeper;
use nessa_gateway_cloud::nessa_cloud::webhooks::application::NessaCloudWebhooks;
use nessa_gateway_cloud::{
    AccountArea, AccountKeyArea, AccountKeyParts, ChatClosed, ConnectedCloud, CopiesArea, DocsArea,
    HookChats, ItsPerson, LibraryDoor, NoCopies, PageBuilding, PagesArea, WebhooksArea,
};
use nessa_gateway_frame::{Caller, Routes};
use nessa_gateway_machines::local_vault::OnVaultOpened;
use nessa_product_values::SharedRefusal;
use nessa_publish::application::Pages;
use nessa_session_view::domain::ConversationId;
use nessa_vault::application::Lease;

#[derive(Default)]
pub(super) struct Cloud {
    pub(super) connected: Option<ConnectedCloud>,
    pub(super) webhooks: Option<Arc<NessaCloudWebhooks>>,
    pub(super) account_key: Option<Arc<AccountKeyParts>>,
    pub(super) copies: Option<Arc<CopyKeeper>>,
    pub(super) documents: Option<DocHub>,
    pub(super) pages: Option<Arc<Pages>>,
    pub(super) builders: Option<Arc<dyn PageBuilding>>,
}

impl Cloud {
    pub(super) fn vault_opened(&self) -> Option<Arc<dyn OnVaultOpened>> {
        Some(Arc::new(CloudReadsTheVault {
            webhooks: self.webhooks.clone()?,
            account_key: self.account_key.clone()?,
        }))
    }

    pub(super) fn set_up(self, product: &ProductRouteState) -> (Routes, Arc<DocsArea>) {
        let its_person = ItsPerson {
            access: product.access.clone(),
            clock: product.clock.clone(),
            policy: product.policy.clone(),
            gateway: product.gateway.clone(),
        };
        let no_copies = match self.connected {
            Some(_) => NoCopies::StorageUnavailable,
            None => NoCopies::NotConfigured,
        };
        let documents = DocsArea::new(
            self.documents,
            Arc::new(Library(WhoseLibrary::new(product.clone()))),
        );
        let account = Arc::new(AccountArea {
            cloud: self.connected,
            its_person: its_person.clone(),
        });
        let webhooks = Arc::new(WebhooksArea {
            webhooks: self.webhooks,
            chats: Arc::new(Chats(ChatsForHooks::new(product.clone()))),
        });
        let pages = Arc::new(PagesArea {
            pages: self.pages,
            builders: self.builders,
        });
        let copies = Arc::new(CopiesArea {
            keeper: self.copies.ok_or(no_copies),
            its_person: its_person.clone(),
        });
        let account_key = Arc::new(AccountKeyArea {
            key: self.account_key,
            its_person,
        });
        let routes = account
            .routes()
            .join(webhooks.routes())
            .join(documents.routes())
            .join(pages.routes())
            .join(copies.routes())
            .join(account_key.routes());
        (routes, documents)
    }
}

struct CloudReadsTheVault {
    webhooks: Arc<NessaCloudWebhooks>,
    account_key: Arc<AccountKeyParts>,
}

impl OnVaultOpened for CloudReadsTheVault {
    fn opened(&self, lease: Lease) {
        self.webhooks.connection_changed();
        if self.account_key.codes.lend(lease) {
            self.account_key.keeper.looks_soon();
        }
    }
}

struct Library(WhoseLibrary);

#[async_trait]
impl LibraryDoor for Library {
    async fn open(&self, caller: &Caller) -> Result<(), SharedRefusal> {
        self.0.open(caller.session()).await
    }
}

struct Chats(ChatsForHooks);

#[async_trait]
impl HookChats for Chats {
    async fn may_act(&self, caller: &Caller, chat: &ConversationId) -> Result<(), ChatClosed> {
        let admitted = self.0.may_act(caller.session(), chat).await;
        admitted.map_err(|closed| match closed {
            product::ChatClosed::Forbidden => ChatClosed::Forbidden,
            product::ChatClosed::NotFound => ChatClosed::NotFound,
            product::ChatClosed::NotConfigured => ChatClosed::NotConfigured,
            product::ChatClosed::Unavailable => ChatClosed::Unavailable,
        })
    }
}
