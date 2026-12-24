use std::collections::HashSet;

use base64::Engine as _;
use nessa_contract_cloud::methods;
use nessa_contract_cloud::shapes::{
    ArtifactCopy, CopiesErrorCode, CopiesFindParams, CopiesFindResult, CopiesListComputersParams,
    CopiesListComputersResult, CopiesListParams, CopiesListResult, CopiesReadParams,
    CopiesReadResult, CopiesStatus, CopyComputer, CopyRow,
};
use nessa_conversation::application::artifact_kind;
use nessa_conversation::library_wire::kind_told;
use nessa_copies::domain::MOST_FILE_BYTES;
use nessa_gateway_frame::Caller;
use nessa_product_values::{Method, NoParams, SharedRefusal};

use super::refusals::{not_changed, own, unknown, unread};
use super::shown::{artifact_state, status as status_told};
use super::{asked_right, is_artifact, is_computer, known_problem, CopiesArea};
use crate::methods::asked::is_a_cursor;
use crate::methods::its_person::NotAdmitted;
use crate::methods::refusal::Refusal;
use crate::nessa_cloud::copies::application::CopyKeeper;

const MAX_FOUND_COPIES: usize = 100;
const MAX_PAGE_ROWS: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WithNobodySignedIn {
    Answers,
    Refuses,
}

async fn reads<M: Method>(
    area: &CopiesArea,
    caller: &Caller,
    nobody: WithNobodySignedIn,
    read: impl AsyncFnOnce(&CopyKeeper) -> Result<M::Answer, Refusal>,
) -> Result<M::Answer, Refusal> {
    let keeper = area.keeper()?;
    let signed_in = &keeper.signed_in;
    let admitted = area.its_person.admits::<M>(caller.session(), signed_in);
    let pass = match admitted.await.map_err(|refusal| refusal.why) {
        Ok(holding) => Some(holding.pass().clone()),
        Err(NotAdmitted::NobodySignedIn) if nobody == WithNobodySignedIn::Answers => None,
        Err(why) => {
            let known = known_problem(why);
            return Err(known.map_or(Refusal::shared(SharedRefusal::NotAllowed), not_changed));
        }
    };
    let answer = read(keeper).await?;
    let is_still_so = match pass {
        Some(pass) => pass.still().is_ok(),
        None => signed_in.present().is_none() && !signed_in.is_ending(),
    };
    is_still_so
        .then_some(answer)
        .ok_or(own(CopiesErrorCode::CloudNotConnected))
}

pub(super) async fn status(
    area: &CopiesArea,
    caller: &Caller,
    _: NoParams,
) -> Result<CopiesStatus, Refusal> {
    let nobody = WithNobodySignedIn::Answers;
    reads::<methods::CopiesGetStatus>(area, caller, nobody, async |keeper| {
        let now = keeper.copies.status().await.map_err(unknown)?;
        Ok(status_told(now))
    })
    .await
}

pub(super) async fn computers(
    area: &CopiesArea,
    caller: &Caller,
    asked: CopiesListComputersParams,
) -> Result<CopiesListComputersResult, Refusal> {
    asked_right(is_a_cursor(asked.after.as_deref()))?;
    let nobody = WithNobodySignedIn::Refuses;
    reads::<methods::CopiesListComputers>(area, caller, nobody, async |keeper| {
        let reading = keeper.reader.reading().await.map_err(unread)?;
        let found = keeper.reader.computers(asked.after.as_deref()).await;
        let (found, next) = found.map_err(unread)?;
        whole_page(&found, next.as_deref())?;
        let devices: Vec<&str> = found.iter().map(|one| one.computer.as_str()).collect();
        let named = keeper.devices.named(&devices).await;
        keeper.reader.still(&reading).await.map_err(unread)?;
        let computers = found
            .iter()
            .zip(named)
            .map(|(one, named)| CopyComputer {
                computer_id: one.computer.clone(),
                name: named.name,
                copies: one.copies,
                last_copied_at_ms: None,
            })
            .collect();
        Ok(CopiesListComputersResult {
            items: computers,
            next,
        })
    })
    .await
}

pub(super) async fn list(
    area: &CopiesArea,
    caller: &Caller,
    asked: CopiesListParams,
) -> Result<CopiesListResult, Refusal> {
    asked_right(is_computer(&asked.computer_id) && is_a_cursor(asked.after.as_deref()))?;
    let nobody = WithNobodySignedIn::Refuses;
    reads::<methods::CopiesList>(area, caller, nobody, async |keeper| {
        let CopiesListParams {
            computer_id,
            after: cursor,
        } = asked;
        let found = keeper.reader.list(&computer_id, cursor.as_deref()).await;
        let found = found.map_err(unread)?;
        whole_page(&found.rows, found.next.as_deref())?;
        let copies = found
            .rows
            .into_iter()
            .map(|one| CopyRow {
                artifact_id: one.artifact,
                name: one.name,
                kind: kind_told(artifact_kind(&one.mime_type)),
                media_type: one.mime_type,
                size: one.bytes,
                version: one.version.into(),
                recorded_at_ms: one.recorded_at_ms,
                copied_at_ms: one.copied_at_ms,
            })
            .collect();
        Ok(CopiesListResult {
            items: copies,
            unreadable: found.unreadable.into(),
            next: found.next,
        })
    })
    .await
}

pub(super) async fn find(
    area: &CopiesArea,
    caller: &Caller,
    CopiesFindParams { artifact_ids }: CopiesFindParams,
) -> Result<CopiesFindResult, Refusal> {
    asked_right(
        (1..=MAX_FOUND_COPIES).contains(&artifact_ids.len())
            && artifact_ids.iter().collect::<HashSet<_>>().len() == artifact_ids.len()
            && artifact_ids.iter().all(|one| is_artifact(one)),
    )?;
    let nobody = WithNobodySignedIn::Answers;
    reads::<methods::CopiesFind>(area, caller, nobody, async |keeper| {
        let person = caller.principal().as_str();
        let found = keeper.copies.find(person, &artifact_ids).await;
        let copies = found
            .map_err(unknown)?
            .into_iter()
            .map(|(artifact_id, state)| ArtifactCopy {
                artifact_id,
                state: artifact_state(state),
            })
            .collect();
        Ok(CopiesFindResult { copies })
    })
    .await
}

pub(super) async fn read(
    area: &CopiesArea,
    caller: &Caller,
    asked: CopiesReadParams,
) -> Result<CopiesReadResult, Refusal> {
    let version = u32::try_from(asked.version).map_err(|_| Refusal::INVALID)?;
    asked_right(
        is_computer(&asked.computer_id)
            && is_artifact(&asked.artifact_id)
            && version > 0
            && asked.offset < MOST_FILE_BYTES,
    )?;
    let nobody = WithNobodySignedIn::Refuses;
    reads::<methods::CopiesRead>(area, caller, nobody, async |keeper| {
        let CopiesReadParams {
            computer_id,
            artifact_id,
            offset,
            ..
        } = &asked;
        let read = keeper
            .reader
            .read(computer_id, artifact_id, version, *offset);
        let read = read.await.map_err(unread)?;
        let data = base64::engine::general_purpose::STANDARD.encode(read);
        Ok(CopiesReadResult { data })
    })
    .await
}

fn whole_page<Row>(rows: &[Row], next: Option<&str>) -> Result<(), Refusal> {
    let is_whole = rows.len() <= MAX_PAGE_ROWS && is_a_cursor(next);
    is_whole
        .then_some(())
        .ok_or(own(CopiesErrorCode::CloudUnreachable))
}
