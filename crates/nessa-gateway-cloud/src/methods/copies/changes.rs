use std::sync::Arc;

use nessa_account_key::application::{Holding, Over};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_cloud::limits::MAX_CLOUD_REQUEST_ID_BYTES;
use nessa_contract_cloud::methods::{CopiesSet, CopiesSetArtifact};
use nessa_contract_cloud::shapes::{
    CopiesChangeResult, CopiesErrorCode, CopiesSetArtifactParams, CopiesSetParams,
};
use nessa_copies::application::{ChangeProblem, Copies};
use nessa_copies::domain::ByPerson;
use nessa_gateway_frame::Caller;
use nessa_product_values::{Method, SharedRefusal};
use nessa_telemetry::Run;

use super::refusals::{may_be_done, not_changed, own};
use super::shown::status;
use super::{asked_right, is_artifact, known_problem, CopiesArea};
use crate::methods::its_person;
use crate::methods::refusal::Refusal;
use crate::nessa_cloud::copies::application::CopyKeeper;

enum Change {
    Turn { on: bool },
    Include { artifact: String, copy: bool },
}

pub(super) async fn set(
    area: &CopiesArea,
    caller: &Caller,
    asked: CopiesSetParams,
) -> Result<CopiesChangeResult, Refusal> {
    let change = Change::Turn { on: asked.on };
    asked_right(fits(&asked.request_id))?;
    changes::<CopiesSet>(area, caller, asked.request_id, change).await
}

pub(super) async fn set_artifact(
    area: &CopiesArea,
    caller: &Caller,
    asked: CopiesSetArtifactParams,
) -> Result<CopiesChangeResult, Refusal> {
    asked_right(fits(&asked.request_id) && is_artifact(&asked.artifact_id))?;
    let change = Change::Include {
        artifact: asked.artifact_id,
        copy: asked.copy,
    };
    changes::<CopiesSetArtifact>(area, caller, asked.request_id, change).await
}

fn fits(request: &str) -> bool {
    !request.is_empty() && request.len() <= MAX_CLOUD_REQUEST_ID_BYTES
}

async fn changes<M: Method>(
    area: &CopiesArea,
    caller: &Caller,
    request_id: String,
    change: Change,
) -> Result<CopiesChangeResult, Refusal> {
    let keeper = area.keeper()?;
    let holding = its_person::<M>(area, caller, keeper, &change).await?;
    let by = person(caller.session());
    makes(keeper, by, holding, request_id, change).await
}

async fn its_person<M: Method>(
    area: &CopiesArea,
    caller: &Caller,
    keeper: &CopyKeeper,
    change: &Change,
) -> Result<Arc<Holding>, Refusal> {
    let admitted = area
        .its_person
        .admits::<M>(caller.session(), &keeper.signed_in);
    let its_person::Refusal { why, of } = match admitted.await {
        Ok(holding) => return Ok(holding),
        Err(refusal) => refusal,
    };
    let known = known_problem(why);
    let cause = known.map_or("forbidden", ChangeProblem::cause);
    let account = of.map(|of| of.account);
    records_refusal(keeper, person(caller.session()), account, change, cause).await;
    Err(known.map_or(Refusal::shared(SharedRefusal::NotAllowed), not_changed))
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
    holding: Arc<Holding>,
    request_id: String,
    change: Change,
) -> Result<CopiesChangeResult, Refusal> {
    let copies = keeper.copies.clone();
    let request = request_id.clone();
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
        .map_err(|_| own(CopiesErrorCode::CopiesStorageUnavailable).perhaps_done())?;
    let changed = changed.map_err(|problem| {
        let refusal = not_changed(problem);
        if may_be_done(&problem) {
            refusal.perhaps_done()
        } else {
            refusal
        }
    });
    still.map_err(|over| {
        let refusal = own(match over {
            Over::VaultLocked => CopiesErrorCode::VaultLocked,
            Over::SignedOut => CopiesErrorCode::NessaCloudNotConnected,
        });
        match &changed {
            Err(why) if why.is_sure() => refusal,
            _ => refusal.perhaps_done(),
        }
    })?;
    Ok(CopiesChangeResult {
        request_id,
        status: status(changed?),
    })
}
