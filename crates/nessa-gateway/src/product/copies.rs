use std::collections::HashSet;
use std::sync::Arc;

use crate::product::method_list::{action_for_method, ProductMethod};
use base64::Engine as _;
use nessa_account_key::application::{Holding, Over};
use nessa_account_key::domain::has_hex;
use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_cloud_sealing::DEVICE_PREFIX;
use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use nessa_contract_cloud::shapes::{
    ArtifactCopy, ArtifactCopyState, CopiesChangeResult, CopiesComputersResult, CopiesErrorCode,
    CopiesFindParams, CopiesFindResult, CopiesListParams, CopiesListResult, CopiesReadParams,
    CopiesReadResult, CopiesState, CopiesStatus, CopyComputer, CopyRow,
};
use nessa_conversation::application::artifact_kind;
use nessa_conversation::library_wire::kind_told;
use nessa_copies::application::{
    ArtifactCopyState as CopyState, ChangeProblem, Copies, CopiesState as State,
    CopiesStatus as Status, ReadProblem, StatusProblem,
};
use nessa_copies::domain::{ByPerson, MOST_FILE_BYTES};
use nessa_product_values::NoParams;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_telemetry::Run;
use serde::Serialize;

use super::{
    account_key::{a_token, MOST_CURSOR_BYTES},
    cloud_account::{admits_its_person, NotAdmitted, Refusal, Refused},
    cloud_params::cloud_params,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::nessa_cloud::copies::application::CopyKeeper;

const MAX_FOUND_COPIES: usize = 100;
const MAX_PAGE_ROWS: usize = 50;

type Answered = Result<OutgoingMessage, CopiesErrorCode>;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let id = frame.id.clone();
    match answer(state, session, frame).await {
        Ok(response) => response,
        Err(Refused::Known(code)) => failure(&id, code.as_str()),
        Err(Refused::SomebodyElses) => failure(&id, "forbidden"),
    }
}

async fn its_person(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    keeper: &CopyKeeper,
    method: ProductMethod,
    asked: &Asked,
) -> Result<Option<Arc<Holding>>, Refused<CopiesErrorCode>> {
    let action = action_for_method(method.as_str()).ok_or(CopiesErrorCode::InvalidRequest)?;
    let Refusal { why, of } =
        match admits_its_person(state, session, &keeper.signed_in, action).await {
            Ok(holding) => return Ok(Some(holding)),
            Err(refusal) => refusal,
        };
    let known = match why {
        NotAdmitted::NobodySignedIn if matches!(asked, Asked::Status | Asked::Find(_)) => {
            return Ok(None);
        }
        NotAdmitted::NobodySignedIn | NotAdmitted::SigningOut => Some(ChangeProblem::NotConnected),
        NotAdmitted::VaultLocked => Some(ChangeProblem::VaultLocked),
        NotAdmitted::StorageUnavailable => Some(ChangeProblem::StorageUnavailable),
        NotAdmitted::SomebodyElses => None,
    };
    if let Asked::Change(_, change) = asked {
        let cause = known.map_or("forbidden", ChangeProblem::cause);
        let account = of.map(|of| of.account);
        records_refusal(keeper, person(session), account, change, cause).await;
    }
    Err(known.map_or(Refused::SomebodyElses, |problem| refused(problem).into()))
}

