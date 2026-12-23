use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_compute::domain::{
    Command, ComputeCloud as Cloud, ComputeError, Group, GroupName, GroupRequest, JobName,
    JobState, Kept, Machine, MachineState, NameError, Offer, Price, Refusal, Regions,
    LARGEST_GROUP,
};
use nessa_contract_machines::shapes::{
    ComputeAccount, ComputeAccounts, ComputeAddress, ComputeAddresses, ComputeCloud,
    ComputeCloudParams, ComputeConnectParams, ComputeDisconnectParams, ComputeErrorCode,
    ComputeGroup, ComputeGroupParams, ComputeGroupSummary, ComputeGroups, ComputeJobParams,
    ComputeJobRead, ComputeJobState, ComputeMachine, ComputeMachineState, ComputeOffer,
    ComputeOffers, ComputePrice, ComputePrices, ComputeReadJobParams, ComputeRunParams,
    ComputeRunResult, ComputeStartJobParams, ComputeStartParams, ComputeStopResult,
};
use nessa_product_values::{limits::MAX_PAYLOAD_BYTES, shapes::EmptyResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use super::{
    socket::{bounded_success, failure},
    state::ProductRouteState,
};
use nessa_gateway_machines::compute::application::{
    ComputeDesk, DeskError, Initiator, OfferedKey, Place,
};

const MOST_STDOUT: usize = 24 * 1024;
const MOST_STDERR: usize = 12 * 1024;
const MOST_LIST_BYTES: usize = MAX_PAYLOAD_BYTES as usize - 8 * 1024;
const MOST_INPUT: usize = 24 * 1024;
const LONGEST_COMMAND_SCRIPT: usize = 16 * 1024;
const LONGEST_JOB_SCRIPT: usize = 32 * 1024;
const LONGEST_SHAPE: usize = 128;
const LONGEST_REGION: usize = 64;
const LONGEST_IMAGE: usize = 256;
const _: () = assert!((MOST_STDOUT + MOST_STDERR) * 4 / 3 < MOST_LIST_BYTES);
const _: () = assert!(LONGEST_COMMAND_SCRIPT + MOST_INPUT * 4 / 3 < MOST_LIST_BYTES);
const MOST_DETAIL: usize = 600;

enum Refused {
    Invalid,
    Desk(DeskError),
}

impl<T: Into<DeskError>> From<T> for Refused {
    fn from(error: T) -> Self {
        Self::Desk(error.into())
    }
}

type Answer = Result<OutgoingMessage, Refused>;

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(desk) = state.machines.compute.clone() else {
        return failure(&frame.id, ComputeErrorCode::ComputeNotConfigured.as_str());
    };
    let by = session.context().principal_id().as_str().to_owned();
    let id = frame.id.clone();
    let served = nessa_telemetry::spawn(async move { serve(&desk, frame, by).await }).await;
    match served {
        Ok(Ok(answered)) => answered,
        Ok(Err(Refused::Invalid)) => failure(&id, "invalid_request"),
        Ok(Err(Refused::Desk(error))) => refused(&id, &error),
        Err(_) => failure(&id, "internal_error"),
    }
}

