use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_compute::domain::{
    Command, ComputeCloud as Cloud, ComputeError, Group, GroupName, GroupRequest, JobName,
    JobState, Kept, Machine, MachineState, NameError, Offer, Refusal, Regions,
};
use nessa_protocol::product::generated::{
    ComputeAccount, ComputeAccounts, ComputeAddress, ComputeAddresses, ComputeCloud,
    ComputeCloudParams, ComputeConnectParams, ComputeErrorCode, ComputeGroup, ComputeGroupParams,
    ComputeGroupSummary, ComputeGroups, ComputeJobParams, ComputeJobRead, ComputeJobState,
    ComputeMachine, ComputeMachineState, ComputeOffer, ComputeOffers, ComputeReadJobParams,
    ComputeRunParams, ComputeRunResult, ComputeStartJobParams, ComputeStartParams,
    ComputeStopResult, EmptyResult,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, ResponseFrame};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use zeroize::Zeroizing;

use super::{
    socket::{bounded_success, failure},
    state::ProductRouteState,
};
use crate::compute::application::{ComputeDesk, DeskError, Initiator, OfferedKey, Place};

const MOST_STDOUT: usize = 24 * 1024;
const MOST_STDERR: usize = 12 * 1024;
const MOST_LIST_BYTES: usize = 56 * 1024;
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
    let served = tokio::spawn(async move { serve(&desk, frame, by).await }).await;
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
            accounts(id, desk)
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
            accounts(id, desk)
        }
        "compute.disconnect" => {
            let ask: ComputeCloudParams = read(params)?;
            desk.disconnect(cloud_of(ask.cloud), &principal).await?;
            accounts(id, desk)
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
                shape: ask.shape,
                region: ask.region,
                image: ask.image,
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
            let command = Command::new(&ask.script, input, Duration::from_secs(ask.seconds))?;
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
            desk.start_job(&place, &name, &ask.script, &by).await?;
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

fn small(number: u64) -> Result<u16, Refused> {
    u16::try_from(number).map_err(|_| Refused::Invalid)
}

fn cloud_of(cloud: ComputeCloud) -> Cloud {
    match cloud {
        ComputeCloud::Modal => Cloud::Modal,
        ComputeCloud::Lambda => Cloud::Lambda,
    }
}

fn group_of(ask: ComputeGroupParams) -> Result<(Cloud, GroupName), Refused> {
    Ok((cloud_of(ask.cloud), named(GroupName::parse(&ask.group))?))
}

fn place(cloud: ComputeCloud, group: &str, machine: u64) -> Result<Place, Refused> {
    Ok(Place {
        cloud: cloud_of(cloud),
        group: named(GroupName::parse(group))?,
        machine: small(machine)?,
    })
}

fn accounts(id: &str, desk: &ComputeDesk) -> Answer {
    let accounts = desk
        .accounts()?
        .into_iter()
        .map(|account| ComputeAccount {
            cloud: match account.cloud {
                Cloud::Modal => ComputeCloud::Modal,
                Cloud::Lambda => ComputeCloud::Lambda,
            },
            connected: account.connected,
            ends_machines_itself: account.ends_machines_itself,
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
        DeskError::Compute(error) => error.to_string().chars().take(MOST_DETAIL).collect(),
        _ => code.to_owned(),
    };
    OutgoingMessage::Response(ResponseFrame::failure(id, code, &message))
}

fn code(error: &DeskError) -> ComputeErrorCode {
    match error {
        DeskError::NotConfigured => ComputeErrorCode::ComputeNotConfigured,
        DeskError::NotConnected => ComputeErrorCode::ComputeNotConnected,
        DeskError::AlreadyConnected => ComputeErrorCode::ComputeAlreadyConnected,
        DeskError::InUse => ComputeErrorCode::ComputeInUse,
        DeskError::VaultLocked => ComputeErrorCode::VaultLocked,
        DeskError::StorageUnavailable => ComputeErrorCode::ComputeStorageUnavailable,
        DeskError::Compute(error) => match error {
            ComputeError::Unavailable(_) => ComputeErrorCode::ComputeUnavailable,
            ComputeError::Uncertain(_) => ComputeErrorCode::ComputeUncertain,
            ComputeError::NotFound => ComputeErrorCode::ComputeNotFound,
            ComputeError::LeftRunning { .. } => ComputeErrorCode::ComputeLeftRunning,
            ComputeError::AuditFailed { cause, .. } => match cause.as_deref() {
                Some(ComputeError::LeftRunning { .. }) => ComputeErrorCode::ComputeLeftRunning,
                _ => ComputeErrorCode::ComputeUnrecorded,
            },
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
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_compute_020_a_list_that_does_not_fit_says_so() {
        assert_eq!(fitting(0..3), (vec![0, 1, 2], true));
        let (kept, complete) = fitting((0..100).map(|_| "g".repeat(1021)));
        assert_eq!((kept.len(), complete), (56, false));
    }
}
