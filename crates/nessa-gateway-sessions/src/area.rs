use std::sync::Arc;

use nessa_attachments::application::AttachmentService;
use nessa_attachments::entrypoint::socket::SocketUploads;
use nessa_auth_ports::application::ports::{AccessAdmission, AccessReader, Clock};
use nessa_conversation::application::{ConversationService, PermissionRuleCatalog};
use nessa_gateway_frame::Routes;
use nessa_issues::application::IssueSources;

use crate::answering::{AnsweringArea, Questions, Reviews};
use crate::attachments::{AttachmentsArea, ServiceUploads, Uploads};
use crate::changes::{ChangesArea, ChatChanges};
use crate::companions::{ChatCompanions, CompanionsArea};
use crate::conversation_service::{
    CatalogRules, ServiceAnswers, ServiceChanges, ServiceCompanions, ServiceDecisions,
    ServiceHistory, ServiceProjectRules, ServiceProjects, ServiceReplyStyles, ServiceRunning,
    ServiceSending, ServiceStepAgents, ServiceToolChoices, ServiceUpkeep, SourcesOfIssues,
};
use crate::decisions::DecisionsArea;
use crate::door::ChatDoor;
use crate::no_conversations::NoConversations;
use crate::permission_rules::{KeptRules, PermissionRulesArea};
use crate::project_rules::{ProjectRulesArea, RulesOfProjects};
use crate::project_tools::{ProjectToolsArea, ToolChoices};
use crate::projects::{IssueOrigins, ProjectsArea};
use crate::reading::{ChatHistory, ChatViews, ReadingArea};
use crate::reply_styles::{ReplyStyleArea, ReplyStyleChoices};
use crate::running::RunningArea;
use crate::sending::{NewChats, Notes, ReplyTimes, SavedStartDoor, SendingArea, Turns};
use crate::set_aside::SetAside;
use crate::standings::Standings;
use crate::step_agents::{StepAgentArea, StepAgentChoices};
use crate::upkeep::{ChatUpkeep, UpkeepArea};
use crate::voice::application::{AutoPickPause, VoiceCalls};
use crate::voice::{CallDoor, VoiceArea, WaitingDecisions};
use crate::webhook_places::{WebhookPlaces, WebhookPlacesArea};

pub struct SessionsArea {
    pub door: Arc<dyn ChatDoor>,
    pub call_door: Arc<dyn CallDoor>,
    pub views: Arc<dyn ChatViews>,
    pub times: Arc<dyn ReplyTimes>,
    pub places: Arc<dyn WebhookPlaces>,
    pub calls: Option<Arc<VoiceCalls>>,
    pub service: Option<ConversationService>,
    pub rules: Option<Arc<dyn PermissionRuleCatalog>>,
    pub issues: Option<Arc<IssueSources>>,
    pub teams: Option<Arc<dyn AccessAdmission>>,
    pub saved: Option<Arc<dyn SavedStartDoor>>,
    pub attachments: Option<AttachmentService>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    pub set_aside: Arc<dyn SetAside>,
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

    pub fn companions(&self) -> CompanionsArea {
        let companions: Arc<dyn ChatCompanions> = match &self.service {
            Some(service) => Arc::new(ServiceCompanions(service.clone())),
            None => Arc::new(NoConversations),
        };
        CompanionsArea {
            door: self.door.clone(),
            companions,
        }
    }

    pub fn reply_styles(&self) -> ReplyStyleArea {
        let styles: Arc<dyn ReplyStyleChoices> = match &self.service {
            Some(service) => Arc::new(ServiceReplyStyles(service.clone())),
            None => Arc::new(NoConversations),
        };
        ReplyStyleArea { styles }
    }

    pub fn project_tools(&self) -> ProjectToolsArea {
        let tools: Arc<dyn ToolChoices> = match &self.service {
            Some(service) => Arc::new(ServiceToolChoices(service.clone())),
            None => Arc::new(NoConversations),
        };
        ProjectToolsArea { tools }
    }

    pub fn step_agents(&self) -> StepAgentArea {
        let steps: Arc<dyn StepAgentChoices> = match &self.service {
            Some(service) => Arc::new(ServiceStepAgents(service.clone())),
            None => Arc::new(NoConversations),
        };
        StepAgentArea { steps }
    }

    fn standings(&self) -> Standings {
        Standings {
            access: self.access.clone(),
            clock: self.clock.clone(),
        }
    }

    fn kept_rules(&self) -> Option<Arc<dyn KeptRules>> {
        let rules = self.rules.clone()?;
        Some(Arc::new(CatalogRules(rules)))
    }

    pub fn permission_rules(&self) -> PermissionRulesArea {
        PermissionRulesArea {
            standings: self.standings(),
            rules: self
                .kept_rules()
                .unwrap_or_else(|| Arc::new(NoConversations)),
        }
    }