async fn serve(desk: &ComputeDesk, frame: RequestFrame, principal: String) -> Answer {
    let RequestFrame {
        id, method, params, ..
    } = frame;
    let id = id.as_str();
    let by = Initiator::Person(principal.clone());
    match method.as_str() {
        "compute.accounts" => {
            if params != json!({}) {
                return Err(Refused::Invalid);
            }
            accounts(id, desk).await
        }
        "compute.connect" => {
            let ask: ComputeConnectParams = read(params)?;
            let offered = OfferedKey {
                id: ask.key_id.map(token).transpose()?,
                key: token(ask.key)?,
            };
            let cloud = cloud_of(ask.cloud);
            if offered.id.is_some() != (cloud == Cloud::Modal) {
                return Err(Refused::Invalid);
            }
            desk.connect(cloud, offered, &principal).await?;
            accounts(id, desk).await
        }
        "compute.disconnect" => {
            let ask: ComputeDisconnectParams = read(params)?;
            let leave_machines = ask.leave_machines.unwrap_or(false);
            desk.disconnect(cloud_of(ask.cloud), leave_machines, &principal)
                .await?;
            accounts(id, desk).await
        }
        "compute.prices" => {
            if params != json!({}) {
                return Err(Refused::Invalid);
            }
            let list = desk.prices().await;
            let checked_on = list.as_ref().map(|list| list.checked_on().to_owned());
            let prices = list.as_ref().map(|list| list.prices()).unwrap_or_default();
            let (prices, complete) = fitting(prices.iter().cloned().map(wire_price));
            answer(
                id,
                ComputePrices {
                    checked_on,
                    prices,
                    complete,
                },
            )
        }
        "compute.offers" => {
            let ask: ComputeCloudParams = read(params)?;
            let offers = desk.offers(cloud_of(ask.cloud)).await?;
            let (offers, complete) = fitting(offers.into_iter().map(wire_offer));
            answer(id, ComputeOffers { offers, complete })
        }
        "compute.groups" => {
            let ask: ComputeCloudParams = read(params)?;
            let groups = desk.groups(cloud_of(ask.cloud)).await?;
            let (groups, complete) = fitting(groups.iter().map(wire_summary));
            answer(id, ComputeGroups { groups, complete })
        }
        "compute.group" => {
            let (cloud, group) = group_of(read(params)?)?;
            answer(id, wire_group(desk.group(cloud, &group).await?))
        }
        "compute.start" => {
            let ask: ComputeStartParams = read(params)?;
            let request = GroupRequest {
                name: named(GroupName::parse(&ask.group))?,
                size: small(ask.size)?,
                shape: within(ask.shape, LONGEST_SHAPE)?,
                region: ask
                    .region
                    .map(|region| within(region, LONGEST_REGION))
                    .transpose()?,
                image: ask
                    .image
                    .map(|image| within(image, LONGEST_IMAGE))
                    .transpose()?,
                time: Duration::from_secs(ask.seconds),
            };
            let group = desk.start(cloud_of(ask.cloud), &request, &by).await?;
            answer(id, wire_group(group))
        }
        "compute.stop" => {
            let (cloud, group) = group_of(read(params)?)?;
            let stopped = desk.stop(cloud, &group, &by).await?;
            answer(
                id,
                ComputeStopResult {
                    stopped: stopped as u64,
                },
            )
        }
        "compute.addresses" => {
            let (cloud, group) = group_of(read(params)?)?;
            let found = desk.addresses(cloud, &group).await?;
            let addresses = found.into_iter().map(|(machine, address)| ComputeAddress {
                machine: machine.into(),
                address: address.map(|address| address.to_string()),
            });
            let (addresses, complete) = fitting(addresses);
            answer(
                id,
                ComputeAddresses {
                    addresses,
                    complete,
                },
            )
        }
        "compute.run" => {
            let ask: ComputeRunParams = read(params)?;
            let place = place(ask.cloud, &ask.group, ask.machine)?;
            let input = STANDARD
                .decode(ask.input.unwrap_or_default())
                .map_err(|_| Refused::Invalid)?;
            if input.len() > MOST_INPUT {
                return Err(Refused::Invalid);
            }
            let script = within(ask.script, LONGEST_COMMAND_SCRIPT)?;
            let command = Command::new(&script, input, Duration::from_secs(ask.seconds))?;
            let end = desk.run(&place, &command, &by).await?;
            let (stdout, out_cut) = kept(&end.stdout, MOST_STDOUT);
            let (stderr, err_cut) = kept(&end.stderr, MOST_STDERR);
            answer(
                id,
                ComputeRunResult {
                    code: end.code.into(),
                    stdout,
                    stderr,
                    cut: out_cut || err_cut,
                },
            )
        }
        "compute.startJob" => {
            let ask: ComputeStartJobParams = read(params)?;
            let place = place(ask.cloud, &ask.group, ask.machine)?;
            let name = named(JobName::parse(&ask.job))?;
            desk.start_job(&place, &name, &within(ask.script, LONGEST_JOB_SCRIPT)?, &by)
                .await?;
            answer(id, EmptyResult {})
        }
        "compute.readJob" => {
            let ask: ComputeReadJobParams = read(params)?;
            let place = place(ask.cloud, &ask.group, ask.machine)?;
            let name = named(JobName::parse(&ask.job))?;
            let read = desk.read_job(&place, &name, ask.from, MOST_STDOUT).await?;
            let (state, code) = match read.state {
                JobState::Running => (ComputeJobState::Running, None),
                JobState::Ended(code) => (ComputeJobState::Ended, Some(code.into())),
                JobState::Stopped => (ComputeJobState::Stopped, None),
                JobState::Lost => (ComputeJobState::Lost, None),
            };
            answer(
                id,
                ComputeJobRead {
                    state,
                    code,
                    output: STANDARD.encode(&read.output),
                    output_bytes: read.output_bytes,
                },
            )
        }
        "compute.stopJob" => {
            let ask: ComputeJobParams = read(params)?;
            let place = place(ask.cloud, &ask.group, ask.machine)?;
            let name = named(JobName::parse(&ask.job))?;
            desk.stop_job(&place, &name, &by).await?;
            answer(id, EmptyResult {})
        }
        _ => Err(Refused::Invalid),
    }
}

