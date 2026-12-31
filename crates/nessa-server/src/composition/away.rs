mod box_machines;
mod chats;
mod folders;
mod histories;
mod invitation_desk;
mod key_sign_ins;

use self::{
    box_machines::BoxMachines, chats::GatewayChats, folders::GatewayFolders,
    histories::StoredHistories, invitation_desk::CloudDesk, key_sign_ins::KeySignIns,
};
use super::cloud_account::CloudAccount;
use crate::{
    conversation::application::{
        ConversationRepository, ConversationService, OtherMachines, WorkingCopies,
    },
    core::RunError,
    limits::ThreadLimits,
};
use async_trait::async_trait;
use nessa_auth::domain::{OrganizationId, ResourceId};
use nessa_away::{
    application::{
        AwaySettings, Aways, ChatCopies, ChatMoves, ChatRecords, DiskSharing, FolderCalls,
        FolderRunSettings, FolderRuns, Handed, Handovers, MoveSettings, OwnCopies, ServerCopies, Setups,
        ThreadStands, Threads,
    },
    domain::AwayError,
    infrastructure::{
        AwayThreads, Carrier, ChatWorkingCopies, DiskParcels, FileAwayAudit, FileAwayRecords,
        FileChatRecords, FileCopyRecords, FileServerCopyList, FileSetupRecords, FileSharingChoice, GitWorktrees,
        LocalSetupFiles, MovedChats,
    },
    presentation::{
        ChatCopiesArea, ChatPlacesArea, FolderCallsArea, HandoversArea, WorktreeListArea,
        WorktreeSettingsArea,
    },
};
use nessa_gateway_cloud::nessa_cloud::webhooks::application::InvitationNews;
use nessa_gateway_databases::infrastructure::copying_by_this_program;
use nessa_gateway_frame::Routes;
use nessa_gateway_machines::{
    away_keys::application::AwayKeys, workspaces::application::CloudBoxes,
};
use nessa_issues::application::IssueStore;
use nessa_sdk::session_storage::RecordStorage;
use nessa_session_view::domain::ConversationId;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const ANSWER_LOOK: Duration = Duration::from_secs(60);
pub(super) const LONGEST_LOOK: Duration = Duration::from_secs(30);
const FIRST_WAIT: Duration = Duration::from_secs(5);
const QUIET_AFTER: Duration = Duration::from_secs(90);
const TOO_OLD_FOR: Duration = Duration::from_secs(600);

pub(super) struct Away {
    pub(super) threads: Arc<Aways>,
    pub(super) own: Arc<OwnCopies>,
    sharing: Arc<DiskSharing>,
    setups: Arc<Setups>,
    chats: Arc<FileChatRecords>,
    calls: Arc<FolderCalls>,
    pub(super) moved: Arc<MovedChats>,
    audit: Arc<FileAwayAudit>,
    handed: PathBuf,
}

