use super::super::{ConversationCaller, ConversationError, ConversationService};
use nessa_agent_domain::agent_execution::{
    executions::{Initiator, InvocationStage},
    prompts::MessageSender,
};
use nessa_agent_launch::protocol::OriginKind;
use nessa_agent_ports::agent_execution::sessions::InvocationRecord;
use nessa_auth_pairing::{
    application::pairing::CredentialDevice, application::pairing::CredentialDeviceSource,
};
use nessa_auth_ports::domain::CredentialId;
use nessa_conversation_core::ConversationId;
use nessa_session_view::{
    nudge,
    view::{AUTO_PICK_SURFACE, HELPER_SURFACE, ISSUES_SURFACE},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

pub const MAX_TURN_HOPS: usize = 8;

pub const MAX_EARLIER_TURNS: usize = 3;

pub const EVENT_SURFACE_PREFIX: &str = "event:";

pub const WORKFLOW_SURFACE_PREFIX: &str = "workflow:";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Phone,
    Computer,
    PairedDevice,
    Peer,
    Unknown,
}

impl From<CredentialDevice> for Device {
    fn from(device: CredentialDevice) -> Self {
        match device {
            CredentialDevice::Phone => Self::Phone,
            CredentialDevice::Token => Self::Computer,
            CredentialDevice::PairedDevice => Self::PairedDevice,
            CredentialDevice::Peer => Self::Peer,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnOrigin {
    Person { device: Device },
    Grant { grant: String, device: Device },
    Agent { thread: String, execution: String },
    Resumed { execution: String },
    Continued { execution: String },
    Event { source: String },
    Workflow { workflow: String },
    AutoPick,
    DecisionHelper,
    App { server: String, tool: String },
    Plugin { app: String },
    Internal,
    Nudge { execution: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnReading {
    pub thread: ConversationId,
    pub execution: String,
    pub origin: TurnOrigin,
    pub said: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnChain {
    pub turns: Vec<TurnReading>,
    pub end: ChainEnd,
    pub earlier: Vec<TurnReading>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainEnd {
    Start,
    Cut,
    Unreadable,
}

pub(in crate::application::service) fn owner_wrote(
    initiator: &Initiator,
    origin: &TurnOrigin,
) -> bool {
    matches!(initiator, Initiator::Owner) && matches!(origin, TurnOrigin::Person { .. })
}

impl ConversationService {
    pub(in crate::application::service) async fn submission_origin(
        &self,
        thread: &ConversationId,
        execution: &str,
        sender: &MessageSender,
        surface: &str,
        initiator: &Initiator,
    ) -> Result<TurnOrigin, ConversationError> {
        Origins::new(self)
            .sent(thread, execution, sender, surface, initiator)
            .await
    }

    pub(in crate::application::service) async fn turn_origin(
        &self,
        thread: &ConversationId,
        record: &InvocationRecord,
    ) -> Result<TurnOrigin, ConversationError> {
        Origins::new(self).of(thread, record).await
    }

    pub(in crate::application::service) async fn person_input_after(
        &self,
        thread: &ConversationId,
        history: &[InvocationRecord],
        after: &str,
        skip: &HashSet<&str>,
    ) -> Result<Option<String>, ConversationError> {
        let Some(start) = history
            .iter()
            .position(|record| record.request.execution_id.as_str() == after)
        else {
            return Ok(None);
        };
        let mut origins = Origins::new(self);
        for record in &history[start + 1..] {
            let steered_into_skipped = record.scheduling.last().is_some_and(|event| {
                event.stage == InvocationStage::Injected
                    && event
                        .target
                        .as_ref()
                        .is_some_and(|target| skip.contains(target.as_str()))
            });
            if skip.contains(record.request.execution_id.as_str()) || steered_into_skipped {
                continue;
            }
            if origins.of(thread, record).await?.is_a_person() {
                return Ok(Some(record.request.execution_id.as_str().to_owned()));
            }
        }
        Ok(None)
    }

    pub async fn read_turn_chain(
        &self,
        caller: &ConversationCaller,
        thread: ConversationId,
        execution: String,
        earlier: usize,
    ) -> Result<TurnChain, ConversationError> {
        let mut chain: Vec<TurnReading> = Vec::new();
        let mut next = Some((thread, execution));
        let ended = |turns, end| TurnChain {
            turns,
            end,
            earlier: Vec::new(),
        };
        let mut origins = Origins::new(self);
        while let Some((thread, execution)) = next.take() {
            if chain.len() == MAX_TURN_HOPS {
                return Ok(ended(chain, ChainEnd::Cut));
            }
            let found = match self.saved_turns(caller, &thread, &execution).await {
                Ok((history, at)) => origins
                    .of(&thread, &history[at])
                    .await
                    .map(|origin| (history, at, origin)),
                Err(error) => Err(error),
            };
            let (history, at, origin) = match found {
                Ok(found) => found,
                Err(error) if chain.is_empty() => return Err(error),
                Err(_) => return Ok(ended(chain, ChainEnd::Unreadable)),
            };
            let record = &history[at];
            next = match &origin {
                TurnOrigin::Agent { thread, execution } => ConversationId::new(thread.as_str())
                    .ok()
                    .map(|thread| (thread, execution.clone())),
                TurnOrigin::Resumed { execution } | TurnOrigin::Continued { execution } => {
                    Some((thread.clone(), execution.clone()))
                }
                _ => None,
            };
            let relayed = matches!(
                origin,
                TurnOrigin::Agent { .. }
                    | TurnOrigin::Resumed { .. }
                    | TurnOrigin::Continued { .. }
            );
            chain.push(TurnReading {
                thread: thread.clone(),
                execution,
                origin,
                said: record.request.user_message.text_str().to_owned(),
            });
            if relayed && next.is_none() {
                return Ok(ended(chain, ChainEnd::Unreadable));
            }
            if !relayed {
                let person = chain.last().is_some_and(|turn| turn.origin.is_a_person());
                let earlier = if person {
                    origins
                        .earlier_said(&thread, &history[..at], earlier.min(MAX_EARLIER_TURNS))
                        .await?
                } else {
                    Vec::new()
                };
                return Ok(TurnChain {
                    turns: chain,
                    end: ChainEnd::Start,
                    earlier,
                });
            }
        }
        Ok(ended(chain, ChainEnd::Start))
    }

    async fn saved_turns(
        &self,
        caller: &ConversationCaller,
        thread: &ConversationId,
        execution: &str,
    ) -> Result<(Vec<InvocationRecord>, usize), ConversationError> {
        self.check_view_access(thread, caller)
            .await
            .map_err(|_| ConversationError::NotFound)?;
        let invocations = match self.live_now(thread, caller).await {
            Ok(Some(live)) => live
                .agent
                .session()
                .snapshot()
                .await
                .map(|snapshot| snapshot.invocations),
            _ => None,
        };
        let invocations = match invocations {
            Some(invocations) => invocations,
            None => {
                let (committed, _) = self.committed_with_order(thread).await?;
                committed
                    .snapshot()
                    .map(|snapshot| snapshot.invocations.clone())
                    .unwrap_or_default()
            }
        };
        let at = invocations
            .iter()
            .position(|record| record.request.execution_id.as_str() == execution)
            .ok_or(ConversationError::NotFound)?;
        Ok((invocations, at))
    }
}

impl Device {
    pub fn name(self) -> &'static str {
        match self {
            Self::Phone => "phone",
            Self::Computer => "computer",
            Self::PairedDevice => "pairedDevice",
            Self::Peer => "peer",
            Self::Unknown => "unknown",
        }
    }
}

impl TurnOrigin {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Person { .. } => "person",
            Self::Grant { .. } => "grant",
            Self::Agent { .. } => "agent",
            Self::Resumed { .. } => "resumed",
            Self::Continued { .. } => "continued",
            Self::Event { .. } => "event",
            Self::Workflow { .. } => "workflow",
            Self::AutoPick => "autoPick",
            Self::DecisionHelper => "helper",
            Self::App { .. } => "app",
            Self::Plugin { .. } => "plugin",
            Self::Internal => "internal",
            Self::Nudge { .. } => "nudge",
        }
    }

    pub fn launch_kind(&self) -> OriginKind {
        match self {
            Self::Person { .. } => OriginKind::Person,
            Self::Grant { .. } => OriginKind::Grant,
            Self::Agent { .. } => OriginKind::Agent,
            Self::Resumed { .. } => OriginKind::Resumed,
            Self::Continued { .. } => OriginKind::Continued,
            Self::Event { .. } | Self::Workflow { .. } => OriginKind::Event,
            Self::AutoPick => OriginKind::AutoPick,
            Self::DecisionHelper => OriginKind::DecisionHelper,
            Self::App { .. } | Self::Plugin { .. } => OriginKind::App,
            Self::Internal | Self::Nudge { .. } => OriginKind::Internal,
        }
    }

    pub fn is_a_person(&self) -> bool {
        matches!(self, Self::Person { .. } | Self::Grant { .. })
    }
}

struct Origins<'a> {
    service: &'a ConversationService,
    devices: Option<Arc<dyn CredentialDeviceSource>>,
    known: HashMap<String, Device>,
}

impl<'a> Origins<'a> {
    fn new(service: &'a ConversationService) -> Self {
        Self {
            service,
            devices: service.credential_devices(),
            known: HashMap::new(),
        }
    }

    async fn of(
        &mut self,
        thread: &ConversationId,
        record: &InvocationRecord,
    ) -> Result<TurnOrigin, ConversationError> {
        if let Some(source) = &record.resumed_from {
            return Ok(TurnOrigin::Resumed {
                execution: source.as_str().to_owned(),
            });
        }
        self.sent(
            thread,
            record.request.execution_id.as_str(),
            record.request.user_message.sender(),
            record.actor.surface_id(),
            record.initiation.initiator(),
        )
        .await
    }

    async fn sent(
        &mut self,
        thread: &ConversationId,
        execution: &str,
        sender: &MessageSender,
        surface: &str,
        initiator: &Initiator,
    ) -> Result<TurnOrigin, ConversationError> {
        match sender {
            MessageSender::Agent(source) => {
                return Ok(TurnOrigin::Agent {
                    thread: source.conversation().to_owned(),
                    execution: source.execution().as_str().to_owned(),
                })
            }
            MessageSender::App(app) => {
                return Ok(TurnOrigin::App {
                    server: app.tool().server().to_owned(),
                    tool: app.tool().tool().to_owned(),
                })
            }
            MessageSender::Plugin(plugin) => {
                return Ok(TurnOrigin::Plugin {
                    app: plugin.as_str().to_owned(),
                })
            }
            MessageSender::Internal => {
                return Ok(nudge::settled_execution(execution).map_or(
                    TurnOrigin::Internal,
                    |settled| TurnOrigin::Nudge {
                        execution: settled.to_owned(),
                    },
                ))
            }
            MessageSender::Person => {}
        }
        self.sent_as_person(thread, execution, surface, initiator)
            .await
    }

    async fn sent_as_person(
        &mut self,
        thread: &ConversationId,
        execution: &str,
        surface: &str,
        initiator: &Initiator,
    ) -> Result<TurnOrigin, ConversationError> {
        if let Some(store) = self.service.scheduled_messages() {
            if let Some(causal) = store.continued_from(&thread.to_string(), execution).await? {
                return Ok(TurnOrigin::Continued { execution: causal });
            }
        }
        if surface == AUTO_PICK_SURFACE {
            return Ok(TurnOrigin::AutoPick);
        }
        if surface == HELPER_SURFACE {
            return Ok(TurnOrigin::DecisionHelper);
        }
        if surface == ISSUES_SURFACE {
            return Ok(TurnOrigin::Internal);
        }
        let device = self.device(surface).await?;
        if device == Device::Unknown {
            if let Some(source) = surface.strip_prefix(EVENT_SURFACE_PREFIX) {
                return Ok(TurnOrigin::Event {
                    source: source.to_owned(),
                });
            }
            if let Some(workflow) = surface.strip_prefix(WORKFLOW_SURFACE_PREFIX) {
                return Ok(TurnOrigin::Workflow {
                    workflow: workflow.to_owned(),
                });
            }
        }
        Ok(match initiator {
            Initiator::Grant(grant) => TurnOrigin::Grant {
                grant: grant.grant().to_owned(),
                device,
            },
            _ => TurnOrigin::Person { device },
        })
    }

    async fn device(&mut self, surface: &str) -> Result<Device, ConversationError> {
        if let Some(device) = self.known.get(surface) {
            return Ok(*device);
        }
        let device = match (&self.devices, CredentialId::new(surface)) {
            (Some(devices), Ok(credential)) => devices
                .credential_device(&credential)
                .await
                .map_err(|_| ConversationError::Unavailable)?
                .map_or(Device::Unknown, Device::from),
            _ => Device::Unknown,
        };
        self.known.insert(surface.to_owned(), device);
        Ok(device)
    }

    async fn earlier_said(
        &mut self,
        thread: &ConversationId,
        before: &[InvocationRecord],
        most: usize,
    ) -> Result<Vec<TurnReading>, ConversationError> {
        if most == 0 {
            return Ok(Vec::new());
        }
        let mut last = Vec::new();
        let mut index = before.len();
        while index > 0 && last.len() < most {
            index -= 1;
            if let Some(reading) = self.person_said(thread, &before[index]).await? {
                last.push(reading);
            }
        }
        last.reverse();
        let mut said = Vec::new();
        for record in &before[..index] {
            if let Some(first) = self.person_said(thread, record).await? {
                said.push(first);
                break;
            }
        }
        said.extend(last);
        Ok(said)
    }

    async fn person_said(
        &mut self,
        thread: &ConversationId,
        record: &InvocationRecord,
    ) -> Result<Option<TurnReading>, ConversationError> {
        if record.resumed_from.is_some()
            || !matches!(record.request.user_message.sender(), MessageSender::Person)
        {
            return Ok(None);
        }
        let origin = self.of(thread, record).await?;
        Ok(origin.is_a_person().then(|| TurnReading {
            thread: thread.clone(),
            execution: record.request.execution_id.as_str().to_owned(),
            origin,
            said: record.request.user_message.text_str().to_owned(),
        }))
    }
}