async fn answer(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> Result<OutgoingMessage, Refused<CopiesErrorCode>> {
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let params = CopiesParams::read(&method, params).ok_or(CopiesErrorCode::InvalidRequest)?;
    let method = ProductMethod::parse(&method).ok_or(CopiesErrorCode::InvalidRequest)?;
    let asked = asked(params)?;
    let accounts = &state.accounts;
    let keeper = accounts.copies.as_ref().ok_or(match accounts.nessa_cloud {
        Some(_) => CopiesErrorCode::CopiesStorageUnavailable,
        None => CopiesErrorCode::NessaCloudNotConfigured,
    })?;
    let holding = its_person(state, session, keeper, method, &asked).await?;
    let pass = holding.as_ref().map(|holding| holding.pass().clone());
    let holding = holding.filter(|_| matches!(asked, Asked::Change(..)));
    let answered = match asked {
        Asked::Status => {
            let now = keeper.copies.status().await.map_err(unknown)?;
            Ok(success(&id, &status(now)))
        }
        Asked::Change(request_id, change) => {
            let by = person(session);
            let changed = makes(keeper, by, holding, request_id.clone(), change).await?;
            let status = status(changed);
            return Ok(success(&id, &CopiesChangeResult { request_id, status }));
        }
        Asked::Computers(after) => computers(keeper, after, &id).await,
        Asked::List(asked) => list(keeper, asked, &id).await,
        Asked::Find(artifacts) => find(keeper, session, &artifacts, &id).await,
        Asked::Read(asked) => read(keeper, asked, &id).await,
    }?;
    let is_still_so = match pass {
        Some(pass) => pass.still().is_ok(),
        None => keeper.signed_in.present().is_none() && !keeper.signed_in.is_ending(),
    };
    if is_still_so {
        Ok(answered)
    } else {
        Err(CopiesErrorCode::NessaCloudNotConnected.into())
    }
}

cloud_params! {
    CopiesParams:
    Status = CopiesStatus,
    Set = CopiesSet,
    SetArtifact = CopiesSetArtifact,
    Computers = CopiesComputers,
    List = CopiesList,
    Find = CopiesFind,
    Read = CopiesRead,
}

enum Change {
    Turn { on: bool },
    Include { artifact: String, copy: bool },
}

enum Asked {
    Status,
    Change(String, Change),
    Computers(Option<String>),
    List(CopiesListParams),
    Find(Vec<String>),
    Read(CopiesReadParams),
}

fn asked(params: CopiesParams) -> Result<Asked, CopiesErrorCode> {
    let asked = match params {
        CopiesParams::Status(NoParams {}) => Some(Asked::Status),
        CopiesParams::Set(asked) => {
            let change = Change::Turn { on: asked.on };
            fits(&asked.request_id).then_some(Asked::Change(asked.request_id, change))
        }
        CopiesParams::SetArtifact(asked) => {
            let is_right = fits(&asked.request_id) && is_artifact(&asked.artifact_id);
            let change = Change::Include {
                artifact: asked.artifact_id,
                copy: asked.copy,
            };
            is_right.then_some(Asked::Change(asked.request_id, change))
        }
        CopiesParams::Computers(asked) => {
            is_cursor(asked.cursor.as_ref()).then_some(Asked::Computers(asked.cursor))
        }
        CopiesParams::List(asked) => (is_computer(&asked.computer_id)
            && is_cursor(asked.cursor.as_ref()))
        .then_some(Asked::List(asked)),
        CopiesParams::Find(CopiesFindParams { artifact_ids }) => ((1..=MAX_FOUND_COPIES)
            .contains(&artifact_ids.len())
            && artifact_ids.iter().collect::<HashSet<_>>().len() == artifact_ids.len()
            && artifact_ids.iter().all(|one| is_artifact(one)))
        .then_some(Asked::Find(artifact_ids)),
        CopiesParams::Read(asked) => (is_computer(&asked.computer_id)
            && is_artifact(&asked.artifact_id)
            && asked.version > 0
            && asked.offset < MOST_FILE_BYTES)
            .then_some(Asked::Read(asked)),
    };
    asked.ok_or(CopiesErrorCode::InvalidRequest)
}

fn fits(request: &str) -> bool {
    !request.is_empty() && request.len() <= MAX_CLOUD_REQUEST_ID_BYTES
}

fn is_artifact(id: &str) -> bool {
    ArtifactId::read(id).is_some_and(|read| read.to_string() == id)
}

fn is_computer(id: &str) -> bool {
    has_hex(id, DEVICE_PREFIX, 32)
}

fn is_cursor(cursor: Option<&String>) -> bool {
    cursor.is_none_or(|cursor| a_token(cursor.clone(), MOST_CURSOR_BYTES).is_some())
}

fn person(session: &AuthenticatedSession) -> ByPerson {
    let context = session.context();
    ByPerson {
        organization: context.organization_id().as_str().to_owned(),
        principal: context.principal_id().as_str().to_owned(),
        credential: context.credential_id().as_str().to_owned(),
        account: None,
    }
}

async fn records_refusal(
    keeper: &CopyKeeper,
    by: ByPerson,
    account: Option<String>,
    change: &Change,
    cause: &'static str,
) {
    let (artifact, asked) = match change {
        Change::Turn { on } => (None, Copies::asked_to_turn(*on)),
        Change::Include { artifact, copy } => {
            (Some(artifact.clone()), Copies::asked_to_include(*copy))
        }
    };
    let copies = keeper.copies.clone();
    let recording = tokio::spawn(Run::here().carry(async move {
        copies.refused(by, account, artifact, asked, cause).await;
    }));
    if recording.await.is_err() {
        tracing::warn!("cloud copies: a refusal was not recorded");
    }
}

async fn makes(
    keeper: &Arc<CopyKeeper>,
    by: ByPerson,
    holding: Option<Arc<Holding>>,
    request: String,
    change: Change,
) -> Result<Status, CopiesErrorCode> {
    let copies = keeper.copies.clone();
    let holding = holding.ok_or(CopiesErrorCode::NessaCloudNotConnected)?;
    let changing = tokio::spawn(Run::here().carry(async move {
        let by = ByPerson {
            account: Some(holding.pass().session().account.clone()),
            ..by
        };
        let changed = match change {
            Change::Turn { on } => copies.set(by, &request, on).await,
            Change::Include { artifact, copy } => {
                copies.set_artifact(by, &request, &artifact, copy).await
            }
        };
        (changed, holding.still())
    }));
    let (changed, still) = changing
        .await
        .map_err(|_| CopiesErrorCode::CopiesStorageUnavailable)?;
    still.map_err(|over| match over {
        Over::VaultLocked => CopiesErrorCode::VaultLocked,
        Over::SignedOut => CopiesErrorCode::NessaCloudNotConnected,
    })?;
    changed.map_err(refused)
}

async fn computers(keeper: &CopyKeeper, after: Option<String>, id: &str) -> Answered {
    let reading = keeper.reader.reading().await.map_err(unread)?;
    let found = keeper.reader.computers(after.as_deref()).await;
    let (found, next) = found.map_err(unread)?;
    whole_page(&found)?;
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
            last_copied_at: None,
        })
        .collect();
    answers(id, next, |next| CopiesComputersResult { computers, next })
}

