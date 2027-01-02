//! Generated from protocol/product/manifest.json, method-facts.json and v1.json. Do not edit.
use std::time::Duration;

use serde_json::{json, Value};

use crate::{ErrorCode, TimeLimit};

/// How long the gateway may work on a call to a method that names no limit.
pub const ORDINARY_TIME_LIMIT: Duration = Duration::from_millis(25000);

/// How much longer than the gateway a client waits, for the way there and back.
pub const TRAVEL_TIME: Duration = Duration::from_millis(5000);

/// An admission lane: the capacity a method waits in on the gateway. Each has
/// its own, so a burst of one kind of request never takes another lane's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductLane {
    /// The `requests` lane.
    Requests,
    /// The `controls` lane.
    Controls,
    /// The `recordReads` lane.
    RecordReads,
    /// The `appCalls` lane.
    AppCalls,
    /// The `deletions` lane.
    Deletions,
    /// The `uploadBegins` lane.
    UploadBegins,
    /// The `artifactReads` lane.
    ArtifactReads,
    /// The `changeReads` lane.
    ChangeReads,
}

impl ProductLane {
    /// Every lane, in manifest order.
    pub const ALL: &'static [Self] = &[
        Self::Requests,
        Self::Controls,
        Self::RecordReads,
        Self::AppCalls,
        Self::Deletions,
        Self::UploadBegins,
        Self::ArtifactReads,
        Self::ChangeReads,
    ];

    /// The lane's manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Requests => "requests",
            Self::Controls => "controls",
            Self::RecordReads => "recordReads",
            Self::AppCalls => "appCalls",
            Self::Deletions => "deletions",
            Self::UploadBegins => "uploadBegins",
            Self::ArtifactReads => "artifactReads",
            Self::ChangeReads => "changeReads",
        }
    }

    /// The lane a method waits in. One the contract lacks waits with the requests.
    pub fn of_method(method: &str) -> Self {
        match method {
            "pairings.deny"
            | "pairings.cancel"
            | "computeGroups.stop"
            | "computeJobs.stop"
            | "simulators.stop"
            | "turns.remove"
            | "turns.stop"
            | "reviews.answer"
            | "reviews.read"
            | "questions.read"
            | "questions.answer"
            | "reviews.cancel"
            | "timers.press"
            | "sessions.close"
            | "sessions.archive"
            | "sessions.unarchive"
            | "sessions.setCompanion"
            | "sessions.removeCompanion"
            | "sessions.rename"
            | "sessions.reorderTurns"
            | "artifacts.markOpened"
            | "artifacts.addVersion"
            | "artifacts.create"
            | "records.list"
            | "records.get"
            | "records.set"
            | "records.delete"
            | "mcpApps.release"
            | "artifacts.createBlank"
            | "artifacts.rename"
            | "artifacts.move"
            | "artifacts.delete"
            | "artifacts.linkSession"
            | "artifacts.unlinkSession"
            | "keptPages.add"
            | "keptPages.remove"
            | "folders.create"
            | "folders.rename"
            | "folders.move"
            | "folders.delete"
            | "window.openTab"
            | "window.show" => Self::Controls,
            "sessions.getRecordsHead"
            | "sessions.listRecords"
            | "sessions.getCatalogHead"
            | "sessions.listCatalog"
            | "sessions.getCatalogEntry" => Self::RecordReads,
            "sessions.delete" => Self::Deletions,
            "attachments.beginUpload" => Self::UploadBegins,
            "attachments.read" | "artifacts.read" | "docs.join" | "docs.keep" | "docs.getPart"
            | "copies.read" => Self::ArtifactReads,
            "changes.list"
            | "changes.listTurns"
            | "changes.readFile"
            | "changes.getGuide"
            | "pullGuides.get"
            | "changes.setGuide"
            | "projectFiles.list"
            | "projectFiles.search"
            | "projectFiles.read"
            | "projectFiles.getBranch"
            | "projects.listBranches" => Self::ChangeReads,
            "mcpApps.callTool"
            | "mcpApps.getResource"
            | "mcpApps.sendMessage"
            | "mcpApps.setModelContext" => Self::AppCalls,
            _ => Self::Requests,
        }
    }
}