fn answer(id: &str, payload: impl serde::Serialize) -> Answer {
    Ok(bounded_success(id, &payload))
}

fn fitting<T: serde::Serialize>(items: impl Iterator<Item = T>) -> (Vec<T>, bool) {
    let mut bytes = 0;
    let mut kept = Vec::new();
    for item in items {
        bytes += serde_json::to_vec(&item).map_or(MOST_LIST_BYTES, |text| text.len() + 1);
        if bytes > MOST_LIST_BYTES {
            return (kept, false);
        }
        kept.push(item);
    }
    (kept, true)
}

fn read<T: DeserializeOwned>(params: Value) -> Result<T, Refused> {
    serde_json::from_value(params).map_err(|_| Refused::Invalid)
}

fn token(text: String) -> Result<Zeroizing<String>, Refused> {
    let text = Zeroizing::new(text);
    let plain = text.bytes().all(|byte| byte.is_ascii_graphic());
    if text.is_empty() || text.len() > 256 || !plain {
        return Err(Refused::Invalid);
    }
    Ok(text)
}

fn named<T>(name: Result<T, NameError>) -> Result<T, Refused> {
    name.map_err(|_| Refused::Invalid)
}

fn within(text: String, most: usize) -> Result<String, Refused> {
    if text.is_empty() || text.len() > most {
        return Err(Refused::Invalid);
    }
    Ok(text)
}

fn short(text: String) -> String {
    text.chars().take(MOST_DETAIL).collect()
}

fn small(number: u64) -> Result<u16, Refused> {
    u16::try_from(number).map_err(|_| Refused::Invalid)
}

fn cloud_of(cloud: ComputeCloud) -> Cloud {
    match cloud {
        ComputeCloud::Boat => Cloud::Boat,
        ComputeCloud::Modal => Cloud::Modal,
        ComputeCloud::Lambda => Cloud::Lambda,
    }
}

fn wire_cloud(cloud: Cloud) -> ComputeCloud {
    match cloud {
        Cloud::Boat => ComputeCloud::Boat,
        Cloud::Modal => ComputeCloud::Modal,
        Cloud::Lambda => ComputeCloud::Lambda,
    }
}

fn group_of(ask: ComputeGroupParams) -> Result<(Cloud, GroupName), Refused> {
    Ok((cloud_of(ask.cloud), named(GroupName::parse(&ask.group))?))
}

