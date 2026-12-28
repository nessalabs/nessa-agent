use super::limits::{
    LEAST_TRYING_SECONDS, LONGEST_HOLD_SECONDS, MAX_CLOUD_DEAD_LETTERS, MAX_CLOUD_HOOKS,
    MAX_SAVED_ADDRESS_BYTES, MAX_SAVED_BYTES, MAX_UNFINISHED_CHANGES, MOST_BETWEEN_TRIES_SECONDS,
    NEW_ADDRESS_BYTES,
};
use super::place::{Missed, Place};
use super::types::{
    DeadLetterEntry, DeadLetterReason, HookId, HookProblem, HookRecord, HookSigningSecret,
};
use super::weight;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InboxOwner {
    pub account: String,
    pub device: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenChat {
    pub order: u64,
    pub conversation_id: String,
    pub held_seconds: u64,
    pub tried_seconds: u64,
    pub last_tried_seconds: u64,
}

impl ChosenChat {
    pub fn new(order: u64, conversation_id: String, now_seconds: u64) -> Self {
        Self {
            order,
            conversation_id,
            held_seconds: 0,
            tried_seconds: 0,
            last_tried_seconds: now_seconds,
        }
    }

    pub fn tried_again(self, now_seconds: u64) -> Self {
        let since_last = now_seconds.saturating_sub(self.last_tried_seconds);
        let counted = since_last.min(MOST_BETWEEN_TRIES_SECONDS);
        Self {
            held_seconds: self.held_seconds.saturating_add(since_last),
            tried_seconds: (self.tried_seconds + counted).min(LONGEST_HOLD_SECONDS),
            last_tried_seconds: now_seconds,
            ..self
        }
    }

    pub fn has_held_too_long(&self) -> bool {
        self.held_seconds >= LONGEST_HOLD_SECONDS && self.tried_seconds >= LEAST_TRYING_SECONDS
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnfinishedHook {
    pub request: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HooksState {
    pub owner: Option<InboxOwner>,
    pub place: Place,
    pub chosen: Option<ChosenChat>,
    pub hooks: Vec<HookRecord>,
    pub dead_letters: Vec<DeadLetterEntry>,
    pub unfinished: Vec<UnfinishedHook>,
    pub leaving: Vec<HookId>,
}

impl HooksState {
    pub fn of(self, owner: &InboxOwner) -> Self {
        if self.owner.as_ref() == Some(owner) {
            return self;
        }
        Self {
            owner: Some(owner.clone()),
            ..Self::default()
        }
    }

    pub fn has_work(&self) -> bool {
        !self.hooks.is_empty() || self.has_loose_ends()
    }

    pub fn has_loose_ends(&self) -> bool {
        !self.unfinished.is_empty() || !self.leaving.is_empty()
    }

    pub fn hook(&self, hook_id: &str) -> Option<&HookRecord> {
        self.hooks
            .iter()
            .find(|hook| hook.hook_id().as_str() == hook_id)
    }

    pub fn hook_mut(&mut self, hook_id: &str) -> Option<&mut HookRecord> {
        self.hooks
            .iter_mut()
            .find(|hook| hook.hook_id().as_str() == hook_id)
    }

    pub fn begins_hook(&mut self, unfinished: UnfinishedHook) -> Result<(), HookProblem> {
        let made = self.hooks.len() + self.unfinished.len();
        let new = (self.unfinished.len() + 1) * NEW_ADDRESS_BYTES;
        let is_full = made >= MAX_CLOUD_HOOKS
            || weight::addresses(self) + new > MAX_SAVED_ADDRESS_BYTES
            || self.unfinished.len() + self.leaving.len() >= MAX_UNFINISHED_CHANGES;
        if is_full {
            return Err(HookProblem::LimitReached);
        }
        self.unfinished.push(unfinished);
        self.makes_room();
        Ok(())
    }

    pub fn gives_secret(
        &mut self,
        hook_id: &str,
        secret: HookSigningSecret,
    ) -> Result<(), HookProblem> {
        let hook = self.hook_mut(hook_id).ok_or(HookProblem::Id)?;
        hook.takes_signing_secret(secret)?;
        if weight::addresses(self) > MAX_SAVED_ADDRESS_BYTES {
            return Err(HookProblem::LimitReached);
        }
        self.makes_room();
        Ok(())
    }

    pub fn finishes_hook(&mut self, request: &str, record: HookRecord) -> bool {
        self.gives_up_hook(request) && {
            self.hooks.push(record);
            self.makes_room();
            true
        }
    }

    pub fn gives_up_hook(&mut self, request: &str) -> bool {
        let before = self.unfinished.len();
        self.unfinished.retain(|one| one.request != request);
        self.unfinished.len() != before
    }

    pub fn takes_hook_back(&mut self, request: &str, hook_id: HookId) {
        if self.gives_up_hook(request) && !self.leaving.contains(&hook_id) {
            self.leaving.push(hook_id);
        }
    }

    pub fn removes_hook(&mut self, hook_id: &HookId) -> Result<(), HookProblem> {
        let at = self
            .hooks
            .iter()
            .position(|hook| hook.hook_id() == hook_id)
            .ok_or(HookProblem::Id)?;
        if self.unfinished.len() + self.leaving.len() >= MAX_UNFINISHED_CHANGES {
            return Err(HookProblem::LimitReached);
        }
        self.hooks.remove(at);
        self.leaving.push(hook_id.clone());
        Ok(())
    }

    pub fn hook_is_gone(&mut self, hook_id: &HookId) {
        self.leaving.retain(|one| one != hook_id);
    }

    pub fn unknown_there<'a>(&'a self, there: &'a [HookId]) -> impl Iterator<Item = &'a HookId> {
        let hooks = self.hooks.iter().map(HookRecord::hook_id);
        hooks.filter(|hook_id| !there.contains(hook_id))
    }

    pub fn agrees_with(&mut self, there: &[HookId]) -> bool {
        self.hooks.retain(|hook| there.contains(hook.hook_id()));
        for hook_id in there {
            let is_known = self.hook(hook_id.as_str()).is_some() || self.leaving.contains(hook_id);
            if is_known {
                continue;
            }
            if self.unfinished.len() + self.leaving.len() >= MAX_UNFINISHED_CHANGES {
                return false;
            }
            self.leaving.push(hook_id.clone());
        }
        self.makes_room();
        true
    }

    pub fn chosen_for(&self, order: u64) -> Option<&ChosenChat> {
        self.chosen.as_ref().filter(|chosen| chosen.order == order)
    }

    pub fn moves_to(&mut self, place: Place) {
        self.place = place;
        self.chosen = None;
    }

    pub fn is_done_with(&mut self, order: u64) {
        self.moves_to(self.place.done_with(order));
    }

    pub fn sets_aside(&mut self, order: u64, entry: DeadLetterEntry) {
        self.is_done_with(order);
        self.pushes(entry);
    }

    pub fn tells_missing(&mut self, place: Place, missed: Missed, now_seconds: u64) {
        let inbox = place.inbox().unwrap_or_default();
        let ending = inbox
            .get(inbox.len().saturating_sub(8)..)
            .unwrap_or_default();
        let id = format!("given_up_{ending}_{}", missed.through);
        let count = missed.through - missed.first + 1;
        let reason = DeadLetterReason::GivenUp;
        let entry = DeadLetterEntry::new(id, None, None, count, now_seconds, reason);
        self.moves_to(place);
        if let Ok(entry) = entry {
            self.pushes(entry);
        }
    }

    pub fn dismisses(&mut self, id: &str) -> bool {
        let before = self.dead_letters.len();
        self.dead_letters.retain(|entry| entry.id() != id);
        self.dead_letters.len() != before
    }

    fn pushes(&mut self, entry: DeadLetterEntry) {
        self.dead_letters.retain(|one| one.id() != entry.id());
        let alike = self.dead_letters.iter().position(|one| one.is_like(&entry));
        let entry = match alike.map(|at| self.dead_letters.remove(at)) {
            Some(earlier) => entry.together_with(&earlier),
            None => entry,
        };
        self.dead_letters.push(entry);
        self.makes_room();
    }

    fn makes_room(&mut self) {
        while self.dead_letters.len() > 1
            && (self.dead_letters.len() > MAX_CLOUD_DEAD_LETTERS
                || weight::whole(self) > MAX_SAVED_BYTES)
        {
            match self.oldest_two_to_fold() {
                Some((earlier, later)) => {
                    let folded = self.dead_letters[later]
                        .clone()
                        .folded_with(&self.dead_letters[earlier]);
                    self.dead_letters[later] = folded;
                    self.dead_letters.remove(earlier);
                }
                None => {
                    self.dead_letters.remove(0);
                }
            }
        }
    }

    fn oldest_two_to_fold(&self) -> Option<(usize, usize)> {
        let lines = &self.dead_letters;
        let mut pairs = lines.iter().enumerate().filter_map(|(at, line)| {
            let mut after = lines.iter().skip(at + 1);
            let next = after.position(|one| one.reason() == line.reason())?;
            Some((at, at + 1 + next))
        });
        let first = pairs.clone().next();
        let is_flood = |&(at, _): &(usize, usize)| lines[at].reason().is_counted_together();
        pairs.find(is_flood).or(first)
    }
}