async fn list(keeper: &CopyKeeper, asked: CopiesListParams, id: &str) -> Answered {
    let CopiesListParams {
        computer_id,
        cursor,
    } = asked;
    let found = keeper.reader.list(&computer_id, cursor.as_deref()).await;
    let found = found.map_err(unread)?;
    whole_page(&found.rows)?;
    let copies = found
        .rows
        .into_iter()
        .map(|one| CopyRow {
            artifact_id: one.artifact,
            name: one.name,
            kind: kind_told(artifact_kind(&one.mime_type)),
            mime_type: one.mime_type,
            size: one.bytes,
            version: one.version.into(),
            recorded_at: one.recorded_at_ms,
            copied_at: one.copied_at_ms,
        })
        .collect();
    let unreadable = found.unreadable.into();
    answers(id, found.next, |next| CopiesListResult {
        copies,
        unreadable,
        next,
    })
}

fn whole_page<Row>(rows: &[Row]) -> Result<(), CopiesErrorCode> {
    let fits = rows.len() <= MAX_PAGE_ROWS;
    fits.then_some(())
        .ok_or(CopiesErrorCode::NessaCloudUpstreamUnavailable)
}

fn answers<Page: Serialize>(
    id: &str,
    next: Option<String>,
    page: impl FnOnce(Option<String>) -> Page,
) -> Answered {
    if is_cursor(next.as_ref()) {
        Ok(success(id, &page(next)))
    } else {
        Err(CopiesErrorCode::NessaCloudUpstreamUnavailable)
    }
}

