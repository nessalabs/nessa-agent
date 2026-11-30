---- MODULE IssueMirrorFollow ----
\* How a mirror follows its GitHub issue, read only
\* (docs/state/services/gateway/issue-mirror-follow.md). GitHub owns the
\* issue's open or closed; Nessa may also close or reopen the mirror (the
\* lead finishing, or the person). Each run reads what changed in the
\* repository since its cursor, then applies it. The store keeps, per
\* link, the GitHub state the sync last saw, and the sync changes the
\* mirror only when GitHub changed. A sweep finds issues deleted on GitHub:
\* it reads the one issue, then reads the repository, then closes, each a
\* step of its own.
\*
\* One outside issue, number 1 in the project's repository. The
\* repository can be renamed (n1 to n2), and the person can lose access.
EXTENDS Naturals, TLC
VARIABLES gh, ghVer, name, repoOk, mirrors, mstatus, seen, cursor,
          run, snap, snapVer, ans, repoAfter, lookOpen, nessaLast, events,
          wrongClose, undo
vars == <<gh, ghVer, name, repoOk, mirrors, mstatus, seen, cursor,
          run, snap, snapVer, ans, repoAfter, lookOpen, nessaLast, events,
          wrongClose, undo>>

Keys == {"id", "n1", "n2"}
MaxEvents == 3

\* Which key a link is stored under: GitHub's numeric repository id, the
\* same whatever the repository is called.
KeyOf(n) == "id"

Init ==
    /\ gh = "absent" /\ ghVer = 0 /\ name = "n1" /\ repoOk = TRUE
    /\ mirrors = [k \in Keys |-> 0]
    /\ mstatus = "open" /\ seen = "open" /\ cursor = 0
    /\ run = "idle" /\ snap = "none" /\ snapVer = 0
    /\ ans = "none" /\ repoAfter = FALSE
    /\ lookOpen = FALSE /\ nessaLast = FALSE
    /\ events = 0
    /\ wrongClose = FALSE /\ undo = FALSE

HasMirror == \E k \in Keys : mirrors[k] > 0
Github == <<gh, ghVer, name, repoOk>>
Mirror == <<mirrors, mstatus, seen, cursor>>
Runner == <<run, snap, snapVer, ans, repoAfter>>
Ghost == <<lookOpen, nessaLast>>
Flags == <<wrongClose, undo>>

\* GitHub changes: each moves the issue's updated_at (ghVer) on. A close,
\* a reopen or a deletion is GitHub's own move, after any of Nessa's.
GhOpen ==
    /\ gh \in {"absent", "closed"} /\ events < MaxEvents
    /\ gh' = "open" /\ ghVer' = ghVer + 1 /\ events' = events + 1
    /\ nessaLast' = (nessaLast /\ gh = "absent")
    /\ UNCHANGED <<name, repoOk, Mirror, Runner, lookOpen, Flags>>

GhClose ==
    /\ gh = "open" /\ events < MaxEvents
    /\ gh' = "closed" /\ ghVer' = ghVer + 1 /\ events' = events + 1
    /\ lookOpen' = FALSE /\ nessaLast' = FALSE
    /\ UNCHANGED <<name, repoOk, Mirror, Runner, Flags>>

GhDelete ==
    /\ gh \in {"open", "closed"} /\ events < MaxEvents
    /\ gh' = "deleted" /\ events' = events + 1
    /\ lookOpen' = FALSE /\ nessaLast' = FALSE
    /\ UNCHANGED <<ghVer, name, repoOk, Mirror, Runner, Flags>>

\* A title or body edit: updated_at moves, the state does not.
GhEdit ==
    /\ gh \in {"open", "closed"} /\ events < MaxEvents
    /\ ghVer' = ghVer + 1 /\ events' = events + 1
    /\ UNCHANGED <<gh, name, repoOk, Mirror, Runner, Ghost, Flags>>

GhRename ==
    /\ name = "n1" /\ events < MaxEvents
    /\ name' = "n2" /\ events' = events + 1
    /\ UNCHANGED <<gh, ghVer, repoOk, Mirror, Runner, Ghost, Flags>>

\* The person takes the repository out of the app, or it turns private.
RepoLose ==
    /\ repoOk /\ events < MaxEvents
    /\ repoOk' = FALSE /\ events' = events + 1
    /\ UNCHANGED <<gh, ghVer, name, Mirror, Runner, Ghost, Flags>>

\* Nessa closes the mirror (the lead finishes, or the person closes it),
\* or the person reopens it. GitHub is not told.
NessaClose ==
    /\ HasMirror /\ mstatus = "open" /\ events < MaxEvents
    /\ mstatus' = "closed" /\ nessaLast' = TRUE /\ events' = events + 1
    /\ UNCHANGED <<Github, mirrors, seen, cursor, Runner, lookOpen, Flags>>

NessaReopen ==
    /\ HasMirror /\ mstatus = "closed" /\ events < MaxEvents
    /\ mstatus' = "open" /\ nessaLast' = TRUE /\ events' = events + 1
    /\ UNCHANGED <<Github, mirrors, seen, cursor, Runner, lookOpen, Flags>>

