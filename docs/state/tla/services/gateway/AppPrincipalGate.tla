---- MODULE AppPrincipalGate ----
\* One installed app's gate in the conversation service
\* (crates/nessa-conversation/src/application/service/sharing/principals.rs),
\* deciding what it keeps and has at work, across one gateway restart.
\* The owner's revoke and uninstall are AppPrincipalTeardown.
\* Conversations c1..c3, two app call slots (each reused once its call
\* ends), at most 2 kept and 1 at work.
EXTENDS Naturals, FiniteSets, TLC
\* The chat ids, model values set by the config.
CONSTANT Convs
VARIABLES records, work, owed, cmds, gateBusy, seeded, marksLoaded,
          restarted, holder, pc, target
vars == <<records, work, owed, cmds, gateBusy, seeded, marksLoaded,
          restarted, holder, pc, target>>

Calls == {1, 2}
MaxKept == 2
MaxBusy == 1

\* The chats are interchangeable, so TLC checks one of each arrangement.
Sym == Permutations(Convs)

\* Work not yet settled: a live agent's turn, a turn its conversation still
\* owes (its durable unfinished mark: a retry after a failure, or a turn a
\* restart cut off), or deferred work that comes back as a message from the
\* service with no credential: a detached background command still running,
\* or an ask auto-pick will answer (cmds).
Unsettled == work \cup owed \cup cmds

\* What the gate counts kept under its lock: every record of the app's that
\* is not deleted. The catalogue is not asked: it lists a chat only once its
\* summary is written, and may never, so it is left out here.
Kept == records

Init ==
    /\ records = {} /\ work = {} /\ owed = {} /\ cmds = {}
    /\ gateBusy = {} /\ seeded = TRUE /\ marksLoaded = TRUE /\ restarted = FALSE
    /\ holder = 0
    /\ pc = [k \in Calls |-> "idle"]
    /\ target = [k \in Calls |-> "none"]

\* A create or a fresh send takes the app's gate and is decided under it.
\* A create of a conversation already written is a replay, answered before
\* the gate, so only a new id reaches here. The first call after a start
\* seeds what is at work from every record, after loading the marks.
Begin(k, how, c) ==
    LET \* The marks, loaded first when seeding.
        loaded == marksLoaded \/ ~seeded
        \* has_work: a live turn, deferred work, or a mark in memory.
        has == work \cup cmds \cup (IF loaded THEN owed ELSE {})
        held == IF seeded THEN gateBusy ELSE records
        \* settle_busy: what the gate holds, less what shows no work.
        busy == held \cap has
        admitted ==
            \/ how = "create" /\ Cardinality(Kept) < MaxKept
            \/ how = "send" /\ (c \in busy \/ Cardinality(busy) < MaxBusy)
    IN
    /\ pc[k] = "idle" /\ holder = 0
    /\ \/ how = "create" /\ c \notin records
       \/ how = "send" /\ c \in records
    /\ seeded' = TRUE /\ marksLoaded' = loaded
    /\ IF admitted
       THEN /\ pc' = [pc EXCEPT ![k] = how]
            /\ target' = [target EXCEPT ![k] = c]
            /\ holder' = k
            /\ gateBusy' = IF how = "send" THEN busy \cup {c} ELSE busy
       ELSE /\ gateBusy' = busy
            /\ UNCHANGED <<pc, target, holder>>
    /\ UNCHANGED <<records, work, owed, cmds, restarted>>

\* The admitted effect lands under the gate, which is then let go.
Land(k) ==
    /\ pc[k] # "idle" /\ holder = k
    /\ IF pc[k] = "create"
       THEN /\ records' = records \cup {target[k]}
            /\ UNCHANGED <<work, owed>>
       ELSE /\ work' = work \cup {target[k]}
            /\ owed' = owed \ {target[k]}
            /\ UNCHANGED records
    /\ holder' = 0 /\ pc' = [pc EXCEPT ![k] = "idle"] /\ target' = [target EXCEPT ![k] = "none"]
    /\ UNCHANGED <<cmds, gateBusy, seeded, marksLoaded, restarted>>

