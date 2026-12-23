---- MODULE ArtifactRestore ----
\* One artifact in several chats, chats deleted one after another, and a restore
\* that repeats those deletions in a store as it was at some moment before.
\* Whether an artifact goes with a chat depends on which chats still have it, so
\* the order decides. The backup keeps each deletion with its choice and time.
\* Each deletion reaches the store as soon as it is asked: none is held up.
EXTENDS Naturals, Sequences, FiniteSets, TLC

Chats == {"c1", "c2", "c3"}
Gone == {"gone"}

VARIABLES links, asked, saved, back, left, restoring
vars == <<links, asked, saved, back, left, restoring>>

\* links: the chats that have the artifact, or Gone. asked: the deletions, in the
\* order they were made. saved: the store as the backup has it, from a moment
\* before some of them. back: the restored store. left: the deletions still to
\* repeat.

Init ==
  /\ links = Chats /\ asked = <<>> /\ saved = links
  /\ back = {} /\ left = {} /\ restoring = FALSE

Settled(c) == \E i \in DOMAIN asked : asked[i].c = c

After(has, c, how) ==
  IF has = Gone \/ c \notin has THEN has
  ELSE IF how = "drop" /\ has = {c} THEN Gone ELSE has \ {c}

DeleteChat(c, how) ==
  /\ ~restoring /\ ~Settled(c)
  /\ asked' = Append(asked, [c |-> c, how |-> how])
  /\ links' = After(links, c, how)
  /\ UNCHANGED <<saved, back, left, restoring>>

\* The store's part of a backup can be from before the chats' part of it.
SaveStore ==
  /\ ~restoring /\ saved' = links
  /\ UNCHANGED <<links, asked, back, left, restoring>>

Restore ==
  /\ ~restoring /\ restoring' = TRUE /\ back' = saved /\ left' = DOMAIN asked
  /\ UNCHANGED <<links, asked, saved>>

\* Controls replace this.
Next1(i) == \A j \in left : i <= j

Repeat(i) ==
  /\ restoring /\ i \in left /\ Next1(i) /\ left' = left \ {i}
  /\ back' = After(back, asked[i].c, asked[i].how)
  /\ UNCHANGED <<links, asked, saved, restoring>>

Next ==
  \/ \E c \in Chats, how \in {"keep", "drop"} : DeleteChat(c, how)
  \/ SaveStore \/ Restore
  \/ \E i \in DOMAIN asked : Repeat(i)

Spec == Init /\ [][Next]_vars

\* A restore ends with what there was: no artifact that was kept is deleted, and
\* none that went with its chat is back.
SameAsBefore == restoring /\ left = {} => back = links
====
