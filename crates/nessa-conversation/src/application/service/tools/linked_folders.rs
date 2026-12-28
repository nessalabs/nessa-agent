use super::directory_tools::{call_of, manage, FolderGrantError, Walk, LOCAL_ENVIRONMENT};
use crate::application::{
    carry_out, fit_one_list, inside, is_link_of, link_of, AgentToolSource, Asked,
    ConversationCaller, ConversationError, ConversationService, DirectoryAccess, DirectoryApproval,
    DirectoryCall, DirectoryChange, DirectoryFiles, DirectoryOperation, DirectoryTarget,
    FarFolders, FolderAsk, FolderAskEnd, FolderRequest, LinkedFolder, WalkRefusal, FOLDER_ASK_WAIT,
    MAX_FOLDER_WHY_CHARS, NOT_AWAY,
};
use crate::domain::{
    ChannelId, DirectoryCapabilities, DirectoryCapability, DirectoryConstraint, DirectoryGrant,
    DirectoryResource, DirectorySubject, DirectorySubjectKind, MAX_DIRECTORY_PATH_BYTES,
};
use nessa_conversation_core::ConversationId;
use std::sync::Arc;
use tokio::sync::watch;

const UNAVAILABLE: &str = "directory_unavailable";
const NOT_LINKED: &str =
    "folder_not_linked: ask for the folder first, and say what you need it for";
const NOT_A_PATH: &str = "bad_path: give the whole path on the person's computer, without ..";
const NO_PROJECT: &str = "no_project: this chat is in no project, and a folder is linked to one";
const TOO_LONG: &str =
    "too_large: one request takes about 45 KB. Write a first part, then add the rest with edits";
const NOT_RECORDED: &str = "not_recorded: the decision could not be recorded, so nothing ran";
const NOT_A_FOLDER: &str = "cannot_link: name a folder that is there, by its whole path";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderUser {
    pub conversation: ConversationId,
    pub machine: String,
    pub person: String,
    pub call: String,
}

fn links(
    directory: &DirectoryAccess,
    project: &ChannelId,
) -> Result<Vec<(DirectorySubject, String)>, FolderGrantError> {
    let held = directory.list().map_err(FolderGrantError::from)?;
    let links = held.into_iter().filter_map(|(subject, constraint)| {
        let DirectoryConstraint::Live { resource, .. } = constraint else {
            return None;
        };
        is_link_of(project, &subject).then(|| (subject, resource.canonical_path().to_owned()))
    });
    Ok(links.collect())
}

fn link_with(
    directory: &DirectoryAccess,
    project: &ChannelId,
    place: &str,
) -> Result<Option<(DirectorySubject, String)>, FolderGrantError> {
    let links = links(directory, project)?.into_iter();
    Ok(links
        .filter(|(_, root)| inside(root, place).is_some())
        .max_by_key(|(_, root)| root.len()))
}

fn refuse(
    directory: &DirectoryAccess,
    subject: &DirectorySubject,
    is_change: bool,
    named: &str,
    call: &DirectoryCall,
    why: &str,
) -> String {
    let within = false;
    let operation = if is_change {
        let approval = DirectoryApproval::not_asked();
        DirectoryOperation::Write { within, approval }
    } else {
        DirectoryOperation::Read { within }
    };
    let decided = directory.decide_and_audit(subject, &operation, named, call, None);
    let why = if decided.recorded { why } else { NOT_RECORDED };
    why.to_owned()
}

enum Stage {
    LookedUp,
    NoFolder,
    AlreadyLinked,
    LinksUnread,
    Shown(Asked),
}

struct Question {
    directory: Arc<DirectoryAccess>,
    subject: DirectorySubject,
    named: String,
    call: DirectoryCall,
    stage: Stage,
}

impl Question {
    async fn answered(&mut self) -> FolderAskEnd {
        match &mut self.stage {
            Stage::Shown(asked) => asked.wait(FOLDER_ASK_WAIT).await,
            _ => FolderAskEnd::NoAnswer,
        }
    }

    fn answered_already(&mut self) -> Option<FolderAskEnd> {
        let Stage::Shown(asked) = &mut self.stage else {
            return None;
        };
        let end = asked.end();
        let is_answered = !matches!(
            end,
            FolderAskEnd::TakenBack | FolderAskEnd::TakenBackDuringAnswer
        );
        is_answered.then_some(end)
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        let why = match &mut self.stage {
            Stage::LookedUp => "the person wasn't asked",
            Stage::NoFolder => "no folder is there to link",
            Stage::AlreadyLinked => "the person wasn't asked: the folder is linked already",
            Stage::LinksUnread => "the linked folders could not be read",
            Stage::Shown(asked) => match asked.end() {
                FolderAskEnd::Allowed | FolderAskEnd::Denied => return,
                FolderAskEnd::NoAnswer => "the person didn't answer",
                FolderAskEnd::LeftProject => "the chat left the project",
                FolderAskEnd::TakenBack => "taken back before the person answered",
                FolderAskEnd::TakenBackDuringAnswer => {
                    "taken back while the person's answer was carried out"
                }
            },
        };
        self.directory
            .record_unanswered(&self.subject, &self.named, why, &self.call);
    }
}