\* The effect failed after admission. A create whose record was written
\* but whose answer was lost is a Land: its record is what counts.
Fail(k) ==
    /\ pc[k] # "idle" /\ holder = k
    /\ holder' = 0 /\ pc' = [pc EXCEPT ![k] = "idle"] /\ target' = [target EXCEPT ![k] = "none"]
    /\ UNCHANGED <<records, work, owed, cmds, gateBusy, seeded, marksLoaded, restarted>>

\* A turn and what was queued behind it settle on their own.
Settle(c) ==
    /\ c \in work
    /\ work' = work \ {c}
    /\ UNCHANGED <<records, owed, cmds, gateBusy, seeded, marksLoaded, restarted, holder, pc, target>>

\* A turn leaves deferred work that outlives it: a detached command, or an
\* ask auto-pick will answer.
Detach(c) ==
    /\ c \in work /\ c \notin cmds
    /\ cmds' = cmds \cup {c}
    /\ UNCHANGED <<records, work, owed, gateBusy, seeded, marksLoaded, restarted, holder, pc, target>>

\* The deferred work comes back: a command's result, or auto-pick's answer,
\* an internal message through the gate to a chat still at work, so it
\* spends nothing.
CommandEnd(c) ==
    /\ c \in cmds
    /\ cmds' = cmds \ {c}
    /\ UNCHANGED <<records, work, owed, gateBusy, seeded, marksLoaded, restarted, holder, pc, target>>

\* A failure a retry can fix: the agent is let go, the turn stays owed.
Backoff(c) ==
    /\ c \in work
    /\ work' = work \ {c} /\ owed' = owed \cup {c}
    /\ UNCHANGED <<records, cmds, gateBusy, seeded, marksLoaded, restarted, holder, pc, target>>

\* The retry, or resumption after a start, reopens it and resumes what it
\* owes, outside the gate. Resumption loads the marks before it opens any.
Resume(c) ==
    /\ c \in owed /\ marksLoaded
    /\ owed' = owed \ {c} /\ work' = work \cup {c}
    /\ UNCHANGED <<records, cmds, gateBusy, seeded, marksLoaded, restarted, holder, pc, target>>

\* resume_unfinished loads the marks at start, in the background.
LoadMarks ==
    /\ ~marksLoaded
    /\ marksLoaded' = TRUE
    /\ UNCHANGED <<records, work, owed, cmds, gateBusy, seeded, restarted, holder, pc, target>>

\* The gateway restarts once, between calls. A turn at work is cut off and
\* stays owed (its mark was written before the agent was asked). Deferred
\* work stays: an ask is in the durable summary, and a command settled as
\* interrupted still owes its result. The gate and the marks in memory are
\* gone.
Restart ==
    /\ ~restarted /\ holder = 0
    /\ restarted' = TRUE
    /\ owed' = owed \cup work /\ work' = {}
    /\ gateBusy' = {} /\ seeded' = FALSE /\ marksLoaded' = FALSE
    /\ UNCHANGED <<records, cmds, holder, pc, target>>

Next ==
    \/ \E k \in Calls, how \in {"create", "send"}, c \in Convs : Begin(k, how, c)
    \/ \E k \in Calls : Land(k) \/ Fail(k)
    \/ \E c \in Convs : Settle(c) \/ Detach(c) \/ CommandEnd(c)
                        \/ Backoff(c) \/ Resume(c)
    \/ LoadMarks \/ Restart

Spec == Init /\ [][Next]_vars

\* No type rule is checked here: a control that lets every call run at once
\* breaks both rules below, and a type rule left over would then need the
\* whole, much larger, state space. AppPrincipalTeardown checks the same
\* shapes.

\* An app never keeps more than it may, however its creates interleave
\* and whether or not the catalogue ever lists them.
KeptWithinLimit == Cardinality(records) <= MaxKept

\* An app never has more at work than it may, counting work owed a retry
\* and deferred work, across a restart.
BusyWithinLimit == Cardinality(Unsettled) <= MaxBusy
====