pub(super) fn compose(
    namespace: &Path,
    boxes: Arc<CloudBoxes>,
    keys: Arc<AwayKeys>,
    limits: ThreadLimits,
) -> Result<Away, RunError> {
    let root = namespace.join("away-threads");
    let mut settings = AwaySettings::new(root.join("folders"), limits.machines);
    settings.idle = limits.machine_idle;
    settings.look_every = limits
        .machine_idle
        .clamp(Duration::from_secs(1), LONGEST_LOOK);
    let carrier =
        Carrier::new(root.join("moves")).map_err(|error| RunError::Agent(error.to_string()))?;
    let audit = Arc::new(FileAwayAudit::new(namespace.join("away-threads-audit")));
    let threads = Arc::new(Aways::new(
        Arc::new(BoxMachines::new(boxes)),
        Arc::new(KeySignIns::new(keys)),
        Arc::new(carrier),
        Arc::new(GitWorktrees::default()),
        Arc::new(FileAwayRecords::new(root.join("records"))),
        audit.clone(),
        settings,
    ));
    let root = namespace.join("own-copies");
    let sharing = Arc::new(DiskSharing::new(
        Arc::new(FileSharingChoice::new(root.clone())),
        audit.clone(),
    ));
    let own = Arc::new(OwnCopies::new(
        root.join("folders"),
        Arc::new(GitWorktrees::default()),
        Arc::new(FileCopyRecords::new(root.join("records"))),
        audit.clone(),
        sharing.clone(),
    ));
    let setups = Arc::new(Setups::new(
        Arc::new(FileSetupRecords::new(&root.join("setups"))),
        Arc::new(LocalSetupFiles),
        audit.clone(),
    ));
    own.bind_setups(setups.clone());
    if let Some(copying) = copying_by_this_program() {
        let copying = Arc::new(copying);
        own.bind_databases(copying.clone());
        own.bind_servers(Arc::new(ServerCopies::new(
            copying,
            Arc::new(FileServerCopyList::new(root.join("server-databases"))),
            audit.clone(),
        )));
    }
    let root = namespace.join("moved-chats");
    let chats = Arc::new(FileChatRecords::new(root.join("records")));
    let calls = Arc::new(FolderCalls::new(chats.clone()));
    Ok(Away {
        threads,
        own,
        setups,
        sharing,
        moved: Arc::new(MovedChats::new(chats.clone())),
        calls,
        chats,
        audit,
        handed: root.join("histories"),
    })
}

pub(super) struct ServedChats {
    pub(super) service: ConversationService,
    pub(super) saved: Arc<dyn ConversationRepository>,
    pub(super) histories: Arc<RecordStorage>,
    pub(super) issues: Option<Arc<dyn IssueStore>>,
    pub(super) organization: OrganizationId,
    pub(super) gateway: ResourceId,
}

pub(super) struct Moving {
    pub(super) moves: Arc<ChatMoves>,
    pub(super) copies: Arc<ChatCopies>,
    pub(super) folders: Arc<FolderRuns>,
    calls: Arc<FolderCalls>,
    worktrees: Arc<OwnCopies>,
    sharing: Arc<DiskSharing>,
    setups: Arc<Setups>,
    pub(super) handovers: Option<Arc<HandoversArea>>,
}

impl Moving {
    pub(super) fn hands_over(&mut self, account: &CloudAccount) -> Arc<Handovers> {
        let handovers = Arc::new(Handovers::new(
            self.moves.clone(),
            Arc::new(CloudDesk {
                signed_in: account.signed_in.clone(),
                calls: account.calls.clone(),
            }),
            Arc::new(DiskParcels),
            account.entropy.clone(),
            ANSWER_LOOK,
        ));
        self.handovers = Some(HandoversArea::new(handovers.clone()));
        handovers
    }
}

pub(super) struct HearsOfInvitations(pub(super) Arc<Handovers>);

impl InvitationNews for HearsOfInvitations {
    fn may_have_changed(&self) {
        self.0.may_have_changed();
    }
}

impl Away {
    pub(super) fn other_machines(&self) -> Arc<dyn OtherMachines> {
        Arc::new(AwayThreads::new(self.threads.clone(), self.chats.clone()))
    }

    pub(super) fn working_copies(&self) -> Arc<dyn WorkingCopies> {
        Arc::new(ChatWorkingCopies(self.own.clone()))
    }

    pub(super) fn far_folders(&self) -> Arc<dyn nessa_conversation::application::FarFolders> {
        self.calls.clone()
    }