fn note_ask(
    directory: &DirectoryAccess,
    subject: &DirectorySubject,
    named: &str,
    call: &DirectoryCall,
) -> Result<(), String> {
    let operation = DirectoryOperation::Manage {
        action: "ask",
        paired: true,
        owns_target: false,
        target_active: false,
    };
    let decided = directory.decide_and_audit(subject, &operation, named, call, None);
    decided.refusal().map_or(Ok(()), Err)
}

fn use_folder(
    directory: &DirectoryAccess,
    files: &dyn DirectoryFiles,
    project: &ChannelId,
    request: &FolderRequest,
    call: &DirectoryCall,
) -> Result<String, String> {
    let refused = |named: &str, why| {
        let subject = link_of(project, named).map_err(|_| UNAVAILABLE)?;
        let is_change = request.is_change();
        Err(refuse(directory, &subject, is_change, named, call, why))
    };
    let Some(place) = files.place(request.path()) else {
        return refused(request.path(), NOT_A_PATH);
    };
    let link = link_with(directory, project, &place).map_err(|_| UNAVAILABLE)?;
    let Some((subject, root)) = link else {
        return refused(&place, NOT_LINKED);
    };
    let within = inside(&root, &place).unwrap_or_default();
    let approval = request.is_change().then(DirectoryApproval::not_asked);
    Walk::new(directory, files, &subject, within)?.carry_out(
        directory,
        &subject,
        approval,
        &place,
        call,
        |file| carry_out(request, file),
    )?
}

impl ConversationService {
    pub fn bind_far_folders(&self, far: Arc<dyn FarFolders>) {
        assert!(
            self.inner.tools.far_folders.set(far).is_ok(),
            "far_folders wired once"
        );
    }

    pub async fn ask_far_folder(
        &self,
        source: &AgentToolSource,
        request: FolderRequest,
        stop: watch::Receiver<bool>,
    ) -> Result<String, String> {
        if !request.fits() {
            return Err(TOO_LONG.into());
        }
        let far = self.inner.tools.far_folders.get().ok_or(NOT_AWAY)?;
        far.ask(source.conversation().clone(), request, stop).await
    }

    pub fn folder_ask(&self, conversation: &str) -> Option<FolderAsk> {
        self.inner.tools.folder_asks.of(conversation)
    }

    pub async fn use_linked_folder(
        &self,
        by: FolderUser,
        request: FolderRequest,
    ) -> Result<String, String> {
        if request.path().len() > MAX_DIRECTORY_PATH_BYTES {
            return Err("path_too_long".into());
        }
        let project = self.channel_id_of(&by.conversation).await;
        let project = project
            .map_err(|_| UNAVAILABLE)?
            .filter(|project| !project.is_default());
        let (directory, files) = self.directory()?;
        let call = DirectoryCall {
            conversation: by.conversation.to_string(),
            call: by.call,
            initiator: by.person,
            surface: by.machine,
        };
        let Some(project) = project else {
            let kind = DirectorySubjectKind::Principal;
            let person =
                DirectorySubject::new(kind, call.initiator.clone()).map_err(|_| UNAVAILABLE)?;
            return nessa_telemetry::blocking(move || {
                let (is_change, named) = (request.is_change(), request.path());
                Err(refuse(
                    &directory, &person, is_change, named, &call, NO_PROJECT,
                ))
            })
            .await
            .map_err(|_| UNAVAILABLE.to_owned())?;
        };
        if let FolderRequest::Ask { path, why } = request {
            return self.ask_for_folder(call, project, path, why).await;
        }
        nessa_telemetry::blocking(move || {
            use_folder(&directory, files.as_ref(), &project, &request, &call)
        })
        .await
        .map_err(|_| UNAVAILABLE.to_owned())?
    }