fn place(cloud: ComputeCloud, group: &str, machine: u64) -> Result<Place, Refused> {
    Ok(Place {
        cloud: cloud_of(cloud),
        group: named(GroupName::parse(group))?,
        machine: small(machine).and_then(|index| {
            (index < LARGEST_GROUP)
                .then_some(index)
                .ok_or(Refused::Invalid)
        })?,
    })
}

async fn accounts(id: &str, desk: &ComputeDesk) -> Answer {
    let accounts = desk
        .accounts()
        .await?
        .into_iter()
        .map(|account| ComputeAccount {
            cloud: wire_cloud(account.cloud),
            connected: account.connected,
            ends_machines_itself: account.ends_machines_itself,
            sweep_problem: account.sweep_problem.map(short),
        })
        .collect();
    answer(
        id,
        ComputeAccounts {
            accounts,
            complete: true,
        },
    )
}

fn wire_price(price: Price) -> ComputePrice {
    ComputePrice {
        cloud: wire_cloud(price.cloud),
        shape: price.shape,
        gpu: price.gpu,
        gpus: price.gpus.into(),
        cpus: price.cpus.map(Into::into),
        memory_gib: price.memory_gib.map(Into::into),
        micros_per_hour: price.micros_per_hour,
    }
}

fn wire_offer(offer: Offer) -> ComputeOffer {
    ComputeOffer {
        shape: offer.shape,
        gpu: offer.gpu,
        gpus: offer.gpus.into(),
        cents_per_hour: offer.cents_per_hour.map(Into::into),
        regions: match offer.regions {
            Regions::NotTold => None,
            Regions::WithRoom(regions) => Some(regions),
        },
    }
}

fn wire_summary(group: &Group) -> ComputeGroupSummary {
    ComputeGroupSummary {
        group: group.name.to_string(),
        machines: group.machines.len() as u64,
        ready: group.ready(),
        ends_at: group
            .machines
            .iter()
            .map(|machine| machine.until)
            .min()
            .unwrap_or_default(),
    }
}

fn wire_group(group: Group) -> ComputeGroup {
    let ready = group.ready();
    let (machines, complete) = fitting(group.machines.into_iter().map(wire_machine));
    ComputeGroup {
        group: group.name.to_string(),
        ready,
        machines,
        complete,
    }
}

fn wire_machine(machine: Machine) -> ComputeMachine {
    ComputeMachine {
        machine: machine.index.into(),
        id: machine.id.as_str().to_owned(),
        shape: machine.shape,
        region: machine.region,
        state: match machine.state {
            MachineState::Starting => ComputeMachineState::Starting,
            MachineState::Ready => ComputeMachineState::Ready,
            MachineState::Stopping => ComputeMachineState::Stopping,
            MachineState::Broken => ComputeMachineState::Broken,
        },
        ends_at: machine.until,
    }
}

fn kept(output: &Kept, most: usize) -> (String, bool) {
    let shown = &output.bytes[..output.bytes.len().min(most)];
    (
        STANDARD.encode(shown),
        output.cut || shown.len() < output.bytes.len(),
    )
}

fn refused(id: &str, error: &DeskError) -> OutgoingMessage {
    let code = code(error).as_str();
    let message = match error {
        DeskError::Compute(error) => short(said(error)),
        _ => code.to_owned(),
    };
    OutgoingMessage::Response(ResponseFrame::failure(id, code, &message))
}

fn said(error: &ComputeError) -> String {
    match error {
        ComputeError::Unavailable(detail)
        | ComputeError::Uncertain(detail)
        | ComputeError::Refused(Refusal::Account(detail) | Refusal::Rejected(detail)) => {
            detail.clone()
        }
        ComputeError::AuditFailed {
            cause: Some(cause), ..
        } => said(cause),
        error => error.to_string(),
    }
}

