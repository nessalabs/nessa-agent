use crate::conversation::{
    application::{
        ConversationCaller, ConversationError, ConversationFolder, ConversationRepository,
        ConversationService, NotLeft, SettledChoice,
    },
    domain::ChannelId,
};
use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth::{domain::OrganizationId, domain::Owner, domain::PrincipalId, domain::ResourceId};
use nessa_away::{
    application::{chats::SaveLeaving, Asker, ChatStands, ChatsHere},
    domain::{ApprovalMode, AwayError, ChatCard, ChatRoot},
};
use nessa_conversation::application::Arrival;
use nessa_issues::{application::IssueStore, domain::ThreadId};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use std::{path::PathBuf, sync::Arc};

const SURFACE: &str = "chat-move";
const ARRIVES: &str = "chat.arrives";
const MOVES: &str = "chat.moves";
const HALTS: &str = "chat.is_with_someone_else";
const DELETES: &str = "chat.deleted_where_it_began";

pub(super) struct GatewayChats {
    pub(super) service: ConversationService,
    pub(super) saved: Arc<dyn ConversationRepository>,
    pub(super) organization: OrganizationId,
    pub(super) gateway: ResourceId,
    pub(super) issues: Option<Arc<dyn IssueStore>>,
}

fn chat_id(chat: &str) -> Result<ConversationId, AwayError> {
    ConversationId::new(chat).map_err(|_| AwayError::NoSession)
}

fn unread(error: impl std::fmt::Display) -> AwayError {
    AwayError::Record(error.to_string())
}

fn unknown(what: &str) -> AwayError {
    AwayError::Refused(format!("{what} isn't one this computer knows"))
}

fn stays(why: NotLeft) -> AwayError {
    match why {
        NotLeft::AtWork => AwayError::AtWork,
        NotLeft::Failed(ConversationError::NotFound | ConversationError::Deleted) => {
            AwayError::NoSession
        }
        NotLeft::Failed(error) => unread(error),
        why => AwayError::Stays(why.to_string()),
    }
}

fn carried(mode: ConversationApprovalMode) -> ApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ApprovalMode::Ask,
        ConversationApprovalMode::Auto => ApprovalMode::Auto,
        ConversationApprovalMode::Full => ApprovalMode::Full,
    }
}

fn kept(mode: ApprovalMode) -> ConversationApprovalMode {
    match mode {
        ApprovalMode::Ask => ConversationApprovalMode::Ask,
        ApprovalMode::Auto => ConversationApprovalMode::Auto,
        ApprovalMode::Full => ConversationApprovalMode::Full,
    }
}

fn caller(
    organization: OrganizationId,
    who: &str,
    action: &str,
) -> Result<ConversationCaller, AwayError> {
    Ok(ConversationCaller {
        organization_id: organization,
        principal_id: PrincipalId::new(who).map_err(|_| unknown("the person who moves it"))?,
        surface_id: SURFACE.into(),
        action_id: action.into(),
        person: None,
    })
}

impl GatewayChats {
    async fn works_on_no_task(&self, chat: &str) -> Result<(), AwayError> {
        if let Some(issues) = &self.issues {
            let thread = ThreadId::new(chat).map_err(|_| AwayError::NoSession)?;
            let works_on = issues
                .assigned_to(thread)
                .await
                .map_err(|error| unread(format!("{error:?}")))?;
            if works_on.iter().any(|(_, issue)| !issue.status.is_closed()) {
                return Err(AwayError::Stays(
                    "this chat works on a task here, so it stays with the task".into(),
                ));
            }
        }
        Ok(())
    }
}

#[async_trait]
impl ChatsHere for GatewayChats {
    async fn agents(&self) -> Result<Option<Vec<String>>, AwayError> {
        let startable = self.service.startable_agents().await.map_err(unread)?;
        Ok(startable.map(|agents| {
            let agents = agents.iter();
            agents.map(|one| one.agent.name().to_owned()).collect()
        }))
    }

    async fn card(&self, chat: &str) -> Result<ChatCard, AwayError> {
        let saved = self.saved.load(&chat_id(chat)?).await.map_err(unread)?;
        let saved = saved.ok_or(AwayError::NoSession)?;
        Ok(ChatCard {
            agent: saved
                .agent()
                .ok_or_else(|| unknown("the agent of this chat"))?
                .name()
                .to_owned(),
            model: saved.model().as_str().to_owned(),
            approval_mode: carried(saved.approval_mode()),
        })
    }

    async fn root(&self, chat: &str) -> Result<ChatRoot, AwayError> {
        let id = chat_id(chat)?;
        let project = self.service.channel_id_of(&id).await.map_err(unread)?;
        let project = project.unwrap_or_else(ChannelId::default_channel);
        Ok(ChatRoot {
            gateway: self.gateway.as_str().to_owned(),
            project: project.as_str().to_owned(),
        })
    }

    async fn folder(&self, chat: &str) -> Result<Option<PathBuf>, AwayError> {
        let id = chat_id(chat)?;
        match self
            .service
            .conversation_folder(&id)
            .await
            .map_err(unread)?
        {
            ConversationFolder::Folder(folder) => Ok(Some(folder)),
            ConversationFolder::Missing => Ok(None),
            ConversationFolder::Elsewhere => Err(AwayError::Stays(
                "this chat already runs on another machine".into(),
            )),
        }
    }