    pub fn sending(&self) -> SendingArea {
        let (chats, turns, notes): (Arc<dyn NewChats>, Arc<dyn Turns>, Arc<dyn Notes>) =
            match &self.service {
                Some(service) => {
                    let sending = Arc::new(ServiceSending(service.clone()));
                    (sending.clone(), sending.clone(), sending)
                }
                None => {
                    let none = Arc::new(NoConversations);
                    (none.clone(), none.clone(), none)
                }
            };
        SendingArea {
            door: self.door.clone(),
            standings: self.standings(),
            teams: self.teams.clone(),
            times: self.times.clone(),
            chats,
            turns,
            notes,
            set_aside: self.set_aside.clone(),
            saved: self.saved.clone(),
        }
    }

    pub fn reading(&self) -> ReadingArea {
        let history: Arc<dyn ChatHistory> = match &self.service {
            Some(service) => Arc::new(ServiceHistory(service.clone())),
            None => Arc::new(NoConversations),
        };
        ReadingArea {
            door: self.door.clone(),
            views: self.views.clone(),
            history,
        }
    }

    pub fn webhook_places(&self) -> WebhookPlacesArea {
        WebhookPlacesArea {
            places: self.places.clone(),
        }
    }

    pub fn answering(&self) -> AnsweringArea {
        let (reviews, questions): (Arc<dyn Reviews>, Arc<dyn Questions>) = match &self.service {
            Some(service) => {
                let answers = Arc::new(ServiceAnswers(service.clone()));
                (answers.clone(), answers)
            }
            None => (Arc::new(NoConversations), Arc::new(NoConversations)),
        };
        AnsweringArea {
            door: self.door.clone(),
            standings: self.standings(),
            rules: self.kept_rules(),
            reviews,
            questions,
        }
    }

    pub fn decisions(&self) -> DecisionsArea {
        let door = self.door.clone();
        match &self.service {
            Some(service) => {
                let decisions = Arc::new(ServiceDecisions(service.clone()));
                DecisionsArea {
                    door,
                    chats: decisions.clone(),
                    history: decisions.clone(),
                    helper: decisions,
                }
            }
            None => DecisionsArea {
                door,
                chats: Arc::new(NoConversations),
                history: Arc::new(NoConversations),
                helper: Arc::new(NoConversations),
            },
        }
    }

    pub fn project_rules(&self) -> ProjectRulesArea {
        let rules: Arc<dyn RulesOfProjects> = match &self.service {
            Some(service) => Arc::new(ServiceProjectRules(service.clone())),
            None => Arc::new(NoConversations),
        };
        ProjectRulesArea { rules }
    }

    pub fn projects(&self) -> ProjectsArea {
        let issues = self.issues.clone();
        let issues =
            issues.map(|issues| Arc::new(SourcesOfIssues(issues)) as Arc<dyn IssueOrigins>);
        let teams = self.teams.clone();
        match &self.service {
            Some(service) => {
                let projects = Arc::new(ServiceProjects(service.clone()));
                ProjectsArea {
                    kept: projects.clone(),
                    made: projects.clone(),
                    copies: projects,
                    issues,
                    teams,
                }
            }
            None => ProjectsArea {
                kept: Arc::new(NoConversations),
                made: Arc::new(NoConversations),
                copies: Arc::new(NoConversations),
                issues,
                teams,
            },
        }
    }

    pub fn changes(&self) -> ChangesArea {
        let changes: Arc<dyn ChatChanges> = match &self.service {
            Some(service) => Arc::new(ServiceChanges(service.clone())),
            None => Arc::new(NoConversations),
        };
        ChangesArea { changes }
    }

    pub fn attachments(&self) -> AttachmentsArea {
        let uploads = self.attachments.clone().map(|service| {
            let in_pieces = SocketUploads::default();
            Arc::new(ServiceUploads { service, in_pieces }) as Arc<dyn Uploads>
        });
        AttachmentsArea { uploads }
    }

    pub fn running(&self) -> RunningArea {
        let door = self.door.clone();
        match &self.service {
            Some(service) => {
                let running = Arc::new(ServiceRunning(service.clone()));
                RunningArea {
                    door,
                    runs: running.clone(),
                    turns: running,
                }
            }
            None => RunningArea {
                door,
                runs: Arc::new(NoConversations),
                turns: Arc::new(NoConversations),
            },
        }
    }

    pub fn voice(&self) -> VoiceArea {
        let (decisions, pause): (Arc<dyn WaitingDecisions>, Arc<dyn AutoPickPause>) =
            match &self.service {
                Some(service) => {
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
            .join(self.companions().routes())
            .join(self.reply_styles().routes())
            .join(self.project_tools().routes())
            .join(self.step_agents().routes())
            .join(self.permission_rules().routes())
            .join(self.decisions().routes())
            .join(self.project_rules().routes())
            .join(self.projects().routes())
            .join(self.changes().routes())
            .join(self.attachments().routes())
            .join(self.running().routes())
            .join(self.sending().routes())
            .join(self.answering().routes())
            .join(self.reading().routes())
            .join(self.webhook_places().routes())
            .join(self.voice().routes())
    }
}
