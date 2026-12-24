use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_contract_desk::methods::{
    TerminalAttach, TerminalDetach, TerminalFit, TerminalFocus, TerminalHistory, TerminalInput,
    TerminalList, TerminalRead,
};
use nessa_contract_desk::methods::{
    TerminalAttachError, TerminalDetachError, TerminalFitError, TerminalFocusError,
    TerminalHistoryError, TerminalInputError, TerminalListError, TerminalReadError,
};
use nessa_contract_desk::shapes::{
    TerminalDetachParams, TerminalHistoryParams, TerminalInputParams, TerminalListResult,
    TerminalReadParams, TerminalReadResult, TerminalViewParams,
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
impl Handle<TerminalList> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<TerminalListResult, Refused<TerminalListError>> {
        let terminals = self
            .on_its_link(caller, TerminalLink::list)
            .await
            .and_then(Result::ok)
            .ok_or(Refused::Because(TerminalListError::TerminalUnavailable))?;
        Ok(TerminalListResult {
            terminals: terminals.iter().map(summary).collect(),
        })
    }
}

#[async_trait]
impl Handle<TerminalAttach> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalAttachError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.attach(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalFocus> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalFocusError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.focus(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalFit> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalViewParams,
    ) -> Result<EmptyResult, Refused<TerminalFitError>> {
        let size = size(params.cols, params.rows)?;
        self.of_a_view(caller, move |link| {
            link.fit(&params.terminal_id, &params.view_id, size)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalDetach> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalDetachParams,
    ) -> Result<EmptyResult, Refused<TerminalDetachError>> {
        self.of_a_view(caller, move |link| {
            link.detach(&params.terminal_id, &params.view_id)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalInput> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalInputParams,
    ) -> Result<EmptyResult, Refused<TerminalInputError>> {
        let bytes = STANDARD
            .decode(&params.data)
            .map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
        self.of_a_view(caller, move |link| link.input(&params.terminal_id, bytes))
            .await
    }
}

#[async_trait]
impl Handle<TerminalHistory> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalHistoryParams,
    ) -> Result<EmptyResult, Refused<TerminalHistoryError>> {
        let count = params.count.min(MOST_ROWS) as u16;
        self.of_a_view(caller, move |link| {
            link.history(&params.terminal_id, &params.view_id, params.start, count)
        })
        .await
    }
}

#[async_trait]
impl Handle<TerminalRead> for TerminalsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: TerminalReadParams,
    ) -> Result<TerminalReadResult, Refused<TerminalReadError>> {
        let unavailable = Refused::Because(TerminalReadError::TerminalUnavailable);
        let link = self.link_of(caller).ok_or(unavailable)?;
        let owner = link.owner().clone();
        let count = usize::try_from(params.count).unwrap_or(MAX_READ_LINES);
        let text = read(&self.hub, owner, &params.terminal_id, params.start, count)
            .await
            .map_err(TerminalReadError::refused)?;
        Ok(TerminalReadResult {
            start: text.start,
            lines: text.lines,
            total: text.total,
        })
    }
}
