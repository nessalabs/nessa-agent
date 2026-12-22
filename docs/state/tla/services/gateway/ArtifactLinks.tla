---- MODULE ArtifactLinks ----
\* One artifact, the chats linked to it, and what a chat's deletion does to
\* it. Two chats, c1 (where it was made) and c2. The deletion of a chat is
\* recorded with the chat, together with whether its artifacts go too; a
\* later step, repeated after a stop, tells the artifact store, which does
\* its part in one transaction. A write from a chat checks the chat first
\* and reaches the store later. A deletion reads who else has the artifact and
\* removes it in one transaction, whose locks keep every other transaction on
\* the artifact out until it ends.
EXTENDS Naturals, FiniteSets, TLC

Chats == {"c1", "c2"}
Writes == {"link", "write"}
Nobody == "nobody"

VARIABLES art, links, notes, tomb, del, req, unlinked, wanted, lateWrite, tx
vars == <<art, links, notes, tomb, del, req, unlinked, wanted, lateWrite, tx>>

\* art: live, gone. links: chats linked. notes: 1 once a
\* version or a comment was written after the first version.
\* tomb: chats the store was told are gone. del[c]: the choice recorded with
\* the chat's deletion (none, keep, drop). req[q]: checked (its chat was there),
\* done. Ghosts: unlinked: the last link was taken away
\* by a chat asked to keep, or by hand. wanted: a person asked for this removal.
\* lateWrite: a transaction wrote for a chat the store was told is gone.
\* tx: the chat whose deletion the store is making, and whether it read that
\* no other chat has the artifact.

Init ==
  /\ art = "live" /\ links = {"c1"} /\ notes = 0 /\ tomb = {}
  /\ del = [c \in Chats |-> "none"]
  /\ req = [q \in Writes |-> "checked"]
  /\ unlinked = FALSE /\ wanted = FALSE
  /\ lateWrite = FALSE /\ tx = [c |-> Nobody, alone |-> FALSE]

From(q) == IF q = "link" THEN "c2" ELSE "c1"

\* Controls replace these.
Refuses(c) == c \in tomb
Choice(c) == del[c]
Alone(c) == links = {c}
Waits == tx.c # Nobody
Again(c) == c \in tomb

\* A write to an artifact needs the chat's link to it.
Apply(q) ==
  /\ ~Waits /\ req[q] = "checked" /\ req' = [req EXCEPT ![q] = "done"]
  /\ LET c == From(q)
         able == ~Refuses(c) /\ art = "live" /\ (q = "link" \/ c \in links)
     IN IF ~able THEN UNCHANGED <<art, links, notes, unlinked, lateWrite>>
        ELSE /\ art' = "live"
             /\ links' = links \cup {c}
             /\ notes' = IF q = "write" THEN 1 ELSE notes
             /\ unlinked' = FALSE
             /\ lateWrite' = (lateWrite \/ c \in tomb)
  /\ UNCHANGED <<tomb, del, wanted, tx>>

\* The deletion and its choice are one record. A repeated request finds it.
AskDelete(c, how) ==
  /\ del[c] = "none" /\ del' = [del EXCEPT ![c] = how]
  /\ UNCHANGED <<art, links, notes, tomb, req, unlinked, wanted, lateWrite, tx>>

Remove == art' = "gone" /\ links' = {} /\ notes' = 0

\* The store's part, in one transaction: the chat's tombstone, its links,
\* and the artifacts that had no other chat when the choice says so. A stop
\* can come before the deletion records that the store was told, so it may be
\* told again at any time.
Open(c) ==
  /\ del[c] # "none" /\ tx.c = Nobody
  /\ tx' = [c |-> c, alone |-> Choice(c) = "drop" /\ Alone(c)]
  /\ UNCHANGED <<art, links, notes, tomb, del, req, unlinked, wanted, lateWrite>>

Tell(c) ==
  /\ tx.c = c /\ tx' = [c |-> Nobody, alone |-> FALSE] /\ tomb' = tomb \cup {c}
  /\ IF Again(c) \/ c \notin links
     THEN UNCHANGED <<art, links, notes, unlinked, wanted>>
     ELSE IF tx.alone
     THEN /\ Remove /\ wanted' = (del[c] = "drop" /\ links = {c})
          /\ UNCHANGED unlinked
     ELSE /\ links' = links \ {c}
          /\ unlinked' = (links = {c} /\ del[c] = "keep")
          /\ UNCHANGED <<art, notes, wanted>>
  /\ UNCHANGED <<del, req, lateWrite>>

UnlinkByHand(c) ==
  /\ ~Waits /\ c \in links
  /\ links' = links \ {c} /\ unlinked' = (links = {c})
  /\ UNCHANGED <<art, notes, tomb, del, req, wanted, lateWrite, tx>>

DeleteArtifact ==
  /\ ~Waits /\ art = "live" /\ Remove /\ wanted' = TRUE
  /\ UNCHANGED <<tomb, del, req, unlinked, lateWrite, tx>>

Next ==
  \/ \E q \in Writes : Apply(q)
  \/ \E c \in Chats : (\E how \in {"keep", "drop"} : AskDelete(c, how)) \/ Open(c) \/ Tell(c) \/ UnlinkByHand(c)
  \/ DeleteArtifact

Spec == Init /\ [][Next]_vars

\* An artifact goes only when a person deleted it, or ticked the choice for
\* the only chat it was in.
GoneOnlyWhenAsked == art = "gone" => wanted

\* Ticking the choice leaves no artifact that was in that chat alone.
AskedIsDone ==
  (art = "live" /\ links = {}) => unlinked

\* No link names a chat the store was told is gone, and no write from one
\* is taken.
GoneChatHoldsNothing == links \cap tomb = {} /\ ~lateWrite

NothingAfterGone == art = "gone" => links = {} /\ notes = 0
====
