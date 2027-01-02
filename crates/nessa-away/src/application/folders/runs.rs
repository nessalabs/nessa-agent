use super::{heard, FolderCall};
use crate::{
    application::{Aways, CallsAs, ChatRecords, FarMachine},
    domain::{AwayError, ChatRuns},
};
use async_trait::async_trait;
use futures_util::{stream::FuturesUnordered, StreamExt};
use nessa_away_core::{Stands, Work};
use nessa_contract_machines::shapes::{FolderCallsAnswerParams, FolderCallsTakeResult};
use nessa_conversation::application::{FolderAsk, FolderRequest};
use nessa_timer::again::contained;
use nessa_timer::clock::{self, Instant};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    future::Future,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::{watch, Notify};

const ANSWER_TRIES: u32 = 6;
const LONGEST_WAIT: Duration = Duration::from_secs(30);
const MOST_AT_ONCE: usize = 64;
const MOST_NAMED: usize = 500;
const ONE_SWEEP: Duration = Duration::from_secs(25);
const SAYS_EVERY: Duration = Duration::from_secs(10);
const QUICKEST_ROUND: Duration = Duration::from_secs(1);
const UNKNOWN_THERE: &str = "not_supported";
const LEFT: &str = "stopped: the chat no longer runs there";

#[async_trait]
pub trait FoldersHere: Send + Sync {
    fn asks(&self, chat: &str) -> Option<FolderAsk>;
    async fn use_folder(
        &self,
        call: &FolderCall,
        machine: &str,
        who: &str,
    ) -> Result<String, String>;
}

#[derive(Clone, Copy, Debug)]
pub struct FolderRunSettings {
    pub look_every: Duration,
    pub first_wait: Duration,
    pub quiet_after: Duration,
    pub too_old_for: Duration,
}

pub struct FolderRuns {
    aways: Arc<Aways>,
    records: Arc<dyn ChatRecords>,
    folders: Arc<dyn FoldersHere>,
    settings: FolderRunSettings,
    noticed: Mutex<Option<Instant>>,
    too_old: Mutex<HashMap<String, Instant>>,
    wakes: Notify,
}

struct Link<'a> {
    runs: &'a FolderRuns,
    machine: &'a str,
    who: &'a str,
    far: Mutex<Option<Arc<dyn FarMachine>>>,
    chats: watch::Sender<Vec<String>>,
    ended: watch::Sender<HashSet<String>>,
}

impl Link<'_> {
    fn known(&self) -> std::sync::MutexGuard<'_, Option<Arc<dyn FarMachine>>> {
        self.far.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, AwayError> {
        let known = self.known().clone();
        let far = match known {
            Some(far) => far,
            None => {
                let machines = &self.runs.aways.machines;
                let far = machines.reach(self.machine, self.who).await?;
                *self.known() = Some(far.clone());
                far
            }
        };
        let answer = far.call(CallsAs::Window, method, params).await;
        if matches!(answer, Err(AwayError::Lost(_))) {
            *self.known() = None;
        }
        answer
    }

    async fn take(
        &self,
        chats: &[String],
        working: Vec<String>,
        most: Duration,
    ) -> Result<FolderCallsTakeResult, AwayError> {
        let params = json!({
            "requestId": uuid::Uuid::new_v4().to_string(),
            "sessionIds": chats,
            "workingCallIds": working,
            "waitSeconds": most.as_secs(),
        });
        let taken = self.call("folderCalls.take", params).await?;
        serde_json::from_value(taken).map_err(|error| AwayError::Unreadable(error.to_string()))
    }

    async fn answer(&self, id: &str, answer: Result<String, String>) {
        let done = answer.is_ok();
        let said = answer.unwrap_or_else(|why| why);
        let params = json!(FolderCallsAnswerParams {
            request_id: id.to_owned(),
            call_id: id.to_owned(),
            done,
            said,
        });
        let mut wait = self.runs.settings.first_wait;
        for _ in 0..ANSWER_TRIES {
            match self.call("folderCalls.answer", params.clone()).await {
                Ok(_) => return,
                Err(error) => {
                    tracing::warn!(%error, call = id, "what came of a folder request isn't told yet");
                }
            }
            clock::sleep(wait).await;
            wait = (wait * 2).min(LONGEST_WAIT);
        }
    }

    fn still_wanted(&self, in_hand: &HashSet<String>) -> Vec<String> {
        let ended = self.ended.borrow();
        in_hand.difference(&ended).cloned().collect()
    }

    fn hear_ended(&self, ids: Vec<String>, in_hand: &HashSet<String>) {
        self.ended.send_modify(|ended| {
            ended.extend(ids);
            ended.retain(|id| in_hand.contains(id));
        });
    }

    async fn carries_out(&self, call: FolderCall) -> String {
        let folders = &self.runs.folders;
        let answer = folders.use_folder(&call, self.machine, self.who);
        let answer = if matches!(call.request, FolderRequest::Ask { .. }) {
            let mut chats = self.chats.subscribe();
            let mut ended = self.ended.subscribe();
            tokio::select! {
                answer = answer => answer,
                _ = ended.wait_for(|ended| ended.contains(&call.id)) => return call.id,
                _ = chats.wait_for(|chats| !chats.contains(&call.chat)) => Err(LEFT.into()),
            }
        } else {
            answer.await
        };
        self.answer(&call.id, answer).await;
        call.id
    }
}

