use std::{path::PathBuf, time::SystemTime};

use nessa_conversation_core::ConversationId;
use nessa_services_core::{Run, State};

use super::{Port, ServiceCommand, ServiceId, ServiceName};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    pub id: ServiceId,
    pub chat: ConversationId,
    pub name: ServiceName,
    pub command: ServiceCommand,
    pub folder: PathBuf,
    pub port: Option<Port>,
    pub run: Run,
    pub started_at: SystemTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Actor {
    Agent {
        turn: String,
    },
    Person {
        principal: String,
        credential: String,
    },
    ChatDeleted,
    ChatLeft,
    Itself,
    GatewayCameBack,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    StartAsked,
    StopAsked,
    Came { from: State, to: State },
    Refused { why: &'static str },
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub at: SystemTime,
    pub by: Actor,
    pub service: Option<ServiceId>,
    pub chat: ConversationId,
    pub name: ServiceName,
    pub run: Option<u32>,
    pub what: What,
}
