---- MODULE AppPrincipalTeardown ----
\* The owner's revoke or uninstall of one installed app
\* (crates/nessa-gateway/src/installed_apps/application.rs), ending its
\* work through the app's gate in the conversation service
\* (crates/nessa-conversation/src/application/service/principals.rs).
\* Conversations c1..c2, two app call slots, at most 2 kept and 1 at work.
EXTENDS Naturals, FiniteSets, TLC
\* The chat ids, model values set by the config.
CONSTANT Convs
VARIABLES records, deleted, work, owed, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode
vars == <<records, deleted, work, owed, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

Calls == {1, 2}
MaxKept == 2
MaxBusy == 1

\* The chats are interchangeable, so TLC checks one of each arrangement.
Sym == Permutations(Convs)

\* Work not yet settled: a live agent's turn, a turn its conversation still
\* owes while its agent is let go for an automatic retry (the
\* conversation's unfinished mark), or deferred work: a detached background
\* command, or an ask auto-pick will answer (cmds).
Unsettled == work \cup owed \cup cmds

\* What the gate finds under its lock. has_work reads all three; kept is
\* every record of the app's. The catalogue, which may not list a chat yet
\* or ever, is left out.
HasWork == work \cup owed \cup cmds
SettledBusy == gateBusy \cap HasWork
Kept == records

Init ==
    /\ records = {} /\ deleted = {} /\ work = {} /\ owed = {}
    /\ cmds = {} /\ gateBusy = {} /\ holder = 0
    /\ pc = [k \in Calls |-> "idle"]
    /\ target = [k \in Calls |-> "none"]
    /\ fenced = FALSE /\ cred = "live"
    /\ tear = "none" /\ mode = "none"

\* A create or a fresh send takes the app's gate and is decided under it.
\* A create of a conversation already written is a replay, answered before
\* the gate, so only a new id reaches here. A message to a conversation
\* already at work spends nothing, so the fence alone decides it; anything
\* that spends asks policy, which needs a current credential.
Begin(k, how, c) ==
    LET admitted ==
            /\ ~fenced
            /\ \/ how = "send" /\ c \in SettledBusy
               \/ /\ cred = "live"
                  /\ \/ how = "create" /\ Cardinality(Kept) < MaxKept
                     \/ how = "send" /\ Cardinality(SettledBusy) < MaxBusy
    IN
    /\ pc[k] = "idle" /\ holder = 0
    /\ \/ how = "create" /\ c \notin records \cup deleted
       \/ how = "send" /\ c \in records
    /\ IF admitted
       THEN /\ pc' = [pc EXCEPT ![k] = how]
            /\ target' = [target EXCEPT ![k] = c]
            /\ holder' = k
            /\ gateBusy' = IF how = "send" THEN SettledBusy \cup {c} ELSE SettledBusy
       ELSE /\ gateBusy' = SettledBusy
            /\ UNCHANGED <<pc, target, holder>>
    /\ UNCHANGED <<records, deleted, work, owed, cmds, fenced, cred, tear, mode>>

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
    /\ UNCHANGED <<deleted, cmds, gateBusy, fenced, cred, tear, mode>>

\* The effect failed after admission: nothing was written.
Fail(k) ==
    /\ pc[k] # "idle" /\ holder = k
    /\ holder' = 0 /\ pc' = [pc EXCEPT ![k] = "idle"] /\ target' = [target EXCEPT ![k] = "none"]
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, fenced, cred, tear, mode>>

\* A turn and what was queued behind it settle on their own.
Settle(c) ==
    /\ c \in work
    /\ work' = work \ {c}
    /\ UNCHANGED <<records, deleted, owed, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

\* A failure a retry can fix: the agent is let go, the turn stays owed.
Backoff(c) ==
    /\ c \in work
    /\ work' = work \ {c} /\ owed' = owed \cup {c}
    /\ UNCHANGED <<records, deleted, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

\* The retry reopens it and resumes what it owes, outside the gate.
Resume(c) ==
    /\ c \in owed
    /\ owed' = owed \ {c} /\ work' = work \cup {c}
    /\ UNCHANGED <<records, deleted, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

\* A turn leaves deferred work that outlives it: a detached command, or an
\* ask auto-pick will answer.
Detach(c) ==
    /\ c \in work /\ c \notin cmds
    /\ cmds' = cmds \cup {c}
    /\ UNCHANGED <<records, deleted, work, owed, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

\* The deferred work ends on its own: the command exits, the ask is answered.
CommandEnd(c) ==
    /\ c \in cmds
    /\ cmds' = cmds \ {c}
    /\ UNCHANGED <<records, deleted, work, owed, gateBusy, holder, pc, target, fenced, cred, tear, mode>>

\* The owner revokes the app's credential (revoke or uninstall).
Revoke(m) ==
    /\ tear = "none"
    /\ cred' = "revoked" /\ tear' = "revoked" /\ mode' = m
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, holder, pc, target, fenced>>

\* fence_principal takes the gate, so every admitted effect has landed.
Fence ==
    /\ tear = "revoked" /\ holder = 0
    /\ fenced' = TRUE /\ tear' = "fenced"
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, holder, pc, target, cred, mode>>

\* stop_principal or delete_principal reads what to end under the gate,
\* then ends each. A stop closes its agent, opening it first when it is let
\* go for a retry, and the close declines what it owed; it stops each
\* detached command and pauses an ask auto-pick would answer, each step
\* tried whether or not another failed. A delete writes its tombstone, which closes its
\* agent, drops what it owed and stops its commands. Once fenced
\* nothing new is admitted, so the read and the ends are taken as one step.
End ==
    /\ tear = "fenced" /\ holder = 0
    /\ LET ending == IF mode = "revoke" THEN SettledBusy ELSE Kept IN
       /\ work' = work \ ending
       /\ owed' = owed \ ending
       /\ cmds' = cmds \ ending
       /\ gateBusy' = SettledBusy \ ending
       /\ IF mode = "uninstall"
          THEN /\ records' = records \ ending
               /\ deleted' = deleted \cup ending
          ELSE UNCHANGED <<records, deleted>>
    /\ tear' = "done"
    /\ UNCHANGED <<holder, pc, target, fenced, cred, mode>>

Next ==
    \/ \E k \in Calls, how \in {"create", "send"}, c \in Convs : Begin(k, how, c)
    \/ \E k \in Calls : Land(k) \/ Fail(k)
    \/ \E c \in Convs : Settle(c) \/ Detach(c) \/ CommandEnd(c)
                        \/ Backoff(c) \/ Resume(c)
    \/ \E m \in {"revoke", "uninstall"} : Revoke(m)
    \/ Fence \/ End

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ records \subseteq Convs /\ deleted \subseteq Convs
    /\ Unsettled \subseteq records /\ work \cap owed = {} /\ holder \in Calls \cup {0}
    /\ tear \in {"none", "revoked", "fenced", "done"}

\* Once a revoke has ended, nothing of the app runs or is owed a retry,
\* now or later.
RevokeLeavesNothingRunning == (tear = "done" /\ mode = "revoke") => Unsettled = {}

\* Once an uninstall has ended, the app keeps nothing, now or later.
UninstallLeavesNothing == (tear = "done" /\ mode = "uninstall") => records = {} /\ Unsettled = {}
====
