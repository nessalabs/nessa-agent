use crate::{application::ChatRecords, domain::ChatRuns};
use futures_util::future::BoxFuture;
use nessa_conversation::application::{FarFolders, FolderRequest, NOT_AWAY};
use nessa_conversation_core::ConversationId;
use nessa_timer::clock::{self, Instant};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::sync::{oneshot, watch, Notify};

const TAKEN_WITHIN: Duration = Duration::from_secs(60);
const HEARD_WITHIN: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_secs(1);
const MOST_HELD: usize = 64;

const UNREACHABLE: &str = "computer_unreachable: the person's computer is off or offline, and nothing was done. Go on without it and say so";
const UNKNOWN: &str = "outcome_unknown: the person's computer went away while it worked on this. A change may or may not have been made, so read it again before you try again";
const TOO_MANY: &str = "too_many_calls: wait for the others first";
const UNREAD: &str = "unavailable: where this chat runs can't be read";
const STOPPED: &str = "stopped";

type Answer = Result<String, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderCall {
    pub id: String,
    pub chat: String,
    pub request: FolderRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Waits { since: Instant },
    Taken { heard: Instant },
}

struct Held {
    call: FolderCall,
    stage: Stage,
    answer: oneshot::Sender<Answer>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    pub call: Option<FolderCall>,
    pub ended: Vec<String>,
}

pub struct FolderCalls {
    records: Arc<dyn ChatRecords>,
    held: Mutex<Vec<Held>>,
    came: Notify,
}

struct Holding<'a> {
    calls: &'a FolderCalls,
    id: String,
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.calls.list().retain(|one| one.call.id != self.id);
        self.calls.came.notify_waiters();
    }
}

impl FolderCalls {
    pub fn new(records: Arc<dyn ChatRecords>) -> Self {
        Self {
            records,
            held: Mutex::default(),
            came: Notify::new(),
        }
    }

    fn list(&self) -> MutexGuard<'_, Vec<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_away(&self, chat: &str) -> Result<(), String> {
        let record = self.records.read(chat).map_err(|error| {
            tracing::warn!(%error, chat, "where a chat runs can't be read");
            UNREAD.to_owned()
        })?;
        let visits = record.is_some_and(|record| {
            matches!(record.runs, ChatRuns::Visits(_)) && record.may_run_here()
        });
        if visits {
            Ok(())
        } else {
            Err(NOT_AWAY.into())
        }
    }

    fn put(&self, call: FolderCall) -> Result<oneshot::Receiver<Answer>, String> {
        let (answer, answered) = oneshot::channel();
        let mut held = self.list();
        if held.len() >= MOST_HELD {
            return Err(TOO_MANY.into());
        }
        held.push(Held {
            call,
            stage: Stage::Waits {
                since: clock::now(),
            },
            answer,
        });
        drop(held);
        self.came.notify_waiters();
        Ok(answered)
    }

    fn given_up(&self, id: &str) -> Option<&'static str> {
        let mut held = self.list();
        let at = held.iter().position(|one| one.call.id == id)?;
        let why = match held[at].stage {
            Stage::Waits { since } if clock::now() - since >= TAKEN_WITHIN => UNREACHABLE,
            Stage::Taken { heard } if clock::now() - heard >= HEARD_WITHIN => UNKNOWN,
            _ => return None,
        };
        held.swap_remove(at);
        Some(why)
    }

    async fn asked(
        &self,
        chat: String,
        request: FolderRequest,
        mut stop: watch::Receiver<bool>,
    ) -> Answer {
        self.is_away(&chat)?;
        let is_change = request.is_change();
        let id = uuid::Uuid::new_v4().to_string();
        let mut answered = self.put(FolderCall {
            id: id.clone(),
            chat,
            request,
        })?;
        let _holding = Holding {
            calls: self,
            id: id.clone(),
        };
        loop {
            tokio::select! {
                answer = &mut answered => {
                    return answer.unwrap_or_else(|_| Err(UNKNOWN.into()));
                }
                _ = stop.wait_for(|stop| *stop) => {
                    let was_waiting = self.takes_back(&id);
                    let may_be_done = is_change && !was_waiting;
                    let ended = if may_be_done { UNKNOWN } else { STOPPED };
                    return answered.try_recv().unwrap_or_else(|_| Err(ended.into()));
                }
                () = clock::sleep(LOOK_EVERY) => {
                    if let Some(why) = self.given_up(&id) {
                        return Err(why.into());
                    }
                }
            }
        }
    }

    fn takes_back(&self, id: &str) -> bool {
        let mut held = self.list();
        let waits = held
            .iter()
            .position(|one| one.call.id == id && matches!(one.stage, Stage::Waits { .. }));
        waits.map(|at| held.swap_remove(at)).is_some()
    }

    fn still_working(&self, working: &[String]) {
        for one in self.list().iter_mut() {
            if let Stage::Taken { heard } = &mut one.stage {
                if working.contains(&one.call.id) {
                    *heard = clock::now();
                }
            }
        }
    }

    fn next(&self, chats: &[String]) -> Option<FolderCall> {
        let mut held = self.list();
        let one = held.iter_mut().find(|one| {
            matches!(one.stage, Stage::Waits { .. }) && chats.contains(&one.call.chat)
        })?;
        one.stage = Stage::Taken {
            heard: clock::now(),
        };
        Some(one.call.clone())
    }

    fn ended(&self, working: &[String]) -> Vec<String> {
        let held = self.list();
        let is_held = |id: &&String| held.iter().any(|one| one.call.id == **id);
        working.iter().filter(|id| !is_held(id)).cloned().collect()
    }

    pub async fn take(&self, chats: &[String], working: &[String], most: Duration) -> Fetched {
        self.still_working(working);
        let until = clock::now() + most;
        loop {
            let came = self.came.notified();
            let call = self.next(chats);
            let ended = self.ended(working);
            if call.is_some() || !ended.is_empty() {
                return Fetched { call, ended };
            }
            if clock::timeout_at(until, came).await.is_err() {
                return Fetched::default();
            }
        }
    }

    pub fn chat_of(&self, id: &str) -> Option<String> {
        let held = self.list();
        let mut held = held.iter();
        held.find(|one| one.call.id == id)
            .map(|one| one.call.chat.clone())
    }

    pub fn answer(&self, id: &str, answer: Answer) {
        let mut held = self.list();
        let taken = held
            .iter()
            .position(|one| one.call.id == id && matches!(one.stage, Stage::Taken { .. }));
        if let Some(at) = taken {
            let _ = held.swap_remove(at).answer.send(answer);
        }
    }
}

impl FarFolders for FolderCalls {
    fn ask(
        &self,
        conversation: ConversationId,
        request: FolderRequest,
        stop: watch::Receiver<bool>,
    ) -> BoxFuture<'_, Answer> {
        Box::pin(self.asked(conversation.to_string(), request, stop))
    }
}
