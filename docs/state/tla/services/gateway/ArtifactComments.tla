---- MODULE ArtifactComments ----
\* Comments on one artifact in one chat, kept in the gateway's comment store
\* (its own owner, apart from the session that lists the artifact).
\* A person adds a thread on a version, replies to a thread, or resolves
\* one. Each is a request with a request id: the gateway first reads the
\* session (the artifact is listed, the version exists, the thread is in the
\* store), then writes in the comment store in one store transaction
\* (receipt, tombstone, caps, the thread is there). The answer may be lost
\* and the same request sent again, which reads the session again.
\* artifact.unpublish removes the artifact and, in the same session save,
\* owes the removal of its comments; the store removes them later and keeps
\* a tombstone for the artifact (a crash in between leaves the removal
\* owed). Ids are never reused, so the tombstone is safe to keep.
\* The write itself runs while holding the conversation's session lock, so
\* whether the artifact is still listed is read in the same step as the
\* store transaction (ArtifactChangeNumbers.tla needs this too).
\* Deleting the chat is its own path, CommentsChatDelete.tla. Owner transfer
\* and the per-author rate limit are left out: neither adds or removes a
\* comment.
\* The store starts empty, or with two threads from earlier and one reply
\* on t0, so that the thread cap (MaxThreads = 2) refuses the one add and
\* the reply cap (MaxReplies = 1) a reply to t0; replies and resolves name
\* t0 or the added thread (t1 only fills the cap).
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Adds, Reps, Ress, Retried, MaxVer, MaxThreads, MaxReplies, MaxRetries

Reqs == Adds \cup Reps \cup Ress

VARIABLES listed, newest, owed, threads, replies, tomb, req, receipt, log
vars == <<listed, newest, owed, threads, replies, tomb, req, receipt, log>>
store == <<threads, replies, tomb, receipt, log>>

\* listed, newest: the session lists the artifact, and its newest version.
\* owed: the session saved that the artifact's comments are still to be
\*   removed from the store.
\* threads: [id, ver, resolved] in the store. replies: [id, thread].
\* tomb: the store's tombstone for the artifact, written when it removed the
\*   artifact's comments.
\* req[r]: st (idle, checked, done), ver (the version an add names), thread
\*   (the thread a reply or resolve names), tries.
\* receipt: requests the store answered with a write (kept for good).
\* log: every write the store made, [req, try] (adds, replies, resolves with
\*   their audit entries), kept for good.

Init ==
  /\ listed = TRUE /\ newest = 1 /\ owed = FALSE
  /\ \/ threads = {} /\ replies = {}
     \/ /\ threads = {[id |-> t, ver |-> 1, resolved |-> FALSE] : t \in {"t0", "t1"}}
        /\ replies = {[id |-> "r0", thread |-> "t0"]}
  /\ tomb = FALSE
  /\ req = [r \in Reqs |-> [st |-> "idle", ver |-> 0, thread |-> "none", tries |-> 0]]
  /\ receipt = {} /\ log = {}

Ids == {t.id : t \in threads}

\* A newer version of the artifact is recorded (ArtifactVersions.tla).
Publish ==
  /\ listed /\ newest < MaxVer /\ newest' = newest + 1
  /\ UNCHANGED <<listed, owed, req, store>>

\* artifact.unpublish (OutputUnpublish.tla): the records go and the
\* comments' removal is owed, in one session save.
Unpublish ==
  /\ listed /\ listed' = FALSE /\ owed' = TRUE
  /\ UNCHANGED <<newest, req, store>>

\* The comment store removes what is owed and leaves a tombstone, then the
\* session marks it done. Until then (a crash, a restart) it stays owed.
Drain ==
  /\ owed
  /\ threads' = {} /\ replies' = {} /\ tomb' = TRUE
  /\ owed' = FALSE
  /\ UNCHANGED <<listed, newest, req, receipt, log>>

