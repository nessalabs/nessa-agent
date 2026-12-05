use nessa_agent_launch::protocol::HelperAnswer;
use nessa_protocol::sandbox_runner::{
    EgressPolicy, Launch, RunnerFrame, SnapshotUpload, StartTask,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::domain::runner::{Adoption, ConnectionId, Event, GitAnswer, SnapshotRequest, Ticket};

pub type Inbox = UnboundedSender<Event>;

pub trait LeaderLink: Send + Sync {
    fn dial(&self, inbox: Inbox);
    fn send(&self, connection: ConnectionId, frame: RunnerFrame);
    fn close(&self, connection: ConnectionId);
}

pub trait Processes: Send + Sync {
    fn launch(&self, run: String, uid: u32, launch: Launch, inbox: Inbox);
    fn start_task(&self, run: String, uid: u32, task: StartTask, inbox: Inbox);
    fn write_input(&self, run: &str, channel: &str, data: Vec<u8>);
    fn close_input(&self, run: &str, channel: &str);
    fn stop(&self, run: &str, grace_ms: u64, kill_ms: u64);
    fn kill(&self, run: &str);
    fn sweep(&self, uid: u32, inbox: Inbox);
}

pub trait Answers: Send + Sync {
    fn helper(&self, ticket: Ticket, answer: HelperAnswer);
    fn git(&self, ticket: Ticket, answer: GitAnswer);
    fn egress(&self, ticket: Ticket, allowed: bool);
    fn mcp(&self, ticket: Ticket, bound: Option<(String, String)>);
    fn snapshot_busy(&self, ticket: Ticket);
}

pub trait Network: Send + Sync {
    fn configure(&self, adoption: Adoption);
    fn egress_policy(&self, policy: EgressPolicy);
}

pub trait Snapshots: Send + Sync {
    fn take(
        &self,
        request: SnapshotRequest,
        upload: Option<SnapshotUpload>,
        max_bytes: Option<u64>,
        inbox: Inbox,
    );
}

pub trait Disk: Send + Sync {
    fn used_bytes(&self) -> u64;
}