    async fn is_in_a_project(&self, chat: &str) -> Result<bool, AwayError> {
        let id = chat_id(chat)?;
        let project = self.service.channel_id_of(&id).await.map_err(unread)?;
        Ok(project.is_some_and(|project| project != ChannelId::default_channel()))
    }

    async fn title(&self, chat: &str) -> Result<Option<String>, AwayError> {
        let id = chat_id(chat)?;
        self.service.saved_title(&id).await.map_err(unread)
    }

    async fn entitle(&self, chat: &str, title: &str) -> Result<(), AwayError> {
        let id = chat_id(chat)?;
        match self.service.arrives_titled(&id, title).await {
            Ok(()) | Err(ConversationError::InvalidInput) => Ok(()),
            Err(error) => Err(unread(error)),
        }
    }

    async fn is_known(&self, chat: &str) -> Result<bool, AwayError> {
        let saved = self.saved.load(&chat_id(chat)?).await.map_err(unread)?;
        Ok(saved.is_some())
    }

    async fn stands(&self, chat: &str) -> Result<ChatStands, AwayError> {
        let saved = self.saved.load(&chat_id(chat)?).await.map_err(unread)?;
        Ok(match saved.as_ref().and_then(|saved| saved.deletion()) {
            None => ChatStands::Kept,
            Some(deletion) if deletion.erased() => ChatStands::Erased,
            Some(_) => ChatStands::Deleted,
        })
    }

    async fn delete(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let who = caller(self.organization.clone(), who, DELETES)?;
        let artifacts = ChatArtifacts::Keep;
        match self
            .service
            .delete_with(chat_id(chat)?, who, artifacts)
            .await
        {
            Ok(_) => Ok(()),
            Err(ConversationError::NotFound) => Err(AwayError::NoSession),
            Err(error) => Err(unread(error)),
        }
    }

    async fn may_move(&self, chat: &str, who: &Asker<'_>) -> Result<bool, AwayError> {
        let organization =
            OrganizationId::new(who.organization).map_err(|_| unknown("the organization"))?;
        let who = caller(organization, who.principal, MOVES)?;
        match self.service.may_move(&chat_id(chat)?, &who).await {
            Ok(()) => Ok(true),
            Err(NotLeft::Failed(ConversationError::NotFound | ConversationError::Deleted)) => {
                Ok(false)
            }
            Err(why) => Err(stays(why)),
        }
    }

    async fn may_move_from(
        &self,
        chat: &str,
        sender: &str,
        who: &Asker<'_>,
    ) -> Result<bool, AwayError> {
        let organization =
            OrganizationId::new(who.organization).map_err(|_| unknown("the organization"))?;
        let who = caller(organization, who.principal, MOVES)?;
        let sender = PrincipalId::new(sender).map_err(|_| unknown("who sent this chat"))?;
        let owner = Owner::person(self.organization.clone(), sender);
        self.service
            .may_move_unarrived(&chat_id(chat)?, &owner, &who)
            .map_err(unread)
    }

    async fn is_at_work(&self, chat: &str) -> Result<bool, AwayError> {
        let at_work = self.service.is_at_work(&chat_id(chat)?).await;
        at_work.map_err(unread)
    }

    async fn may_leave(&self, chat: &str) -> Result<(), AwayError> {
        self.works_on_no_task(chat).await?;
        self.service.may_leave(&chat_id(chat)?).await.map_err(stays)
    }

    async fn leave(&self, chat: &str, saved: SaveLeaving<'_>) -> Result<(), AwayError> {
        let kept = async { Ok(self.works_on_no_task(chat).await.and_then(|()| saved())) };
        self.service
            .leave(&chat_id(chat)?, kept)
            .await
            .map_err(stays)?
    }

    async fn halt(&self, chat: &str, who: &str) -> Result<(), AwayError> {
        let who = caller(self.organization.clone(), who, HALTS)?;
        let halted = self.service.halt(&chat_id(chat)?, &who).await;
        halted.map_err(unread)
    }

    async fn settle(
        &self,
        chat: &str,
        card: &ChatCard,
        project: Option<&str>,
        who: &str,
    ) -> Result<(), AwayError> {
        let arrival = Arrival {
            choice: SettledChoice {
                agent: AgentId::parse(&card.agent).ok_or_else(|| unknown("this agent"))?,
                model: ConversationModelId::new(&card.model).map_err(|_| unknown("this model"))?,
                approval_mode: kept(card.approval_mode),
            },
            channel: project
                .map(|project| ChannelId::new(project).map_err(|_| unknown("this project")))
                .transpose()?,
        };
        let who = caller(self.organization.clone(), who, ARRIVES)?;
        let arrives = self.service.arrives(chat_id(chat)?, who, arrival).await;
        arrives.map_err(|error| match error {
            ConversationError::TurnRunning => AwayError::AtWork,
            ConversationError::ChannelNotFound => unknown("the project of this chat"),
            error => unread(error),
        })
    }
}