\* The gateway reads the session for a request (first send or retry): the
\* artifact is listed, the version exists, the thread a reply or resolve
\* names is in the store. Otherwise it is refused (comment_target_gone).
Check(r) ==
  /\ req[r].st = "idle"
  /\ IF listed
     THEN IF r \in Adds
          THEN \E v \in IF req[r].ver = 0 THEN 1..newest ELSE {req[r].ver} :
                 req' = [req EXCEPT ![r] = [@ EXCEPT !.st = "checked", !.ver = v]]
          ELSE \E t \in IF req[r].thread = "none" THEN Ids \ {"t1"} ELSE {req[r].thread} \cap Ids :
                 req' = [req EXCEPT ![r] = [@ EXCEPT !.st = "checked", !.thread = t]]
     ELSE req' = [req EXCEPT ![r].st = "done"]
  /\ UNCHANGED <<listed, newest, owed, store>>

RepliesOf(t) == {x \in replies : x.thread = t}

\* The write, under the session lock: an artifact no longer listed is
\* refused (comment_target_gone); in the comment store's transaction a
\* known request id answers its receipt; caps refuse; a reply or resolve
\* needs its thread. The artifact's row in the store (tomb) records the
\* drain and keeps its change count; the session, read under its lock, is
\* the one that refuses writes for a removed artifact.
Writes(r) ==
  /\ listed
  /\ r \notin receipt
  /\ IF r \in Adds THEN Cardinality(threads) < MaxThreads
     ELSE IF r \in Reps
     THEN req[r].thread \in Ids /\ Cardinality(RepliesOf(req[r].thread)) < MaxReplies
     ELSE req[r].thread \in Ids

Apply(r) ==
  /\ req[r].st = "checked"
  /\ IF Writes(r)
     THEN /\ IF r \in Adds
             THEN /\ threads' = threads \cup {[id |-> r, ver |-> req[r].ver, resolved |-> FALSE]}
                  /\ UNCHANGED replies
             ELSE IF r \in Reps
             THEN /\ replies' = replies \cup {[id |-> r, thread |-> req[r].thread]}
                  /\ UNCHANGED threads
             ELSE /\ threads' = {IF t.id = req[r].thread THEN [t EXCEPT !.resolved = TRUE] ELSE t : t \in threads}
                  /\ UNCHANGED replies
          /\ receipt' = receipt \cup {r}
          /\ log' = log \cup {[req |-> r, try |-> req[r].tries]}
     ELSE UNCHANGED <<threads, replies, receipt, log>>
  \* The answer arrives, or is lost and the request is sent again.
  /\ \/ req' = [req EXCEPT ![r].st = "done"]
     \/ /\ r \in Retried /\ req[r].tries < MaxRetries
        /\ req' = [req EXCEPT ![r] = [@ EXCEPT !.st = "idle", !.tries = @ + 1]]
  /\ UNCHANGED <<listed, newest, owed, tomb>>

Next ==
  \/ Publish \/ Unpublish \/ Drain
  \/ \E r \in Reqs : Check(r) \/ Apply(r)

Spec == Init /\ [][Next]_vars

\* Every comment not owed a removal names a listed artifact and a version
\* it has.
CommentsNameListedArtifact ==
  owed \/ \A t \in threads : listed /\ t.ver \in 1..newest

\* A reply is only ever on a thread that is there.
RepliesOnExistingThread == \A x \in replies : x.thread \in Ids

LimitsHold ==
  /\ Cardinality(threads) <= MaxThreads
  /\ \A t \in Ids : Cardinality(RepliesOf(t)) <= MaxReplies

\* Once the store removed the artifact's comments, none comes back.
NothingAfterGone == tomb => threads = {} /\ replies = {}

\* A request writes at most once, however often it is sent: no two writes
\* in the store's history carry the same request.
RetryNoDuplicate == \A x, y \in log : x.req = y.req => x = y
====
