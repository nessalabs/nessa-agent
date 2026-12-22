---- MODULE ArtifactLinks ----
\* One artifact, the chats linked to it, and what a chat's deletion does to
\* it. Two chats, c1 (where it was made) and c2. The deletion of a chat is
\* recorded with the chat, together with whether its artifacts go too; a
\* later step, repeated after a stop, tells the artifact store, which does
\* its part in one transaction. A write from a chat checks the chat first
\* and reaches the store later.
EXTENDS Naturals, FiniteSets, TLC

Chats == {"c1", "c2"}
Writes == {"publish", "link", "comment"}

VARIABLES art, links, notes, tomb, del, req, unlinked, wanted, lateWrite
vars == <<art, links, notes, tomb, del, req, unlinked, wanted, lateWrite>>

\* art: none, live, gone. links: chats linked. notes: comments (0..1).
\* tomb: chats the store was told are gone. del[c]: the choice recorded with
\* the chat's deletion (none, keep, drop). req[q]: idle, checked, done. Ghosts: unlinked: every link was taken away by
\* a chat asked to keep, or by hand. wanted: a person asked for this removal.
\* lateWrite: a transaction wrote for a chat the store was told is gone.

Init ==
  /\ art = "none" /\ links = {} /\ notes = 0 /\ tomb = {}
  /\ del = [c \in Chats |-> "none"]
  /\ req = [q \in Writes |-> "idle"]
  /\ unlinked = FALSE /\ wanted = FALSE
  /\ lateWrite = FALSE

From(q) == IF q = "link" THEN "c2" ELSE "c1"

\* Controls replace these.
Refuses(c) == c \in tomb
Choice(c) == del[c]
Alone(c) == links = {c}
Again(c) == c \in tomb

Check(q) ==
  /\ req[q] = "idle"
  /\ req' = [req EXCEPT ![q] = IF del[From(q)] = "none" THEN "checked" ELSE "done"]
  /\ UNCHANGED <<art, links, notes, tomb, del, unlinked, wanted, lateWrite>>

\* The first version of a name makes the artifact and its first link.
Apply(q) ==
  /\ req[q] = "checked" /\ req' = [req EXCEPT ![q] = "done"]
  /\ LET c == From(q)
         able == ~Refuses(c) /\ IF q = "publish" THEN art = "none" ELSE art = "live"
     IN IF ~able THEN UNCHANGED <<art, links, notes, lateWrite>>
        ELSE /\ art' = "live"
             /\ links' = IF q = "comment" THEN links ELSE links \cup {c}
             /\ notes' = IF q = "comment" THEN 1 ELSE notes
             /\ lateWrite' = (lateWrite \/ c \in tomb)
  /\ UNCHANGED <<tomb, del, unlinked, wanted>>

\* The deletion and its choice are one record. A repeated request finds it.
AskDelete(c, how) ==
  /\ del[c] = "none" /\ del' = [del EXCEPT ![c] = how]
  /\ UNCHANGED <<art, links, notes, tomb, req, unlinked, wanted, lateWrite>>

Remove == art' = "gone" /\ links' = {} /\ notes' = 0

\* The store's part, in one transaction: the chat's tombstone, its links,
\* and the artifacts that had no other chat when the choice says so. A stop
\* can come before the deletion records that the store was told, so it may be
\* told again at any time.
Tell(c) ==
  /\ del[c] # "none" /\ tomb' = tomb \cup {c}
  /\ IF Again(c) \/ c \notin links
     THEN UNCHANGED <<art, links, notes, unlinked, wanted>>
     ELSE IF Choice(c) = "drop" /\ Alone(c)
     THEN /\ Remove /\ wanted' = (del[c] = "drop" /\ links = {c})
          /\ UNCHANGED unlinked
     ELSE /\ links' = links \ {c}
          /\ unlinked' = (unlinked \/ (links = {c} /\ del[c] = "keep"))
          /\ UNCHANGED <<art, notes, wanted>>
  /\ UNCHANGED <<del, req, lateWrite>>

DeleteArtifact ==
  /\ art = "live" /\ Remove /\ wanted' = TRUE
  /\ UNCHANGED <<tomb, del, req, unlinked, lateWrite>>

Next ==
  \/ \E q \in Writes : Check(q) \/ Apply(q)
  \/ \E c \in Chats : (\E how \in {"keep", "drop"} : AskDelete(c, how)) \/ Tell(c)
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