async fn find(
    keeper: &CopyKeeper,
    session: &AuthenticatedSession,
    artifacts: &[String],
    id: &str,
) -> Answered {
    let person = session.context().principal_id().as_str();
    let found = keeper.copies.find(person, artifacts).await;
    let copies = found
        .map_err(unknown)?
        .into_iter()
        .map(|(artifact_id, state)| ArtifactCopy {
            artifact_id,
            state: artifact_state(state),
        })
        .collect();
    Ok(success(id, &CopiesFindResult { copies }))
}

async fn read(keeper: &CopyKeeper, asked: CopiesReadParams, id: &str) -> Answered {
    let version = u32::try_from(asked.version).map_err(|_| CopiesErrorCode::InvalidRequest)?;
    let read = keeper
        .reader
        .read(
            &asked.computer_id,
            &asked.artifact_id,
            version,
            asked.offset,
        )
        .await
        .map_err(unread)?;
    let data = base64::engine::general_purpose::STANDARD.encode(read);
    Ok(success(id, &CopiesReadResult { data }))
}

fn status(now: Status) -> CopiesStatus {
    CopiesStatus {
        state: match now.state {
            State::Off => CopiesState::Off,
            State::Starting => CopiesState::Starting,
            State::Copying => CopiesState::Copying,
            State::UpToDate => CopiesState::UpToDate,
            State::Waiting => CopiesState::Waiting,
            State::Full => CopiesState::Full,
            State::Stopping => CopiesState::Stopping,
        },
        waiting: now.waiting,
        copied: now.copied,
        only_here: now.only_here,
        failed: now.failed,
        last_copied_at: now.last_copied_at_ms,
    }
}

fn artifact_state(state: CopyState) -> ArtifactCopyState {
    match state {
        CopyState::Off => ArtifactCopyState::Off,
        CopyState::OnlyHere => ArtifactCopyState::OnlyHere,
        CopyState::Waiting => ArtifactCopyState::Waiting,
        CopyState::Copied => ArtifactCopyState::Copied,
        CopyState::Failed => ArtifactCopyState::Failed,
        CopyState::NotCopyable => ArtifactCopyState::NotCopyable,
    }
}

fn unknown(problem: StatusProblem) -> CopiesErrorCode {
    match problem {
        StatusProblem::VaultLocked => CopiesErrorCode::VaultLocked,
        StatusProblem::StorageUnavailable => CopiesErrorCode::CopiesStorageUnavailable,
    }
}

fn refused(problem: ChangeProblem) -> CopiesErrorCode {
    use CopiesErrorCode as Code;
    match problem {
        ChangeProblem::VaultLocked => Code::VaultLocked,
        ChangeProblem::NotConnected => Code::NessaCloudNotConnected,
        ChangeProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ChangeProblem::CloudUnavailable => Code::NessaCloudUpstreamUnavailable,
        ChangeProblem::ArtifactNotFound => Code::ArtifactNotFound,
        ChangeProblem::NotCopyable => Code::NotCopyable,
        ChangeProblem::RequestReused => Code::RequestConflict,
        ChangeProblem::StorageUnavailable => Code::CopiesStorageUnavailable,
    }
}

fn unread(problem: ReadProblem) -> CopiesErrorCode {
    use CopiesErrorCode as Code;
    match problem {
        ReadProblem::VaultLocked => Code::VaultLocked,
        ReadProblem::NotConnected => Code::NessaCloudNotConnected,
        ReadProblem::AccountKeyMissing => Code::AccountKeyMissing,
        ReadProblem::CloudUnavailable => Code::NessaCloudUpstreamUnavailable,
        ReadProblem::ComputerNotFound => Code::ComputerNotFound,
        ReadProblem::CopyNotFound => Code::CopyNotFound,
        ReadProblem::Unreadable => Code::CopyUnreadable,
        ReadProblem::InvalidRequest => Code::InvalidRequest,
        ReadProblem::StorageUnavailable => Code::CopiesStorageUnavailable,
    }
}
