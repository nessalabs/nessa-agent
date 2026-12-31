use super::super::{
    load_conversation,
    sending::{turn_origins::TurnOrigin, turn_standing::TurnStanding},
    supervised, ConversationCaller, ConversationError, ConversationId, ConversationService,
    LiveConversation, SubmissionMode, SubmittedMessage,
};
use crate::application::{AskedTurn, AsksToCombine, StillOpen, WorkOutcome};
use std::sync::Arc;

const COMBINED_SURFACE: &str = "nessa.combined-work";
const ENDED_WELL: &str = "completed";
const MOST_NAMED: usize = 50;

impl ConversationService {
    pub(super) async fn turn_that_combined(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<String>, ConversationError> {
        let asked = match self.copies_here(id)? {
            Some(copies) => copies.asked_to_combine(&self.copy_holder(id)?)?,
            None => None,
        };
        let Some(asked) = asked else {
            return Ok(None);
        };
        let ended = self.how_it_ended(&asked, caller).await?;
        Ok(ended.and_then(|(outcome, _)| (outcome == ENDED_WELL).then_some(asked.turn)))
    }

    async fn how_it_ended(
        &self,
        asked: &AskedTurn,
        caller: &ConversationCaller,
    ) -> Result<Option<(&'static str, String)>, ConversationError> {
        let standing = self
            .turn_standing(&asked.asked_in, caller, &asked.turn)
            .await;
        Ok(match standing {
            Ok(TurnStanding::Ended { turn, outcome, .. }) => Some((outcome, turn)),
            Ok(TurnStanding::NoSuchTurn | TurnStanding::Working { .. })
            | Err(ConversationError::NotFound | ConversationError::Deleted) => None,
            Err(error) => return Err(error),
        })
    }

    pub(super) async fn what_is_open(
        &self,
        id: &ConversationId,
        open: StillOpen,
        caller: &ConversationCaller,
    ) -> Result<(bool, Vec<String>), ConversationError> {
        let StillOpen {
            asked,
            marked,
            bare,
            needs_press,
        } = open;
        let standing = self
            .turn_standing(&asked.asked_in, caller, &asked.turn)
            .await;
        Ok(match standing {
            Ok(TurnStanding::Working { .. }) => (true, Vec::new()),
            Ok(TurnStanding::Ended { turn, outcome, .. }) if outcome == ENDED_WELL => {
                let is_tried = needs_press
                    || !bare.is_empty()
                    || !self.is_last(&asked.asked_in, &turn, caller).await?;
                if !is_tried {
                    let (service, id) = (self.clone(), id.clone());
                    self.spawn_task(async move { service.finish_combining(&id).await });
                }
                (marked.is_empty() && !is_tried, marked)
            }
            Ok(TurnStanding::Ended { .. } | TurnStanding::NoSuchTurn)
            | Err(ConversationError::NotFound | ConversationError::Deleted) => {
                let bare = bare.into_iter().filter(|file| !marked.contains(file));
                let bare: Vec<_> = bare.collect();
                (false, marked.into_iter().chain(bare).collect())
            }
            Err(error) => return Err(error),
        })
    }

    pub(super) async fn ask_to_combine(
        &self,
        id: &ConversationId,
        caller: ConversationCaller,
        asks: AsksToCombine,
    ) -> WorkOutcome {
        let files: Vec<_> = asks.marked.iter().chain(&asks.bare).cloned().collect();
        let message = SubmittedMessage {
            text: in_words(&asks),
            ..Default::default()
        };
        let caller = ConversationCaller {
            action_id: asks.turn.clone(),
            ..caller
        };
        let sent = self
            .submit(
                id.clone(),
                caller,
                asks.turn,
                message,
                SubmissionMode::Queue,
            )
            .await;
        match sent {
            Ok(_) => WorkOutcome::Combining(files),
            Err(error) => {
                tracing::warn!(%error, %id, "a chat was not asked to combine its work");
                WorkOutcome::Conflict(files)
            }
        }
    }

    pub(in crate::application::service) async fn turn_is_over(
        &self,
        id: &ConversationId,
        live: Arc<LiveConversation>,
    ) {
        self.after_settle(id, live).await;
        let (service, id) = (self.clone(), id.clone());
        self.spawn_task(async move { service.finish_combining(&id).await });
    }

    pub(in crate::application::service) async fn goes_on(
        &self,
        id: &ConversationId,
        turn: &str,
        sent_by: &Option<TurnOrigin>,
    ) -> Result<(), ConversationError> {
        if sent_by.as_ref().is_some_and(|origin| !origin.is_a_person()) {
            return Ok(());
        }
        let Some(copies) = self.copies_here(id)? else {
            return Ok(());
        };
        let holder = self.copy_holder(id)?;
        if copies.asked_to_combine(&holder)?.is_none() {
            return Ok(());
        }
        let wrote = AskedTurn {
            asked_in: id.clone(),
            turn: turn.to_owned(),
        };
        copies.person_wrote(holder, wrote).await
    }

    async fn finish_combining(&self, id: &ConversationId) {
        let service = self.clone();
        let changed = (self.inner.live_changes.clone(), id.clone());
        let finished = supervised(async move {
            let done = service.finish_combining_now(&changed.1).await?;
            if done == Some(WorkOutcome::Done) {
                changed.0.publish(&changed.1);
            }
            Ok(())
        });
        match finished.await {
            Ok(()) | Err(ConversationError::TurnRunning) => {}
            Err(error) => {
                tracing::warn!(%error, %id, "combined work was not added by itself");
            }
        }
    }

    async fn finish_combining_now(
        &self,
        id: &ConversationId,
    ) -> Result<Option<WorkOutcome>, ConversationError> {
        let holder = self.copy_holder(id)?;
        let asked = match self.copies_here(id)? {
            Some(copies) => copies.asked_to_combine(&holder)?,
            None => None,
        };
        let Some(asked) = asked else {
            return Ok(None);
        };
        let by = load_conversation(self.inner.metadata.as_ref(), &asked.asked_in).await?;
        let by = by.ok_or(ConversationError::NotFound)?;
        let by = ConversationCaller::owner_of(&by, COMBINED_SURFACE, &asked.turn)?;
        if !self.is_combined(&asked, &by).await? {
            return Ok(None);
        }
        let _threads = self.thread_admission(&asked.asked_in).await;
        let _admission = self.admit().await?;
        self.owner_asks(&asked.asked_in, &by).await?;
        let chats = self.all_touched(&holder, &asked.asked_in)?;
        let _held = self.nothing_starts_in(&chats).await?;
        self.still_stands(&holder).await?;
        self.none_works(&chats).await?;
        if !self.is_combined(&asked, &by).await? {
            return Ok(None);
        }
        let Some(copies) = self.copies_here(&asked.asked_in)? else {
            return Ok(None);
        };
        copies.add_combined(holder, asked.turn).await.map(Some)
    }

    async fn is_combined(
        &self,
        asked: &AskedTurn,
        by: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let Some((ENDED_WELL, turn)) = self.how_it_ended(asked, by).await? else {
            return Ok(false);
        };
        self.is_last(&asked.asked_in, &turn, by).await
    }

    async fn is_last(
        &self,
        id: &ConversationId,
        turn: &str,
        by: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let last = self.last_turn_standing(id, by).await?;
        Ok(matches!(last, TurnStanding::Ended { turn: last, .. } if last == turn))
    }
}

fn named(files: &[String]) -> String {
    let mut said: Vec<_> = files
        .iter()
        .take(MOST_NAMED)
        .map(|file| format!("- {file:?}"))
        .collect();
    if files.len() > MOST_NAMED {
        said.push(format!("- and {} more", files.len() - MOST_NAMED));
    }
    said.join("\n")
}

fn in_words(asks: &AsksToCombine) -> String {
    let AsksToCombine {
        work,
        target,
        into,
        marked,
        bare,
        ..
    } = asks;
    let mut said = vec![format!(
        "Combine your work with what others changed on {into} meanwhile. Both versions are now \
         in your folder. Keep what each side meant to do."
    )];
    if !marked.is_empty() {
        said.push(format!(
            "These files hold both versions between marks. Yours starts at `<<<<<<< {work}`, \
             the other one ends at `>>>>>>> {target}`:\n{}",
            named(marked)
        ));
    }
    if !bare.is_empty() {
        said.push(format!(
            "These have no marks, because one side deleted or replaced them, or they aren't \
             text. Compare `git show {work}:<file>` (yours) with `git show {target}:<file>`, \
             and keep the right one:\n{}",
            named(bare)
        ));
    }
    said.push(
        "Remove every mark, the `=======` line between the two versions too, then run the \
         checks that fit. Don't commit, merge or push: Nessa \
         adds the result. If you can't tell what is right, leave that place as it is and ask me."
            .to_owned(),
    );
    said.join("\n\n")
}