struct InHand<F> {
    ids: HashSet<String>,
    running: FuturesUnordered<F>,
}

impl<F: Future<Output = String>> InHand<F> {
    async fn one_ends(&mut self) {
        if let Some(id) = self.running.next().await {
            self.ids.remove(&id);
        }
    }

    async fn meanwhile<T>(&mut self, what: impl Future<Output = T>) -> T {
        tokio::pin!(what);
        loop {
            tokio::select! {
                done = &mut what => return done,
                () = self.one_ends(), if !self.running.is_empty() => {}
            }
        }
    }
}

impl FolderRuns {
    pub fn new(
        aways: Arc<Aways>,
        records: Arc<dyn ChatRecords>,
        folders: Arc<dyn FoldersHere>,
        settings: FolderRunSettings,
    ) -> Self {
        Self {
            aways,
            records,
            folders,
            settings,
            noticed: Mutex::default(),
            too_old: Mutex::default(),
            wakes: Notify::new(),
        }
    }

    pub fn notice(&self) {
        let mut noticed = self.noticed.lock().unwrap_or_else(PoisonError::into_inner);
        *noticed = Some(clock::now());
        self.wakes.notify_one();
    }

    pub fn asks(&self, chat: &str) -> Option<FolderAsk> {
        self.folders.asks(chat)
    }

    fn is_noticed(&self) -> bool {
        let noticed = self.noticed.lock().unwrap_or_else(PoisonError::into_inner);
        noticed.is_some_and(|at| clock::now() - at < self.settings.quiet_after)
    }

    fn is_too_old(&self, machine: &str) -> bool {
        let too_old = self.too_old.lock().unwrap_or_else(PoisonError::into_inner);
        too_old
            .get(machine)
            .is_some_and(|&since| clock::now() - since < self.settings.too_old_for)
    }

    fn there(&self) -> Result<BTreeMap<(String, String), Vec<String>>, AwayError> {
        let (records, _) = self.records.list()?;
        let mut there: BTreeMap<_, Vec<String>> = BTreeMap::new();
        for record in records {
            let ChatRuns::Ours { place, machine } = record.runs else {
                continue;
            };
            if place.work() == Work::There && record.opened {
                there
                    .entry((machine, record.who))
                    .or_default()
                    .push(record.chat);
            }
        }
        Ok(there)
    }

    fn there_for(&self, of: &(String, String)) -> Result<Vec<String>, AwayError> {
        Ok(self.there()?.remove(of).unwrap_or_default())
    }

