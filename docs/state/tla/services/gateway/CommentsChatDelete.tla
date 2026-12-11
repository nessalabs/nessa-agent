---- MODULE CommentsChatDelete ----
\* Deleting a chat removes its artifacts' comments, on its own path apart
\* from artifact.unpublish (ArtifactComments.tla). The chat's removal goes
\* through the conversation-delete release owner: in the same save that
\* removes the session, it owes the removal of the chat's comments; the
\* comment store removes them later and keeps a tombstone for the chat (a
\* crash in between leaves the removal owed). A comment write reads the
\* session first (the chat is there), then writes in the store in one store
\* transaction that refuses on the chat's tombstone. Requests and retries
\* are as in ArtifactComments.tla; one add and one reply stand for them.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxRetries

Reqs == {"a1", "r1"}

VARIABLES chat, owed, threads, replies, tomb, req
vars == <<chat, owed, threads, replies, tomb, req>>

\* chat: the chat's session is there. owed: the release owner saved that
\*   the chat's comments are still to be removed. threads, replies: the
\*   store's comments of the chat (ids). tomb: the store's tombstone for the
\*   chat. req[r]: st (idle, checked, done), tries.

Init ==
  /\ chat = TRUE /\ owed = FALSE
  /\ threads \in {{}, {"t0"}} /\ replies = {} /\ tomb = FALSE
  /\ req = [r \in Reqs |-> [st |-> "idle", tries |-> 0]]

\* The chat is deleted; the release owner owes the comments' removal in the
\* same save that removes the session.
DeleteChat ==
  /\ chat /\ chat' = FALSE /\ owed' = TRUE
  /\ UNCHANGED <<threads, replies, tomb, req>>

\* The store removes what is owed and leaves the chat's tombstone, then the
\* release owner marks it done.
Drain ==
  /\ owed
  /\ threads' = {} /\ replies' = {} /\ tomb' = TRUE /\ owed' = FALSE
  /\ UNCHANGED <<chat, req>>

\* The session read: the chat is there (and for a reply, a thread to
\* reply to). Otherwise refused, comment_target_gone.
Check(r) ==
  /\ req[r].st = "idle"
  /\ IF chat
     THEN /\ (r = "r1" => threads # {})
          /\ req' = [req EXCEPT ![r].st = "checked"]
     ELSE req' = [req EXCEPT ![r].st = "done"]
  /\ UNCHANGED <<chat, owed, threads, replies, tomb>>

\* The store's transaction refuses on the chat's tombstone (and a reply
\* whose thread is gone). Receipts are ArtifactComments.tla.
Apply(r) ==
  /\ req[r].st = "checked"
  /\ IF ~tomb /\ (r = "r1" => threads # {})
     THEN IF r = "a1"
          THEN threads' = threads \cup {"a1"} /\ UNCHANGED replies
          ELSE replies' = replies \cup {"r1"} /\ UNCHANGED threads
     ELSE UNCHANGED <<threads, replies>>
  /\ \/ req' = [req EXCEPT ![r].st = "done"]
     \/ /\ req[r].tries < MaxRetries
        /\ req' = [req EXCEPT ![r] = [st |-> "idle", tries |-> @.tries + 1]]
  /\ UNCHANGED <<chat, owed, tomb>>

Next == DeleteChat \/ Drain \/ \E r \in Reqs : Check(r) \/ Apply(r)

Spec == Init /\ [][Next]_vars

\* Every comment not owed a removal belongs to a chat that is there.
CommentsFollowChat == owed \/ chat \/ (threads = {} /\ replies = {})

\* Once the store removed the chat's comments, none comes back.
NothingAfterChatGone == tomb => threads = {} /\ replies = {}
====