    async fn ask_for_folder(
        &self,
        call: DirectoryCall,
        project: ChannelId,
        path: String,
        why: String,
    ) -> Result<String, String> {
        let why = why.trim().to_owned();
        if why.is_empty()
            || why.chars().count() > MAX_FOLDER_WHY_CHARS
            || why.chars().any(char::is_control)
        {
            return Err("bad_reason: say in one line what you need the folder for".into());
        }
        let (directory, files) = self.directory()?;
        let conversation = call.conversation.clone();
        let (folder, mut question) = {
            let (directory, project) = (directory.clone(), project.clone());
            nessa_telemetry::blocking(move || {
                let subject = link_of(&project, &path).map_err(|_| UNAVAILABLE)?;
                note_ask(&directory, &subject, &path, &call)?;
                let place = files.place(&path);
                let mut question = Question {
                    directory,
                    subject,
                    named: path,
                    call,
                    stage: Stage::LookedUp,
                };
                let Some(folder) = place.and_then(|place| files.folder(&place).ok()) else {
                    question.stage = Stage::NoFolder;
                    return Err(NOT_A_FOLDER.into());
                };
                question.subject = link_of(&project, &folder).map_err(|_| UNAVAILABLE)?;
                question.named.clone_from(&folder);
                Ok::<_, String>((folder, question))
            })
            .await
            .map_err(|_| UNAVAILABLE.to_owned())??
        };
        let asked = self.inner.tools.folder_asks.open(FolderAsk {
            id: uuid::Uuid::new_v4().to_string(),
            conversation,
            project: project.clone(),
            path: folder.clone(),
            why,
        })?;
        question.stage = Stage::Shown(asked);
        let link = {
            let (directory, folder) = (directory.clone(), folder.clone());
            nessa_telemetry::blocking(move || link_with(&directory, &project, &folder)).await
        };
        let linked = || format!("{folder} is linked: every chat of this project may use it");
        let unasked = match link {
            Ok(Ok(None)) => None,
            Ok(Ok(Some(_))) => Some((Stage::AlreadyLinked, Ok(linked()))),
            Ok(Err(_)) | Err(_) => Some((Stage::LinksUnread, Err(UNAVAILABLE.into()))),
        };
        let end = match unasked {
            None => question.answered().await,
            Some((stage, told)) => match question.answered_already() {
                Some(end) => end,
                None => {
                    question.stage = stage;
                    return told;
                }
            },
        };
        drop(question);
        match end {
            FolderAskEnd::Allowed => Ok(linked()),
            FolderAskEnd::Denied => {
                Err("denied: the person said no. Don't ask for this folder again".into())
            }
            FolderAskEnd::LeftProject => {
                Err("left_project: this chat isn't in that project any more. Ask again if you still need the folder".into())
            }
            FolderAskEnd::NoAnswer
            | FolderAskEnd::TakenBack
            | FolderAskEnd::TakenBackDuringAnswer => {
                Err("no_answer: the person hasn't answered. Go on without it, or end your turn and ask them".into())
            }
        }
    }