impl TimeLimit {
    /// The limit of a method. One the contract lacks has the ordinary limit.
    pub fn of_method(method: &str) -> Self {
        match method {
            "credentials.issue"
            | "peerGateways.remove"
            | "peerGateways.setRelay"
            | "peerGateways.setCopied"
            | "sessions.getRecordsHead"
            | "sessions.listRecords"
            | "sessions.getCatalogHead"
            | "sessions.listCatalog"
            | "sessions.getCatalogEntry"
            | "sessions.getActiveTurn"
            | "mcpServers.check"
            | "localPages.request"
            | "databases.list"
            | "databases.listTables"
            | "databases.listRows" => Self::Always(Duration::from_millis(40000)),
            "enterprise.join"
            | "enterprise.renewLink"
            | "connectors.authorize"
            | "sessionCopies.add"
            | "sessionCopies.close"
            | "sessionCopies.pack"
            | "sessionCopies.delete"
            | "sessionPlaces.move"
            | "handovers.listAsks"
            | "handovers.start"
            | "handovers.accept"
            | "handovers.decline"
            | "handovers.end"
            | "worktrees.getContents"
            | "projects.packFolder"
            | "projects.writeFolderPack"
            | "sessions.addWork"
            | "sessions.undoWork"
            | "mcpServers.authorize"
            | "github.listRepositories"
            | "github.getFeed"
            | "github.listIssues"
            | "github.getDescription"
            | "github.findPull"
            | "github.getPull"
            | "github.listPullFiles"
            | "github.mergePull"
            | "github.createIssue"
            | "github.listComments"
            | "github.addComment"
            | "github.addReaction"
            | "github.removeReaction"
            | "issues.getGithub"
            | "pages.publish"
            | "pages.setAccess"
            | "pages.publishDraft"
            | "pages.copy"
            | "pages.createArtifact" => Self::Always(Duration::from_millis(120000)),
            "connectors.create" | "connectors.delete" | "connectors.revoke" | "mcpServers.save"
            | "mcpServers.delete" | "mcpServers.revoke" => {
                Self::Always(Duration::from_millis(70000))
            }
            "folderCalls.take"
            | "peerGateways.add"
            | "boat.getStatus"
            | "boat.signIn"
            | "boat.cancelSignIn"
            | "boat.disconnect"
            | "boxes.setProvider"
            | "awsSetup.getGateway"
            | "boxes.sleep"
            | "boxes.delete"
            | "boxes.remove"
            | "modelKeys.set"
            | "attachments.beginUpload"
            | "changes.list"
            | "changes.listTurns"
            | "changes.readFile"
            | "changes.getGuide"
            | "pullGuides.get"
            | "changes.setGuide"
            | "workflows.runScript"
            | "databases.setBack" => Self::Always(Duration::from_millis(60000)),
            "vault.create"
            | "vault.unlock"
            | "vault.setPassphrase"
            | "vault.unlockWithRecoveryCode"
            | "agent37.connect"
            | "awsSetup.begin"
            | "boxes.wake"
            | "computeAccounts.list"
            | "computeAccounts.connect"
            | "computeAccounts.disconnect"
            | "computeOffers.list"
            | "computeGroups.list"
            | "computeGroups.get"
            | "computeGroups.stop"
            | "computeJobs.start"
            | "computeJobs.get"
            | "computeJobs.stop"
            | "github.setLiveEvents"
            | "github.getStatus"
            | "github.connect"
            | "github.cancelConnect"
            | "github.disconnect"
            | "issues.openSlot"
            | "issues.callSlot" => Self::Always(Duration::from_millis(150000)),
            "boat.connect" | "worktrees.remove" | "worktrees.restore" | "boxes.create"
            | "boxes.ensure" => Self::Always(Duration::from_millis(240000)),
            "computeGroups.start" | "computeGroups.listAddresses" => {
                Self::Always(Duration::from_millis(2700000))
            }
            "computeGroups.runScript" => Self::Plus("seconds", Duration::from_millis(150000)),
            "simulators.list" => Self::Always(Duration::from_millis(65000)),
            "simulators.getScreen"
            | "simulators.getPicture"
            | "simulators.watch"
            | "simulators.tap"
            | "simulators.drag"
            | "simulators.touch"
            | "simulators.fold"
            | "simulators.turn"
            | "simulators.getLook"
            | "simulators.setLook"
            | "simulators.type"
            | "simulators.press"
            | "simulators.repair" => Self::Always(Duration::from_millis(400000)),
            "simulators.start" | "simulators.stop" => Self::Always(Duration::from_millis(500000)),
            "simulators.install" => Self::Always(Duration::from_millis(100000)),
            "simulators.cancelInstall" => Self::Always(Duration::from_millis(130000)),
            "messages.getAccess"
            | "messages.findPeople"
            | "messages.getPerson"
            | "messages.listTalks"
            | "messages.list" => Self::Always(Duration::from_millis(30000)),
            "messages.send" => Self::Always(Duration::from_millis(80000)),
            "sessions.create"
            | "sessions.send"
            | "sessions.steer"
            | "reviews.retry"
            | "turns.remove"
            | "turns.stop"
            | "sessions.addNote"
            | "sessions.close"
            | "sessions.reorderTurns"
            | "sessions.setApprovalMode"
            | "sessions.setModel"
            | "sessions.setAgent"
            | "sessions.startFresh"
            | "sessions.fork"
            | "sessions.resetSandbox"
            | "artifacts.create" => Self::Always(Duration::from_millis(363000)),
            "sessions.delete"
            | "plugins.update"
            | "plugins.uninstall"
            | "plugins.setSourceBlocked"
            | "plugins.setPermission"
            | "plugins.revokeCredentials"
            | "plugins.stopSessions" => Self::Always(Duration::from_millis(243000)),
            "attachments.writeUpload" => Self::Always(Duration::from_millis(180000)),
            "projects.create"
            | "issueProviders.closeIssue"
            | "issueProviders.check"
            | "issues.setSource"
            | "issues.syncSource" => Self::Always(Duration::from_millis(90000)),
            "sessions.getWebhookCursor" => {
                Self::With(&["includeSourceHead"], Duration::from_millis(40000))
            }
            "mcpApps.callTool"
            | "mcpApps.getResource"
            | "mcpApps.sendMessage"
            | "mcpApps.setModelContext" => Self::Always(Duration::from_millis(370000)),
            "issues.create" | "issues.setLead" => {
                Self::With(&["startLead"], Duration::from_millis(363000))
            }
            _ => Self::Ordinary,
        }
    }
}

