use std::sync::Arc;

use nessa_auth::application::ports::{AccessReader, Clock};
use nessa_conversation::application::{ConversationService, PermissionRuleCatalog};
use nessa_gateway_frame::Routes;

use crate::conversation_service::{
    CatalogRules, ServiceDecisions, ServiceReplyStyles, ServiceUpkeep,
};
use crate::door::ChatDoor;
use crate::no_conversations::NoConversations;
use crate::permission_rules::{KeptRules, PermissionRulesArea};
use crate::reply_styles::{ReplyStyleArea, ReplyStyleChoices};
use crate::upkeep::{ChatUpkeep, UpkeepArea};
use crate::voice::application::{AutoPickPause, VoiceCalls};
use crate::voice::{CallDoor, VoiceArea, WaitingDecisions};

pub struct SessionsArea {
    pub door: Arc<dyn ChatDoor>,
    pub call_door: Arc<dyn CallDoor>,
    pub calls: Option<Arc<VoiceCalls>>,
    pub service: Option<ConversationService>,
    pub rules: Option<Arc<dyn PermissionRuleCatalog>>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
}

impl SessionsArea {
    pub fn upkeep(&self) -> UpkeepArea {
        let upkeep: Arc<dyn ChatUpkeep> = match &self.service {
            Some(service) => Arc::new(ServiceUpkeep(service.clone())),
            None => Arc::new(NoConversations),
        };
        UpkeepArea {
            door: self.door.clone(),
            upkeep,
        }
    }

    pub fn reply_styles(&self) -> ReplyStyleArea {
        let styles: Arc<dyn ReplyStyleChoices> = match &self.service {
            Some(service) => Arc::new(ServiceReplyStyles(service.clone())),
            None => Arc::new(NoConversations),
        };
        ReplyStyleArea { styles }
    }

    pub fn permission_rules(&self) -> PermissionRulesArea {
        let rules: Arc<dyn KeptRules> = match &self.rules {
            Some(rules) => Arc::new(CatalogRules(rules.clone())),
            None => Arc::new(NoConversations),
        };
        PermissionRulesArea {
            access: self.access.clone(),
            clock: self.clock.clone(),
            rules,
        }
    }

    pub fn voice(&self) -> VoiceArea {
        let (decisions, pause): (Arc<dyn WaitingDecisions>, Arc<dyn AutoPickPause>) =
            match &self.service {
                Some(service) => {
                    if let Some(calls) = &self.calls {
                        service.bind_voice_lease_authority(calls.clone());
                    }
                    let decisions = Arc::new(ServiceDecisions(service.clone()));
                    (decisions.clone(), decisions)
                }
                None => (Arc::new(NoConversations), Arc::new(NoConversations)),
            };
        VoiceArea {
            calls: self.calls.clone(),
            door: self.call_door.clone(),
            decisions,
            pause,
        }
    }

    pub fn routes(&self) -> Routes {
        self.upkeep()
            .routes()
            .join(self.reply_styles().routes())
            .join(self.permission_rules().routes())
            .join(self.voice().routes())
    }
}
