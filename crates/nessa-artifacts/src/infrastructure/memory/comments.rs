use super::{refused, Event, State};
use crate::application::{
    thread_turned, Changed, CommentWrite, CommentWritten, CommentsRead, RecordsError, RepliesRead,
};
use crate::domain::{
    admit_change, ArtifactCommentLimits, CommentChange, CommentId, CommentRefusal, CommentReply,
    CommentThread, Refusal,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_engine::agent_execution::sessions::ArtifactId;
use nessa_protocol::conversation::domain::ConversationId;
use std::collections::HashMap;

#[derive(Clone)]
struct Answer {
    principal: String,
    request: String,
    ask: Sha256Digest,
    thread: CommentId,
    reply: Option<CommentId>,
}

#[derive(Clone, Default)]
pub(super) struct Comments {
    threads: Vec<CommentThread>,
    answers: Vec<Answer>,
}

impl Comments {
    fn thread(&self, id: &CommentId) -> Option<&CommentThread> {
        self.threads.iter().find(|thread| &thread.id == id)
    }

    fn open(&self) -> u32 {
        self.threads
            .iter()
            .filter(|thread| !thread.resolved)
            .count() as u32
    }

    pub(super) fn holds(&self, id: &CommentId) -> bool {
        self.thread(id).is_some()
    }

    fn written(
        &self,
        thread: &CommentId,
        reply: Option<CommentId>,
    ) -> Result<CommentThread, RecordsError> {
        let mut thread = self
            .thread(thread)
            .cloned()
            .ok_or_else(|| RecordsError::Corrupt("a comment that was written".into()))?;
        thread.replies.retain(|kept| Some(kept.id) == reply);
        Ok(thread)
    }

    fn apply(&mut self, write: &CommentWrite) -> Option<CommentId> {
        let next = |position: Option<u64>| position.map_or(1, |position| position + 1);
        match &write.change {
            CommentChange::Thread {
                id,
                version,
                anchor,
                text,
            } => {
                self.threads.push(CommentThread {
                    id: *id,
                    position: next(self.threads.last().map(|thread| thread.position)),
                    version: *version,
                    anchor: anchor.clone(),
                    author: write.author(),
                    text: text.clone(),
                    created_at_ms: write.at_ms,
                    replies: Vec::new(),
                    reply_count: 0,
                    resolved: false,
                });
                None
            }
            CommentChange::Reply { thread, id, text } => {
                let thread = self.threads.iter_mut().find(|kept| &kept.id == thread)?;
                thread.replies.push(CommentReply {
                    id: *id,
                    position: next(thread.replies.last().map(|reply| reply.position)),
                    author: write.author(),
                    text: text.clone(),
                    created_at_ms: write.at_ms,
                });
                thread.reply_count = thread.replies.len();
                Some(*id)
            }
            CommentChange::Resolve { thread, resolved } => {
                let thread = self.threads.iter_mut().find(|kept| &kept.id == thread)?;
                thread.resolved = *resolved;
                None
            }
        }
    }
}

fn newest<T: Clone>(kept: &[T], limit: usize) -> Vec<T> {
    kept[kept.len().saturating_sub(limit)..].to_vec()
}

impl State {
    pub(super) fn read_comments(
        &self,
        id: &ArtifactId,
        after: u64,
    ) -> Result<CommentsRead, RecordsError> {
        let Some(kept) = self.get(id) else {
            return refused(Refusal::NotFound);
        };
        let mut threads: Vec<CommentThread> = kept
            .comments
            .threads
            .iter()
            .filter(|thread| thread.position > after)
            .cloned()
            .collect();
        let more = threads.len() > ArtifactCommentLimits::PAGE_THREADS;
        threads.truncate(ArtifactCommentLimits::PAGE_THREADS);
        for thread in &mut threads {
            thread.replies = newest(&thread.replies, ArtifactCommentLimits::PAGE_REPLIES);
        }
        Ok(CommentsRead {
            threads,
            more,
            newest: kept.newest().number,
            change: kept.change,
        })
    }

    pub(super) fn read_replies(
        &self,
        id: &ArtifactId,
        thread: &CommentId,
        before: u64,
    ) -> Result<RepliesRead, RecordsError> {
        let Some(kept) = self.get(id) else {
            return refused(Refusal::NotFound);
        };
        let Some(thread) = kept.comments.thread(thread) else {
            return Err(RecordsError::CommentRefused(CommentRefusal::ThreadGone));
        };
        let earlier: Vec<CommentReply> = thread
            .replies
            .iter()
            .filter(|reply| reply.position < before)
            .cloned()
            .collect();
        let mut newest_first = newest(&earlier, ArtifactCommentLimits::PAGE_REPLIES);
        newest_first.reverse();
        Ok(RepliesRead {
            more: earlier.len() > newest_first.len(),
            newest_first,
            change: kept.change,
        })
    }

    pub(super) fn open_threads(&self, conversation: &ConversationId) -> HashMap<ArtifactId, u32> {
        self.links
            .iter()
            .filter(|(_, link)| &link.conversation == conversation)
            .filter_map(|(id, _)| Some((*id, self.get(id)?.comments.open())))
            .filter(|(_, open)| *open > 0)
            .collect()
    }

    pub(super) fn comment(&mut self, write: &CommentWrite) -> Result<CommentWritten, RecordsError> {
        let window = write.at_ms.saturating_sub(ArtifactCommentLimits::WINDOW_MS);
        let recent = self
            .comment_writes
            .iter()
            .filter(|(person, _)| person == write.by.principal_id())
            .filter(|(_, at)| *at > window)
            .count();
        let Some(kept) = self.get_mut(&write.artifact) else {
            return refused(Refusal::NotFound);
        };
        let newest = kept.newest().number;
        let ask = write.change.ask();
        if let Some(answer) = kept.comments.answers.iter().find(|answer| {
            answer.principal == write.by.principal_id() && answer.request == write.by.request_id()
        }) {
            if answer.ask != ask {
                return refused(Refusal::RequestConflict);
            }
            return Ok(CommentWritten {
                thread: kept.comments.written(&answer.thread, answer.reply)?,
                newest,
                change: kept.change,
                added: false,
            });
        }
        if !write.change.fits(newest) {
            return refused(Refusal::NotFound);
        }
        let target = write.change.thread();
        let replies = match &write.change {
            CommentChange::Thread { .. } => None,
            _ => kept
                .comments
                .thread(&target)
                .map(|thread| thread.reply_count),
        };
        admit_change(&write.change, kept.comments.threads.len(), replies, recent)
            .map_err(RecordsError::CommentRefused)?;
        let turned = match &write.change {
            CommentChange::Resolve { thread, resolved } => kept
                .comments
                .thread(thread)
                .map(|kept| thread_turned(thread, kept.resolved, *resolved)),
            CommentChange::Thread { .. } | CommentChange::Reply { .. } => None,
        };
        let reply = kept.comments.apply(write);
        kept.comments.answers.push(Answer {
            principal: write.by.principal_id().to_owned(),
            request: write.by.request_id().to_owned(),
            ask,
            thread: target,
            reply,
        });
        kept.change += 1;
        let written = CommentWritten {
            thread: kept.comments.written(&target, reply)?,
            newest,
            change: kept.change,
            added: true,
        };
        if let Some((action, before, after)) = turned {
            let event = Event {
                conversation: None,
                chat_deleted: false,
                by: &write.by,
                at_ms: write.at_ms,
            };
            let changed = Changed {
                id: write.artifact,
                change: written.change,
            };
            self.keep(&event, action, changed, Some(before), Some(after));
        }
        let person = write.by.principal_id();
        self.comment_writes
            .retain(|(writer, at)| writer != person || *at > window);
        self.comment_writes.push((person.to_owned(), write.at_ms));
        Ok(written)
    }
}
