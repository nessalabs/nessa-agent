use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::{AccessAdmission, AccessHold};
use nessa_auth::domain::{Owner, OwnerRef};
use nessa_contract_people::methods::OwnerTransfer;
use nessa_contract_people::methods::OwnerTransferError;
use nessa_contract_people::shapes::{OwnerTransferParams, OwnerTransferResult};
use nessa_conversation::application::{
    ChannelError, ConversationCaller, ConversationService, OwnerTransferred, TransferredWork,
};
use nessa_conversation::domain::{ChannelId, ProfileId};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;

#[async_trait]
pub trait OwnerTransfers: Send + Sync {
    async fn transfer(
        &self,
        caller: ConversationCaller,
        work: TransferredWork,
        to: Owner,
        profile: Option<ProfileId>,
    ) -> Result<OwnerTransferred, ChannelError>;
}

#[async_trait]
impl OwnerTransfers for ConversationService {
    async fn transfer(
        &self,
        caller: ConversationCaller,
        work: TransferredWork,
        to: Owner,
        profile: Option<ProfileId>,
    ) -> Result<OwnerTransferred, ChannelError> {
        self.transfer_owner(&caller, &work, to, profile.as_ref())
            .await
    }
}

pub struct TransferArea {
    pub transfers: Option<Arc<dyn OwnerTransfers>>,
    pub admission: Option<Arc<dyn AccessAdmission>>,
}

impl TransferArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<OwnerTransfer, _>(&Arc::new(self))
    }

    async fn membership_held(
        &self,
        caller: &Caller,
        to: &OwnerRef,
    ) -> Result<Option<AccessHold>, Refused<OwnerTransferError>> {
        let OwnerRef::Group(_) = to else {
            return Ok(None);
        };
        let unavailable = Refused::Shared(SharedRefusal::Unavailable);
        let Some(admission) = &self.admission else {
            return Err(unavailable);
        };
        let held = admission.hold(caller.credential()).await;
        held.map(Some).map_err(|_| unavailable)
    }
}

#[async_trait]
impl Handle<OwnerTransfer> for TransferArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OwnerTransferParams,
    ) -> Result<OwnerTransferResult, Refused<OwnerTransferError>> {
        let not_here = Refused::Because(OwnerTransferError::ConversationsNotConfigured);
        let transfers = self.transfers.as_deref().ok_or(not_here)?;
        let work = well_formed(work(params.channel_id, params.conversation_id))?;
        let to = well_formed(OwnerRef::parse(&params.to.kind, &params.to.id))?;
        let profile = match params.profile_id {
            Some(profile) => Some(well_formed(ProfileId::new(&profile))?),
            None => None,
        };
        let _still_a_member = self.membership_held(caller, &to).await?;
        let to = Owner::new(caller.organization().clone(), to);
        let by = ConversationCaller::signed_in(caller.session(), params.request_id);
        let moved = transfers.transfer(by, work, to, profile).await;
        let moved = moved.map_err(refused)?;
        Ok(OwnerTransferResult {
            from: owner(&moved.from),
            to: owner(&moved.to),
            conversations: u64::try_from(moved.conversations).unwrap_or(u64::MAX),
        })
    }
}

fn work(project: Option<String>, chat: Option<String>) -> Option<TransferredWork> {
    match (project, chat) {
        (Some(project), None) => {
            let project = ChannelId::new(&project).ok()?;
            (!project.is_default()).then_some(TransferredWork::Channel(project))
        }
        (None, Some(chat)) => {
            let chat = ConversationId::new(&chat).ok()?;
            Some(TransferredWork::Conversation(chat))
        }
        _ => None,
    }
}

fn owner(owner: &Owner) -> WorkOwner {
    WorkOwner {
        kind: owner.subject().kind().to_owned(),
        id: owner.subject().id().to_owned(),
    }
}

fn well_formed<T>(value: Option<T>) -> Result<T, Refused<OwnerTransferError>> {
    value.ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}

fn refused(error: ChannelError) -> Refused<OwnerTransferError> {
    use OwnerTransferError as Code;
    Refused::Because(match error {
        ChannelError::InvalidInput => return Refused::Shared(SharedRefusal::InvalidRequest),
        ChannelError::Forbidden => return Refused::Shared(SharedRefusal::NotAllowed),
        ChannelError::NotConfigured => Code::ConversationsNotConfigured,
        ChannelError::RequestConflict => Code::ChannelRequestConflict,
        ChannelError::HoldsIssues => Code::ChannelHoldsIssues,
        ChannelError::OwnerRequired => Code::OwnerRequired,
        ChannelError::ProfileNotUsable => Code::ProfileNotUsable,
        ChannelError::Storage => return Refused::Unknown(Code::ChannelStorageUnavailable),
        ChannelError::Unavailable
        | ChannelError::Folder(_)
        | ChannelError::ResourceNotFound
        | ChannelError::LimitReached
        | ChannelError::PlaceChanged
        | ChannelError::BoxNotFound
        | ChannelError::Copy(_) => return Refused::UnknownShared(SharedRefusal::Unavailable),
    })
}
