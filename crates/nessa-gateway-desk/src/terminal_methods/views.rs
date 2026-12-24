use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_contract_desk::methods::{
    TerminalsAttach, TerminalsDetach, TerminalsFit, TerminalsFocus, TerminalsGetHistory,
    TerminalsGetText, TerminalsList, TerminalsWrite,
};
use nessa_contract_desk::methods::{
    TerminalsAttachError, TerminalsDetachError, TerminalsFitError, TerminalsFocusError,
    TerminalsGetHistoryError, TerminalsGetTextError, TerminalsListError, TerminalsWriteError,
};
use nessa_contract_desk::shapes::{
    TerminalViewParams, TerminalsDetachParams, TerminalsGetHistoryParams, TerminalsGetTextParams,
    TerminalsGetTextResult, TerminalsListResult, TerminalsWriteParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};

use super::refusals::OfAView;
use super::shapes::{size, summary};
use super::TerminalsArea;
use crate::terminal::{read, TerminalError, TerminalLink, MAX_READ_LINES};

const MOST_ROWS: u64 = 500;

impl TerminalsArea {
    async fn of_a_view<E: OfAView>(
        &self,
        caller: &Caller,
        work: impl FnOnce(&TerminalLink) -> Result<(), TerminalError> + Send + 'static,
    ) -> Result<EmptyResult, Refused<E>> {
        self.on_its_link(caller, work)
            .await
            .ok_or(Refused::Because(E::UNAVAILABLE))?
            .map_err(E::refused)?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<TerminalsList> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<TerminalsListResult, Refused<TerminalsListError>> {
        let terminals = self
            .on_its_link(caller, TerminalLink::list)
            .await
            .and_then(Result::ok)
            .ok_or(Refused::Because(TerminalsListError::Unavailable))?;
        Ok(TerminalsListResult {
            items: terminals.iter().map(summary).collect(),
        })
    }
}

#[async_trait]
impl Handle<TerminalsAttach> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalsAttachError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.attach(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalsFocus> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalsFocusError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.focus(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalsFit> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalsFitError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.fit(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalsDetach> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsDetachParams,
    ) -> Result<EmptyResult, Refused<TerminalsDetachError>> {
        self.of_a_view(caller, move |link| {
            link.detach(&params.terminal_id, &params.view_id)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalsWrite> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsWriteParams,
    ) -> Result<EmptyResult, Refused<TerminalsWriteError>> {
        let bytes = STANDARD
            .decode(&params.data)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.of_a_view(caller, move |link| link.input(&params.terminal_id, bytes))
            .await
    }
}

#[async_trait]
impl Handle<TerminalsGetHistory> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsGetHistoryParams,
    ) -> Result<EmptyResult, Refused<TerminalsGetHistoryError>> {
        let count = params.count.min(MOST_ROWS) as u16;
        self.of_a_view(caller, move |link| {
            link.history(&params.terminal_id, &params.view_id, params.start, count)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalsGetText> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalsGetTextParams,
    ) -> Result<TerminalsGetTextResult, Refused<TerminalsGetTextError>> {
        let unavailable = Refused::Because(TerminalsGetTextError::Unavailable);
        let link = self.link_of(caller).ok_or(unavailable)?;
        let owner = link.owner().clone();
        let count = usize::try_from(params.count).unwrap_or(MAX_READ_LINES);
        let text = read(&self.hub, owner, &params.terminal_id, params.start, count)
            .await
            .map_err(TerminalsGetTextError::refused)?;
        Ok(TerminalsGetTextResult {
            start: text.start,
            lines: text.lines,
            total: text.total,
        })
    }
}