    async fn may_link(
        &self,
        caller: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<DirectoryTarget, FolderGrantError> {
        match self.authorize_channel_settings(caller, project).await {
            Ok(()) => Ok(DirectoryTarget {
                owned: true,
                active: true,
            }),
            Err(ConversationError::Unavailable | ConversationError::Storage(_)) => {
                Err(FolderGrantError::Unavailable)
            }
            Err(_) => Ok(DirectoryTarget {
                owned: false,
                active: true,
            }),
        }
    }

    pub async fn link_folder(
        &self,
        caller: &ConversationCaller,
        project: &ChannelId,
        path: String,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<LinkedFolder, FolderGrantError> {
        self.link(caller, project, path, None, change, paired).await
    }

    async fn link(
        &self,
        caller: &ConversationCaller,
        project: &ChannelId,
        path: String,
        asked_by: Option<String>,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<LinkedFolder, FolderGrantError> {
        let target = self.may_link(caller, project).await?;
        let (directory, files) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        let of = project.clone();
        let path = nessa_telemetry::blocking(move || {
            let stays_as_shown = |now: &str| {
                let Some(asked_by) = asked_by.as_ref().filter(|_| now != path) else {
                    return Ok(());
                };
                let subject = link_of(&of, &path).map_err(|_| FolderGrantError::Invalid)?;
                let why = "the path of the folder that was shown leads elsewhere now";
                let call = DirectoryCall {
                    conversation: asked_by.clone(),
                    ..call_of(&change)
                };
                directory.record_unanswered(&subject, &path, why, &call);
                Err(FolderGrantError::Unusable(WalkRefusal::Missing))
            };
            let place = files.place(&path).ok_or(FolderGrantError::Invalid)?;
            stays_as_shown(&place)?;
            let subject = link_of(&of, &place).map_err(|_| FolderGrantError::Invalid)?;
            manage(
                &directory, &subject, "share", &place, paired, target, &change,
            )?;
            let folder = files.folder(&place).map_err(FolderGrantError::Unusable)?;
            stays_as_shown(&folder)?;
            let both = [DirectoryCapability::Read, DirectoryCapability::Write];
            let grant = DirectoryCapabilities::new(&both)
                .and_then(|both| DirectoryGrant::new(both, Vec::new()))
                .map_err(|_| FolderGrantError::Invalid)?;
            let resource =
                DirectoryResource::from_canonical(LOCAL_ENVIRONMENT.into(), folder.clone())
                    .map_err(|_| FolderGrantError::Invalid)?;
            let subject = link_of(&of, &folder).map_err(|_| FolderGrantError::Invalid)?;
            let _change = directory.one_change_at_a_time();
            let mut held = links(&directory, &of)?;
            if held.iter().all(|(link, _)| *link != subject) {
                held.push((subject.clone(), folder.clone()));
                if !fit_one_list(held.iter().map(|(_, path)| path)) {
                    return Err(FolderGrantError::TooMany);
                }
            }
            directory.share(&subject, &resource, &grant, &change)?;
            Ok::<_, FolderGrantError>(folder)
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)??;
        self.inner.tools.folder_asks.linked(project, &path);
        Ok(LinkedFolder { path })
    }

    pub async fn unlink_folder(
        &self,
        caller: &ConversationCaller,
        project: &ChannelId,
        path: &str,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<bool, FolderGrantError> {
        let target = self.may_link(caller, project).await?;
        let (directory, files) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        let (project, path) = (project.clone(), path.to_owned());
        nessa_telemetry::blocking(move || {
            let held = links(&directory, &project)?;
            let is_held = held.iter().any(|(_, root)| *root == path);
            let path = match files.place(&path) {
                Some(place) if !is_held => place,
                _ => path,
            };
            let subject = link_of(&project, &path).map_err(|_| FolderGrantError::Invalid)?;
            manage(
                &directory, &subject, "revoke", &path, paired, target, &change,
            )?;
            let revoked = directory.revoke(&subject, &change)?;
            Ok(revoked.is_some())
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)?
    }

    pub async fn linked_folders(
        &self,
        caller: &ConversationCaller,
        project: &ChannelId,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<Vec<LinkedFolder>, FolderGrantError> {
        let target = self.may_link(caller, project).await?;
        if !target.owned {
            return Err(FolderGrantError::NotAllowed);
        }
        let (directory, _) = self
            .directory()
            .map_err(|_| FolderGrantError::Unavailable)?;
        let project = project.clone();
        let links = nessa_telemetry::blocking(move || {
            let all = link_of(&project, "").map_err(|_| FolderGrantError::Invalid)?;
            manage(&directory, &all, "list", "list", paired, target, &change)?;
            links(&directory, &project)
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)??;
        let mut links: Vec<_> = links
            .into_iter()
            .map(|(_, path)| LinkedFolder { path })
            .collect();
        links.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(links)
    }

    pub async fn answer_folder_ask(
        &self,
        caller: &ConversationCaller,
        ask: &str,
        allow: bool,
        change: DirectoryChange,
        paired: bool,
    ) -> Result<(), FolderGrantError> {
        let asks = &self.inner.tools.folder_asks;
        let answering = asks.answering(ask).await.ok_or(FolderGrantError::Gone)?;
        let asked = answering.ask.clone();
        let chat = ConversationId::new(&asked.conversation);
        let chat = chat.map_err(|_| FolderGrantError::Unavailable)?;
        let project = self.channel_id_of(&chat).await;
        if project.map_err(|_| FolderGrantError::Unavailable)? != Some(asked.project.clone()) {
            asks.answer(ask, FolderAskEnd::LeftProject);
            return Err(FolderGrantError::Gone);
        }
        if allow {
            let by = Some(asked.conversation);
            self.link(caller, &asked.project, asked.path, by, change, paired)
                .await?;
            return Ok(());
        }
        let target = self.may_link(caller, &asked.project).await?;
        let (directory, _) = self
            .directory()
            .map_err(|_| FolderGrantError::NotRecorded)?;
        nessa_telemetry::blocking(move || {
            let subject = link_of(&asked.project, &asked.path);
            let subject = subject.map_err(|_| FolderGrantError::Invalid)?;
            let named = &asked.path;
            manage(
                &directory, &subject, "refuse", named, paired, target, &change,
            )
        })
        .await
        .map_err(|_| FolderGrantError::Unavailable)??;
        if asks.answer(ask, FolderAskEnd::Denied) {
            Ok(())
        } else {
            Err(FolderGrantError::Gone)
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../../../tests/conversation/linked_folders.rs"]
mod tests;