StartRun ==
    /\ run = "idle"
    /\ run' = "read" /\ ans' = "none" /\ repoAfter' = FALSE /\ snap' = "none"
    /\ UNCHANGED <<Github, Mirror, snapVer, Ghost, events, Flags>>

\* GET issues?state=all&sort=updated&since=cursor. An unreadable
\* repository ends the run. An issue changed since the cursor is listed
\* with its state now; a deleted one is never listed.
ReadSince ==
    /\ run = "read"
    /\ IF repoOk /\ gh \in {"open", "closed"} /\ ghVer > cursor
       THEN /\ snap' = gh /\ snapVer' = ghVer /\ run' = "apply"
            /\ lookOpen' = (gh = "open")
       ELSE /\ run' = IF repoOk THEN "confirm" ELSE "idle"
            /\ UNCHANGED <<snap, snapVer, lookOpen>>
    /\ UNCHANGED <<Github, Mirror, ans, repoAfter, nessaLast, events, Flags>>

\* What the listed state means for the mirror.
Transition == snap # seen
Key == KeyOf(name)

\* Apply the listed issue: open a mirror for an open issue with none;
\* otherwise follow GitHub only when its state moved since the sync last
\* saw it. The cursor moves to the listed updated_at, not to now.
Apply ==
    /\ run = "apply"
    /\ IF mirrors[Key] = 0
       THEN /\ mirrors' = [mirrors EXCEPT ![Key] = IF snap = "open" THEN @ + 1 ELSE @]
            /\ mstatus' = IF snap = "open" /\ ~HasMirror THEN "open" ELSE mstatus
            /\ UNCHANGED undo
       ELSE /\ LET close == Transition /\ snap = "closed" /\ mstatus = "open"
                   reopen == Transition /\ snap = "open" /\ mstatus = "closed"
               IN /\ mstatus' = IF close THEN "closed" ELSE IF reopen THEN "open" ELSE mstatus
                  /\ undo' = (undo \/ ((close \/ reopen) /\ nessaLast))
            /\ UNCHANGED mirrors
    /\ seen' = snap
    /\ cursor' = snapVer
    /\ run' = "confirm"
    /\ UNCHANGED <<Github, snap, snapVer, ans, repoAfter, Ghost, events, wrongClose>>

\* The sweep: an open mirror's own issue, read by its link. A link the
\* sync already saw gone is not swept again, so a mirror the person
\* reopened after that stays open.
Confirm ==
    /\ run = "confirm"
    /\ IF HasMirror /\ mstatus = "open" /\ seen # "gone"
       THEN /\ ans' = IF ~repoOk \/ gh = "deleted" THEN "missing" ELSE gh
            /\ lookOpen' = (gh = "open")
            /\ run' = "repo"
       ELSE /\ run' = "idle" /\ UNCHANGED <<ans, lookOpen>>
    /\ UNCHANGED <<Github, Mirror, snap, snapVer, repoAfter, nessaLast, events, Flags>>

\* Then GET the repository itself: a missing issue is gone only while the
\* repository still reads.
RepoCheck ==
    /\ run = "repo"
    /\ repoAfter' = repoOk /\ run' = "close"
    /\ UNCHANGED <<Github, Mirror, snap, snapVer, ans, Ghost, events, Flags>>

Gone == ans = "missing"
RepoReadable == repoAfter

CloseGone ==
    /\ run = "close"
    /\ LET close == Gone /\ RepoReadable /\ mstatus = "open"
       IN /\ mstatus' = IF close THEN "closed" ELSE mstatus
          /\ seen' = IF close THEN "gone" ELSE seen
          /\ wrongClose' = (wrongClose \/ (close /\ lookOpen))
          /\ undo' = (undo \/ (close /\ nessaLast))
    /\ run' = "idle"
    /\ UNCHANGED <<Github, mirrors, cursor, snap, snapVer, ans, repoAfter, Ghost, events>>

Next ==
    \/ GhOpen \/ GhClose \/ GhDelete \/ GhEdit \/ GhRename \/ RepoLose
    \/ NessaClose \/ NessaReopen
    \/ StartRun \/ ReadSince \/ Apply \/ Confirm \/ RepoCheck \/ CloseGone

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ gh \in {"absent", "open", "closed", "deleted"}
    /\ mirrors \in [Keys -> Nat]
    /\ mstatus \in {"open", "closed"}
    /\ run \in {"idle", "read", "apply", "confirm", "repo", "close"}

\* One mirror per outside issue, whatever the repository is called.
OneMirrorEach == (mirrors["id"] + mirrors["n1"] + mirrors["n2"]) <= 1

\* The sync never closes a mirror whose issue was open at its latest look,
\* and has stayed open since.
NoWrongClose == ~wrongClose

\* The sync never undoes a close or reopen Nessa made: it moves the mirror
\* only after GitHub itself closed, reopened or deleted the issue since.
NoUndoNessaMove == ~undo

\* A cursor that has passed GitHub's latest change has seen its state.
CursorHonest ==
    (HasMirror /\ run = "idle" /\ cursor = ghVer /\ gh \in {"open", "closed"})
        => seen = gh
====