    async fn serve(&self, machine: &str, who: &str) {
        let link = Link {
            runs: self,
            machine,
            who,
            far: Mutex::default(),
            chats: watch::Sender::default(),
            ended: watch::Sender::default(),
        };
        let of = (machine.to_owned(), who.to_owned());
        let mut in_hand = InHand {
            ids: HashSet::new(),
            running: FuturesUnordered::new(),
        };
        let (mut batches, mut at_rest) = (0, 0);
        let mut wait = self.settings.first_wait;
        let mut rounds = 0;
        loop {
            if !(at_rest < batches || self.is_noticed() || !in_hand.ids.is_empty()) {
                break;
            }
            let began = clock::now();
            let is_full = in_hand.ids.len() >= MOST_AT_ONCE;
            let round = async {
                let chats = self.there_for(&of)?;
                link.chats.send_replace(chats.clone());
                if chats.is_empty()
                    || self.aways.machines.stands(machine).await? != Some(Stands::MayRun)
                {
                    return Ok(None);
                }
                let mut named = chats.clone();
                named.rotate_left(rounds * MOST_NAMED % chats.len());
                named.truncate(if is_full { 0 } else { MOST_NAMED });
                let batches = chats.len().div_ceil(MOST_NAMED);
                let most = match batches {
                    _ if is_full => Duration::ZERO,
                    batches => (ONE_SWEEP / batches as u32).max(QUICKEST_ROUND),
                };
                let working = link.still_wanted(&in_hand.ids);
                let taken = in_hand.meanwhile(link.take(&named, working, most)).await?;
                Ok(Some((chats, taken, batches)))
            };
            let round = round.await;
            let next = match round {
                Ok(None) => break,
                Ok(Some((chats, taken, sweep))) => {
                    wait = self.settings.first_wait;
                    link.hear_ended(taken.ended_call_ids, &in_hand.ids);
                    if is_full {
                        let room = clock::timeout(SAYS_EVERY, in_hand.one_ends());
                        let _ = room.await;
                        continue;
                    }
                    rounds = rounds.wrapping_add(1);
                    batches = sweep;
                    at_rest = if taken.at_work { 0 } else { at_rest + 1 };
                    let call = taken.call.map(heard).transpose();
                    match call {
                        Ok(None) => {}
                        Ok(Some(call)) if chats.contains(&call.chat) => {
                            in_hand.ids.insert(call.id.clone());
                            in_hand.running.push(link.carries_out(call));
                            continue;
                        }
                        Ok(Some(call)) => {
                            tracing::error!(
                                machine,
                                chat = call.chat,
                                "a machine asked for a chat it doesn't run"
                            );
                        }
                        Err(error) => {
                            tracing::warn!(%error, machine, "a folder request can't be read");
                        }
                    }
                    QUICKEST_ROUND.saturating_sub(clock::now() - began)
                }
                Err(AwayError::Refused(code)) if code == UNKNOWN_THERE => {
                    tracing::warn!(machine, "a machine's Nessa takes no folder requests");
                    let mut too_old = self.too_old.lock().unwrap_or_else(PoisonError::into_inner);
                    too_old.insert(machine.to_owned(), clock::now());
                    break;
                }
                Err(error) => {
                    tracing::warn!(%error, machine, "a machine can't be asked for folder requests");
                    let now = wait;
                    wait = (wait * 2).min(LONGEST_WAIT);
                    now
                }
            };
            if !next.is_zero() {
                in_hand.meanwhile(clock::sleep(next)).await;
            }
        }
        link.chats.send_replace(Vec::new());
        while !in_hand.running.is_empty() {
            in_hand.one_ends().await;
        }
    }

    pub async fn keep_serving(self: Arc<Self>) {
        let mut busy = HashSet::new();
        let mut running = FuturesUnordered::new();
        loop {
            let there = self.there().unwrap_or_else(|error| {
                tracing::warn!(%error, "the chats on other machines can't be read");
                BTreeMap::new()
            });
            for of in there.into_keys() {
                if !self.is_noticed() || self.is_too_old(&of.0) || !busy.insert(of.clone()) {
                    continue;
                }
                running.push(async {
                    if let Err(crash) = contained(self.serve(&of.0, &of.1)).await {
                        tracing::error!(%crash, chat = of.0, "serving a chat's linked folders crashed; they are served again later");
                    }
                    of
                });
            }
            let look = clock::sleep(self.settings.look_every);
            tokio::pin!(look);
            loop {
                tokio::select! {
                    Some(of) = running.next() => {
                        busy.remove(&of);
                    }
                    () = self.wakes.notified() => break,
                    () = &mut look => break,
                }
            }
        }
    }
}
