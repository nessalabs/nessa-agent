use std::sync::Arc;

use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use nessa_contract_desk::methods::{
    LocalPagesRead, LocalPagesReadError, LocalPagesRequest, LocalPagesRequestError,
};
use nessa_contract_desk::shapes::{
    LocalPagesReadParams, LocalPagesReadResult, LocalPagesRequestParams, LocalPagesRequestResult,
};
use nessa_gateway_frame::{
    Caller, Handle, OnConnection, Opened, PerConnection, Refused, Routes, UntilItEnds,
};
use nessa_local_pages::{Answers, LocalPages, NoAnswer, NoPart, PageRequest, RoomForAnswers};
use nessa_product_values::{SharedRefusal, MAX_REQUEST_ID_BYTES};
use uuid::Uuid;

use crate::{NoPlace, StartsIn, TerminalPlaces};

pub struct LocalPagesArea {
    pages: Arc<dyn LocalPages>,
    places: Arc<dyn TerminalPlaces>,
    room: RoomForAnswers,
    answers: PerConnection<Answers>,
}

impl LocalPagesArea {
    pub fn new(pages: Arc<dyn LocalPages>, places: Arc<dyn TerminalPlaces>) -> Arc<Self> {
        Arc::new(Self {
            pages,
            places,
            room: RoomForAnswers::default(),
            answers: PerConnection::default(),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<LocalPagesRequest, _>(self)
            .on::<LocalPagesRead, _>(self)
    }
}

impl OnConnection for LocalPagesArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let (answers, open) = Answers::of_a_connection(self.room.clone());
        Box::new((open, self.answers.keep(connection.id, answers)))
    }
}

type NotAsked = Refused<LocalPagesRequestError>;

#[async_trait]
impl Handle<LocalPagesRequest> for LocalPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: LocalPagesRequestParams,
    ) -> Result<LocalPagesRequestResult, NotAsked> {
        let answers = self.answers.find(caller.connection());
        let answers = answers.ok_or(Refused::Shared(SharedRefusal::NotSupported))?;
        let (request_id, project) = (params.request_id.clone(), params.project_id.clone());
        if !(1..=MAX_REQUEST_ID_BYTES).contains(&request_id.len()) {
            return Err(Refused::Shared(SharedRefusal::InvalidRequest));
        }
        let request =
            PageRequest::read(params).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.places
            .folder(
                caller,
                &request_id,
                StartsIn::Channel(Some(project.clone())),
            )
            .await
            .map_err(not_in_this_project)?;
        let place = answers.while_open(answers.place()).await.flatten();
        let place = place.ok_or(Refused::Shared(SharedRefusal::Busy))?;
        let (port, method) = (request.port(), request.method().clone());
        let left_out = request.left_out().to_vec();
        let asked = answers.while_open(self.pages.ask(request)).await;
        let answered = asked.unwrap_or(Err(NoAnswer::CallerLeft));
        tracing::info!(
            principal = %caller.principal().as_str(),
            credential = %caller.credential().as_str(),
            ?request_id,
            channel_id = %project,
            port,
            %method,
            status = answered.as_ref().ok().map(|page| page.status().as_u16()),
            refused = answered.as_ref().err().map(tracing::field::debug),
            "page of this computer asked"
        );
        let page = answered.map_err(not_answered)?;
        let headers = page.told_headers();
        let (status, truncated) = (page.status(), page.truncated());
        let parts = page.into_parts(&headers, &left_out);
        let answer_id = answers.keep(&parts, place).map(|id| id.to_string());
        Ok(LocalPagesRequestResult {
            status: status.as_u16().into(),
            headers,
            size: parts.size() as u64,
            truncated,
            body: STANDARD.encode(parts.first()),
            answer_id,
            left_out,
        })
    }
}

#[async_trait]
impl Handle<LocalPagesRead> for LocalPagesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: LocalPagesReadParams,
    ) -> Result<LocalPagesReadResult, Refused<LocalPagesReadError>> {
        let unreadable = Refused::Shared(SharedRefusal::InvalidRequest);
        let id = Uuid::try_parse(&params.answer_id).map_err(|_| unreadable.clone())?;
        let start = usize::try_from(params.offset).map_err(|_| unreadable.clone())?;
        let gone = Refused::Because(LocalPagesReadError::LocalPageAnswerGone);
        let answers = self.answers.find(caller.connection());
        let part = answers.ok_or(gone.clone())?.part(id, start);
        Ok(LocalPagesReadResult {
            body: STANDARD.encode(part.map_err(|why| match why {
                NoPart::Gone => gone,
                NoPart::NotAPart => unreadable,
            })?),
        })
    }
}

fn not_in_this_project(why: NoPlace) -> NotAsked {
    match why {
        NoPlace::Unreadable => Refused::Shared(SharedRefusal::InvalidRequest),
        NoPlace::ChannelNotFound | NoPlace::ConversationNotFound => {
            Refused::Because(LocalPagesRequestError::ProjectNotFound)
        }
        NoPlace::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
    }
}

fn not_answered(why: NoAnswer) -> NotAsked {
    use LocalPagesRequestError as Code;
    match why {
        NoAnswer::OwnPort => Refused::Because(Code::LocalPagePortRefused),
        NoAnswer::CannotTellOwnPorts => Refused::Shared(SharedRefusal::Unavailable),
        NoAnswer::NothingThere => Refused::Because(Code::LocalPageUnreachable),
        NoAnswer::NoConnectionInTime => Refused::Because(Code::LocalPageTimeout),
        NoAnswer::BrokeOff => Refused::Unknown(Code::LocalPageUnreachable),
        NoAnswer::CallerLeft => Refused::UnknownShared(SharedRefusal::Unavailable),
        NoAnswer::TookTooLong => Refused::Unknown(Code::LocalPageTimeout),
    }
}
