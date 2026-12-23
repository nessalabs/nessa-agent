---- MODULE AppPrincipalTeardown ----
\* The owner's revoke or uninstall of one installed app
\* (crates/nessa-installed-apps/src/application.rs), ending its
\* work through the app's gate in the conversation service
\* (crates/nessa-conversation/src/application/service/sharing/principals.rs).
\* Conversations c1..c2, one app call slot, at most 2 kept and 1 at work.
EXTENDS Naturals, FiniteSets, TLC
\* The chat ids, model values set by the config.
CONSTANT Convs
VARIABLES records, deleted, work, owed, cmds, starting, stale, gateBusy,
          holder, pc, target, fenced, cred, tear, mode, ends, late
vars == <<records, deleted, work, owed, cmds, starting, stale, gateBusy,
          holder, pc, target, fenced, cred, tear, mode, ends, late>>

Calls == {1}
MaxKept == 2
MaxBusy == 1

\* The chats are interchangeable, so TLC checks one of each arrangement.
Sym == Permutations(Convs)

\* Work not yet settled: a live agent's turn, a turn its conversation still
\* owes while its agent is let go for an automatic retry (the
\* conversation's unfinished mark), or deferred work: a detached background
\* command, or an ask auto-pick will answer (cmds), and a command start
\* not yet saved, which runs on even if its turn ends first (starting),
\* unless a stop has made it stale and it will be refused.
Unsettled == work \cup owed \cup cmds \cup (starting \ stale)

\* What the gate finds under its lock. has_work reads all four, a stale
\* start too, until it is refused; kept is
\* every record of the app's. The catalogue, which may not list a chat yet
\* or ever, is left out.
HasWork == work \cup owed \cup cmds \cup starting
SettledBusy == gateBusy \cap HasWork
Kept == records

Init ==
    /\ records = {} /\ deleted = {} /\ work = {} /\ owed = {}
    /\ cmds = {} /\ starting = {} /\ stale = {} /\ gateBusy = {} /\ holder = 0
    /\ pc = [k \in Calls |-> "idle"]
    /\ target = [k \in Calls |-> "none"]
    /\ fenced = FALSE /\ cred = "live"
    /\ tear = "none" /\ mode = "none" /\ ends = {} /\ late = FALSE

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
            /\ UNCHANGED <<pc, target, holder, late>>
    /\ UNCHANGED <<records, deleted, work, owed, cmds, fenced, cred, tear, mode, starting, stale, ends, late>>

\* An app's issue call (while_unfenced) takes the same gate and is
\* refused once the app is fenced; what it writes is the person's, so the
\* teardown leaves it, but nothing of it may land after the fence.
BeginIssue(k) ==
    /\ pc[k] = "idle" /\ holder = 0
    /\ ~fenced
    /\ pc' = [pc EXCEPT ![k] = "issue"] /\ holder' = k
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, target, fenced, cred, tear, mode, starting, stale, ends, late>>

\* The admitted effect lands under the gate, which is then let go.
Land(k) ==
    /\ pc[k] # "idle" /\ holder = k
    /\ CASE pc[k] = "create" ->
            /\ records' = records \cup {target[k]}
            /\ UNCHANGED <<work, owed, late>>
         [] pc[k] = "issue" ->
            /\ late' = (late \/ fenced)
            /\ UNCHANGED <<records, work, owed>>
         [] OTHER ->
            /\ work' = work \cup {target[k]}
            /\ owed' = owed \ {target[k]}
            /\ UNCHANGED <<records, late>>
    /\ holder' = 0 /\ pc' = [pc EXCEPT ![k] = "idle"] /\ target' = [target EXCEPT ![k] = "none"]
    /\ UNCHANGED <<deleted, cmds, gateBusy, fenced, cred, tear, mode, starting, stale, ends>>

\* The effect failed after admission: nothing was written.
Fail(k) ==
    /\ pc[k] # "idle" /\ holder = k
    /\ holder' = 0 /\ pc' = [pc EXCEPT ![k] = "idle"] /\ target' = [target EXCEPT ![k] = "none"]
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, fenced, cred, tear, mode, starting, stale, ends, late>>

\* A turn and what was queued behind it settle on their own.
Settle(c) ==
    /\ c \in work
    /\ work' = work \ {c}
    /\ UNCHANGED <<records, deleted, owed, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode, starting, stale, ends, late>>

\* A failure a retry can fix: the agent is let go, the turn stays owed.
Backoff(c) ==
    /\ c \in work
    /\ work' = work \ {c} /\ owed' = owed \cup {c}
    /\ UNCHANGED <<records, deleted, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode, starting, stale, ends, late>>

\* The retry reopens it and resumes what it owes, outside the gate.
Resume(c) ==
    /\ c \in owed
    /\ owed' = owed \ {c} /\ work' = work \cup {c}
    /\ UNCHANGED <<records, deleted, cmds, gateBusy, holder, pc, target, fenced, cred, tear, mode, starting, stale, ends, late>>

\* A turn starts a detached command, or leaves an ask auto-pick will
\* answer. A start is two steps: it checks the turn's own call against the
\* live agent, then saves its record and launches it under the commands'
\* write lock. A start begun before a stop's pass of that chat is refused
\* when it saves (its stop epoch moved).
StartCmd(c) ==
    /\ c \in work /\ c \notin cmds \cup starting
    /\ starting' = starting \cup {c}
    /\ UNCHANGED <<records, deleted, work, owed, cmds, stale, gateBusy, holder, pc, target, fenced, cred, tear, mode, ends, late>>

SaveCmd(c) ==
    /\ c \in starting
    /\ starting' = starting \ {c} /\ stale' = stale \ {c}
    /\ cmds' = IF c \in stale THEN cmds ELSE cmds \cup {c}
    /\ UNCHANGED <<records, deleted, work, owed, gateBusy, holder, pc, target, fenced, cred, tear, mode, ends, late>>

\* One stop pass over the commands of the chats in s, under the write lock:
\* each running command is stopped, and each start not yet saved is made
\* stale.
PassCmds(s) ==
    /\ cmds' = cmds \ s
    /\ stale' = stale \cup (starting \cap s)

\* The deferred work ends on its own: the command exits, the ask is answered.
CommandEnd(c) ==
    /\ c \in cmds
    /\ cmds' = cmds \ {c}
    /\ UNCHANGED <<records, deleted, work, owed, gateBusy, holder, pc, target, fenced, cred, tear, mode, starting, stale, ends, late>>

\* The owner revokes the app's credential (revoke or uninstall).
Revoke(m) ==
    /\ tear = "none"
    /\ cred' = "revoked" /\ tear' = "revoked" /\ mode' = m
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, holder, pc, target, fenced, starting, stale, ends, late>>

\* fence_principal takes the gate, so every admitted effect has landed.
Fence ==
    /\ tear = "revoked" /\ holder = 0
    /\ fenced' = TRUE /\ tear' = "fenced"
    /\ UNCHANGED <<records, deleted, work, owed, cmds, gateBusy, holder, pc, target, cred, mode, starting, stale, ends, late>>

\* stop_principal or delete_principal reads what to end under the gate.
\* Once fenced nothing new is admitted, so that read and the first pass
\* over commands, run beside the close, are one step. The close comes
\* after: a stop closes its agent, opening it first when it is let go for
\* a retry, and the close declines what it owed; a delete writes its
\* tombstone, which closes its agent and drops what it owed. A turn still
\* running before the close can start a command, so once each agent is
\* closed the commands get a last pass, and an ask auto-pick would answer
\* is paused. Each step is tried whether or not another failed.
EndFirst ==
    /\ tear = "fenced" /\ holder = 0
    /\ LET ending == IF mode = "revoke" THEN SettledBusy ELSE Kept IN
       /\ ends' = ending
       /\ PassCmds(ending)
    /\ tear' = "ending"
    /\ UNCHANGED <<records, deleted, work, owed, starting, gateBusy, holder, pc, target, fenced, cred, mode, late>>

EndClose ==
    /\ tear = "ending"
    /\ work' = work \ ends
    /\ owed' = owed \ ends
    /\ PassCmds(ends)
    /\ gateBusy' = gateBusy \ ends
    /\ IF mode = "uninstall"
       THEN /\ records' = records \ ends
            /\ deleted' = deleted \cup ends
       ELSE UNCHANGED <<records, deleted, late>>
    /\ tear' = "done"
    /\ UNCHANGED <<starting, holder, pc, target, fenced, cred, mode, ends, late>>

Next ==
    \/ \E k \in Calls, how \in {"create", "send"}, c \in Convs : Begin(k, how, c)
    \/ \E k \in Calls : BeginIssue(k) \/ Land(k) \/ Fail(k)
    \/ \E c \in Convs : Settle(c) \/ StartCmd(c) \/ SaveCmd(c)
                        \/ CommandEnd(c) \/ Backoff(c) \/ Resume(c)
    \/ \E m \in {"revoke", "uninstall"} : Revoke(m)
    \/ Fence \/ EndFirst \/ EndClose

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ records \subseteq Convs /\ deleted \subseteq Convs
    /\ Unsettled \subseteq records /\ work \cap owed = {} /\ holder \in Calls \cup {0}
    /\ starting \subseteq Convs /\ stale \subseteq starting
    /\ tear \in {"none", "revoked", "fenced", "ending", "done"}
    /\ late \in BOOLEAN

\* Once a revoke has ended, nothing of the app runs or is owed a retry,
\* now or later.
RevokeLeavesNothingRunning == (tear = "done" /\ mode = "revoke") => Unsettled = {}

\* Once an uninstall has ended, the app keeps nothing, now or later.
UninstallLeavesNothing == (tear = "done" /\ mode = "uninstall") => records = {} /\ Unsettled = {}

\* Nothing an app's issue call writes lands once the app is fenced.
NoIssueWorkAfterFence == ~late
====