/// Why any method may be refused, whatever it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedRefusal {
    /// The params are not what the method takes.
    InvalidRequest,
    /// The caller may not do this.
    NotAllowed,
    /// The caller's sign-in is missing or over.
    NotSignedIn,
    /// The answer is larger than one call may carry.
    TooLarge,
    /// The gateway is doing as much as it can. Try again later.
    Busy,
    /// Something the method needs did not answer. Try again later.
    Unavailable,
    /// This gateway does not offer the method.
    NotSupported,
    /// The thing changed since the revision the caller named. Read it again.
    RevisionMoved {
        /// The revision there is now, where the refusal knows it.
        revision: Option<u64>,
    },
    /// The request id was used before, with other params.
    RequestReused,
}

impl SharedRefusal {
    /// Every code a shared refusal is spelled with, in manifest order.
    pub const CODES: &'static [&'static str] = &[
        "invalid_request",
        "not_allowed",
        "not_signed_in",
        "too_large",
        "busy",
        "unavailable",
        "not_supported",
        "revision_moved",
        "request_reused",
    ];

    /// The refusal a code spells, without what may come beside it.
    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::RequestReused,
            Self::RevisionMoved { revision: None },
            Self::NotSupported,
            Self::Unavailable,
            Self::Busy,
            Self::TooLarge,
            Self::NotSignedIn,
            Self::NotAllowed,
            Self::InvalidRequest,
        ]
        .into_iter()
        .find(|refusal| refusal.code() == code)
    }
}

impl ErrorCode for SharedRefusal {
    fn code(&self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::NotAllowed => "not_allowed",
            Self::NotSignedIn => "not_signed_in",
            Self::TooLarge => "too_large",
            Self::Busy => "busy",
            Self::Unavailable => "unavailable",
            Self::NotSupported => "not_supported",
            Self::RevisionMoved { .. } => "revision_moved",
            Self::RequestReused => "request_reused",
        }
    }

    fn details(&self) -> Option<Value> {
        match self {
            Self::RevisionMoved {
                revision: Some(revision),
            } => Some(json!({ "revision": revision })),
            _ => None,
        }
    }
}
