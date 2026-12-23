use async_trait::async_trait;
use nessa_contract_people::methods::{ShareChats, ShareList, ShareReceived};
use nessa_contract_people::methods::{ShareChatsError, ShareListError, ShareReceivedError};
use nessa_contract_people::shapes::{
    ShareChatsParams, ShareChatsResult, ShareListParams, ShareListResult, ShareReceivedCursor,
    ShareReceivedParams, ShareReceivedResult, ShareView,
};
use nessa_conversation::application::{ReceivedCursor, ResourceShare, MAX_RECEIVED_PAGE};
use nessa_gateway_frame::{Caller, Handle, Refused};

use super::refusals::FromShares;
use super::wire::{resource, resource_ref, subject, subject_ref, view};
use super::{acts_for, NotShared, SharingArea, WorkShares};

#[async_trait]
impl Handle<ShareList> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareListParams,
    ) -> Result<ShareListResult, Refused<ShareListError>> {
        let (kind, id) = resource(params.resource)?;
        let work = self.shares()?;
        let shares = work.on(caller, kind, id).await;
        let shares = shares.map_err(ShareListError::asked)?;
        let views = views(work, &shares, None).await;
        Ok(ShareListResult {
            shares: views.map_err(ShareListError::asked)?,
            server_now_ms: self.clock.unix_milliseconds(),
        })
    }
}

#[async_trait]
impl Handle<ShareReceived> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareReceivedParams,
    ) -> Result<ShareReceivedResult, Refused<ShareReceivedError>> {
        let after = params.cursor.map(|cursor| {
            let subject = subject(&cursor.subject)?;
            let (kind, id) = resource(cursor.resource)?;
            Ok(ReceivedCursor { kind, id, subject })
        });
        let after = after.transpose()?;
        let now = self.clock.unix_milliseconds();
        let work = self.shares()?;
        let shares = work.received(caller, acts_for(caller), after).await;
        let shares = shares.map_err(ShareReceivedError::asked)?;
        let last = shares.last().filter(|_| shares.len() == MAX_RECEIVED_PAGE);
        let next = last.map(|last| ShareReceivedCursor {
            resource: resource_ref(last.target.kind, &last.target.id),
            subject: subject_ref(&last.subject),
        });
        let views = views(work, &shares, Some(now)).await;
        Ok(ShareReceivedResult {
            shares: views.map_err(ShareReceivedError::asked)?,
            next,
            server_now_ms: now,
        })
    }
}

#[async_trait]
impl Handle<ShareChats> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ShareChatsParams,
    ) -> Result<ShareChatsResult, Refused<ShareChatsError>> {
        let chats = self.chats.as_deref();
        let chats = chats.ok_or(Refused::Because(ShareChatsError::UNAVAILABLE))?;
        let chats = chats.in_project(caller, &params.channel_id).await;
        chats.map_err(ShareChatsError::asked)
    }
}

async fn views(
    work: &dyn WorkShares,
    shares: &[ResourceShare],
    now: Option<u64>,
) -> Result<Vec<ShareView>, NotShared> {
    let mut views = Vec::with_capacity(shares.len());
    for share in shares {
        let ends = now.zip(share.ends_at_ms);
        let opened = if ends.is_some_and(|(now, ends)| ends <= now) {
            None
        } else {
            work.work(&share.target).await?
        };
        views.push(view(share, opened));
    }
    Ok(views)
}