fn code(error: &DeskError) -> ComputeErrorCode {
    match error {
        DeskError::NotConfigured => ComputeErrorCode::ComputeNotConfigured,
        DeskError::NotConnected => ComputeErrorCode::ComputeNotConnected,
        DeskError::AlreadyConnected => ComputeErrorCode::ComputeAlreadyConnected,
        DeskError::InUse => ComputeErrorCode::ComputeInUse,
        DeskError::VaultLocked => ComputeErrorCode::VaultLocked,
        DeskError::StorageUnavailable => ComputeErrorCode::ComputeStorageUnavailable,
        DeskError::Compute(error) => compute_code(error),
    }
}

fn compute_code(error: &ComputeError) -> ComputeErrorCode {
    match error {
        ComputeError::Unavailable(_) => ComputeErrorCode::ComputeUnavailable,
        ComputeError::Uncertain(_) => ComputeErrorCode::ComputeUncertain,
        ComputeError::NotFound => ComputeErrorCode::ComputeNotFound,
        ComputeError::LeftRunning { .. } => ComputeErrorCode::ComputeLeftRunning,
        ComputeError::AuditFailed { cause, .. } => cause
            .as_deref()
            .map_or(ComputeErrorCode::ComputeUnrecorded, compute_code),
        ComputeError::Refused(refusal) => match refusal {
            Refusal::KeyRefused => ComputeErrorCode::ComputeKeyRefused,
            Refusal::Account(_) => ComputeErrorCode::ComputeAccountRefused,
            Refusal::Quota => ComputeErrorCode::ComputeQuota,
            Refusal::NoRoom => ComputeErrorCode::ComputeNoRoom,
            Refusal::ShapeNotOffered => ComputeErrorCode::ComputeShapeNotOffered,
            Refusal::GroupSize | Refusal::Time | Refusal::TooLarge => {
                ComputeErrorCode::ComputeOutOfBounds
            }
            Refusal::GroupDiffers => ComputeErrorCode::ComputeGroupDiffers,
            Refusal::JobDiffers => ComputeErrorCode::ComputeJobDiffers,
            Refusal::Rejected(_) => ComputeErrorCode::ComputeRejected,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_compute_020_an_unrecorded_end_keeps_what_a_retry_may_assume() {
        let unrecorded = |cause: Option<ComputeError>| {
            let error = ComputeError::AuditFailed {
                cause: cause.map(Box::new),
                audit: "full".to_owned(),
            };
            code(&error.into()).as_str()
        };
        let ran = ComputeError::Uncertain("the command ran and ended".to_owned());
        let left = ComputeError::LeftRunning {
            cause: Box::new(ran.clone()),
            cleanup: Box::new(ran.clone()),
        };
        assert_eq!(unrecorded(None), "compute_unrecorded");
        assert_eq!(unrecorded(Some(ran)), "compute_uncertain");
        assert_eq!(unrecorded(Some(left)), "compute_left_running");
        assert_eq!(
            unrecorded(Some(Refusal::KeyRefused.into())),
            "compute_key_refused"
        );
    }

    #[test]
    fn a_refusal_carries_the_providers_words_alone() {
        let detail = || "no billing address".to_owned();
        for error in [
            ComputeError::Unavailable(detail()),
            ComputeError::Uncertain(detail()),
            Refusal::Account(detail()).into(),
            Refusal::Rejected(detail()).into(),
        ] {
            assert_eq!(said(&error), detail());
            let unrecorded = ComputeError::AuditFailed {
                cause: Some(Box::new(error)),
                audit: "full".to_owned(),
            };
            assert_eq!(said(&unrecorded), detail());
        }
    }

    #[test]
    fn spec_compute_020_a_list_that_does_not_fit_says_so() {
        assert_eq!(fitting(0..3), (vec![0, 1, 2], true));
        let (kept, complete) = fitting((0..100).map(|_| "g".repeat(1021)));
        assert_eq!((kept.len(), complete), (56, false));
    }
}
