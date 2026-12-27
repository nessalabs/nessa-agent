---- MODULE ProjectNotices ----
\* How a project's lead is told what the person wrote in its other chats.
\*
\* Owners, one fact each:
\*  - the notice store owns which messages the lead has not been told, and
\*    under which turn it was last trying to tell each;
\*  - the lead's history owns which of those turns exist, so also what the
\*    lead was told: a turn is told once it is in there;
\*  - the project owns whether the lead may read the chat a message is in.
\* A crash loses the process, never the store or the history. A message is
\* handed over in three writes: the turn it goes in, the turn itself, and
\* letting go of the message.
EXTENDS Naturals, FiniteSets

VARIABLES said, saved, mark, turns, step, batch, busy, stopped, readable
vars == <<said, saved, mark, turns, step, batch, busy, stopped, readable>>

Messages == {1, 2}
None == {}

Init ==
    /\ said = {} /\ saved = {}
    /\ mark = [m \in Messages |-> None]
    /\ turns = {}
    /\ step = "idle" /\ batch = {}
    /\ busy = FALSE /\ stopped = FALSE /\ readable = TRUE

\* What the lead was told, counting each turn that holds a message.
Told(m) == {t \in turns : m \in t}

Writes(m) ==
    /\ m \notin said
    /\ said' = said \cup {m} /\ saved' = saved \cup {m}
    /\ UNCHANGED <<mark, turns, step, batch, busy, stopped, readable>>

\* Messages whose turn the history holds were told before a crash.
SettleTold ==
    /\ step = "idle"
    /\ \E m \in saved : mark[m] \in turns
    /\ saved' = {m \in saved : mark[m] \notin turns}
    /\ UNCHANGED <<said, mark, turns, step, batch, busy, stopped, readable>>

LetGo ==
    /\ step = "idle" /\ ~readable /\ saved # {}
    /\ saved' = {}
    /\ UNCHANGED <<said, mark, turns, step, batch, busy, stopped, readable>>

HandOver ==
    /\ step = "idle" /\ saved # {} /\ readable
    /\ ~busy /\ ~stopped
    /\ \A m \in saved : mark[m] \notin turns
    /\ step' = "marked" /\ batch' = saved
    /\ mark' = [m \in Messages |-> IF m \in saved THEN saved ELSE mark[m]]
    /\ UNCHANGED <<said, saved, turns, busy, stopped, readable>>

\* The person's Stop takes the lock held from the check in HandOver on. A turn
\* the lead starts meanwhile only puts the notice behind it, and is not kept.
Submit ==
    /\ step = "marked"
    /\ step' = "submitted" /\ turns' = turns \cup {batch} /\ busy' = TRUE
    /\ UNCHANGED <<said, saved, mark, batch, stopped, readable>>

Settle ==
    /\ step = "submitted"
    /\ step' = "idle" /\ saved' = saved \ batch /\ batch' = {}
    /\ UNCHANGED <<said, mark, turns, busy, stopped, readable>>

\* The lead starts and ends turns of its own.
LeadStarts ==
    /\ step = "idle" /\ ~busy /\ busy' = TRUE
    /\ UNCHANGED <<said, saved, mark, turns, step, batch, stopped, readable>>
LeadEnds ==
    /\ busy /\ busy' = FALSE
    /\ UNCHANGED <<said, saved, mark, turns, step, batch, stopped, readable>>

PersonStops ==
    /\ step = "idle" /\ busy /\ ~stopped
    /\ stopped' = TRUE /\ busy' = FALSE
    /\ UNCHANGED <<said, saved, mark, turns, step, batch, readable>>
PersonWritesToLead ==
    /\ stopped /\ stopped' = FALSE
    /\ UNCHANGED <<said, saved, mark, turns, step, batch, busy, readable>>

LeadIsTurnedOff ==
    /\ step = "idle" /\ readable /\ readable' = FALSE
    /\ UNCHANGED <<said, saved, mark, turns, step, batch, busy, stopped>>

Crash ==
    /\ step' = "idle" /\ batch' = {} /\ busy' = FALSE
    /\ UNCHANGED <<said, saved, mark, turns, stopped, readable>>

Next ==
    \/ \E m \in Messages : Writes(m)
    \/ SettleTold \/ LetGo \/ HandOver \/ Submit \/ Settle
    \/ LeadStarts \/ LeadEnds \/ PersonStops \/ PersonWritesToLead
    \/ LeadIsTurnedOff \/ Crash

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ said \subseteq Messages /\ saved \subseteq said
    /\ mark \in [Messages -> SUBSET Messages]
    /\ turns \subseteq SUBSET Messages
    /\ step \in {"idle", "marked", "submitted"}
    /\ batch \subseteq Messages
    /\ {busy, stopped, readable} \subseteq BOOLEAN

ToldOnce == \A m \in Messages : Cardinality(Told(m)) <= 1

\* A message is told, still saved to be told, or let go since the lead may no
\* longer read it.
NothingIsLost ==
    \A m \in said : m \in saved \/ Told(m) # {} \/ ~readable

\* The lead is never told while it works or after the person stopped it.
ToldWhenFree == step = "marked" => ~busy /\ ~stopped

====