    pub(super) fn serve(&self, served: ServedChats) -> Moving {
        let saved = Arc::new(SavedThreads {
            saved: served.saved.clone(),
            chats: self.chats.clone(),
            service: served.service.clone(),
        });
        self.threads.bind_threads(saved.clone());
        self.own.bind_chats(saved);
        let calls = self.calls.clone();
        let folders = Arc::new(FolderRuns::new(
            self.threads.clone(),
            self.chats.clone(),
            Arc::new(GatewayFolders(served.service.clone())),
            FolderRunSettings {
                look_every: LONGEST_LOOK,
                first_wait: FIRST_WAIT,
                quiet_after: QUIET_AFTER,
                too_old_for: TOO_OLD_FOR,
            },
        ));
        let here = Arc::new(GatewayChats {
            service: served.service,
            saved: served.saved,
            organization: served.organization,
            gateway: served.gateway,
            issues: served.issues,
        });
        let histories = Arc::new(StoredHistories(served.histories));
        let moves = Arc::new(ChatMoves::new(
            self.threads.clone(),
            here.clone(),
            histories.clone(),
            Handed::new(self.handed.clone()),
            self.chats.clone(),
            self.audit.clone(),
            MoveSettings {
                look_every: LONGEST_LOOK,
                first_wait: FIRST_WAIT,
            },
        ));
        let copies = Arc::new(ChatCopies::new(
            here,
            histories,
            std::env::home_dir().map_or_else(
                || Handed::new(self.handed.clone()),
                |home| Handed::on_a_box(&home),
            ),
            self.chats.clone(),
            self.audit.clone(),
        ));
        self.moved.bind(&moves);
        Moving {
            moves,
            copies,
            folders,
            calls,
            worktrees: self.own.clone(),
            sharing: self.sharing.clone(),
            setups: self.setups.clone(),
            handovers: None,
        }
    }
}

pub(super) fn routes(moving: Option<Moving>) -> Routes {
    match moving {
        Some(Moving {
            moves,
            copies,
            folders,
            calls,
            worktrees,
            sharing,
            setups,
            handovers,
        }) => ChatPlacesArea { moves, folders }
            .routes()
            .join(
                FolderCallsArea {
                    calls,
                    copies: copies.clone(),
                }
                .routes(),
            )
            .join(ChatCopiesArea { copies }.routes())
            .join(WorktreeSettingsArea { sharing, setups }.routes())
            .join(WorktreeListArea { copies: worktrees }.routes())
            .join(handovers.map_or_else(HandoversArea::not_set_up, |handovers| handovers.routes())),
        None => ChatPlacesArea::not_set_up()
            .join(FolderCallsArea::not_set_up())
            .join(ChatCopiesArea::not_set_up())
            .join(HandoversArea::not_set_up())
            .join(WorktreeSettingsArea::not_set_up())
            .join(WorktreeListArea::not_set_up()),
    }
}

struct SavedThreads {
    saved: Arc<dyn ConversationRepository>,
    chats: Arc<dyn ChatRecords>,
    service: ConversationService,
}

#[async_trait]
impl Threads for SavedThreads {
    async fn stands(&self, thread: &str) -> Result<ThreadStands, AwayError> {
        let unread = |error: String| AwayError::Record(error);
        let id = ConversationId::new(thread).map_err(|error| unread(format!("{error:?}")))?;
        let is_being_made = self.service.is_creating(&id);
        let saved = self
            .saved
            .load(&id)
            .await
            .map_err(|error| unread(error.to_string()))?;
        let Some(saved) = saved else {
            return Ok(match is_being_made {
                true => ThreadStands::BeingMade,
                false => ThreadStands::NeverMade,
            });
        };
        if let Some(deletion) = saved.deletion() {
            let is_over = deletion.erased() && self.service.has_let_go(&id);
            return Ok(match is_over {
                true => ThreadStands::Deleted,
                false => ThreadStands::Deleting,
            });
        }
        let moved = self.chats.read(thread)?;
        if moved.is_some_and(|chat| chat.began_here()) {
            return Ok(ThreadStands::Moves);
        }
        let closed = self
            .saved
            .thread_closed(&id)
            .await
            .map_err(|error| unread(error.to_string()))?;
        Ok(if closed {
            ThreadStands::Closed
        } else {
            ThreadStands::Open
        })
    }
}
