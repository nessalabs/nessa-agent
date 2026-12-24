---- MODULE IssueSourceSync ----
\* Where a project takes its issues from, and the runs that read it
\* (docs/state/services/gateway/issue-source-sync.md). New project stores
\* the chosen source as a pending row before it makes the channel, and
\* arms the row once the channel exists. One sync runner per project reads
\* the repository; triggers that arrive while it runs fold into one more
\* run. The issue store takes each sync write, and its "last synced" mark,
\* only while the project's source version is the one the run read, and
\* keeps one mirror per outside issue.
\*
\* Repositories A and B each hold an issue numbered 1 (A1, B1), so a write
\* meant for one repository can land while the project takes the other.
\* How a mirror follows its GitHub issue, through the built-in GitHub
\* provider, is ProviderMirrorSync.tla.
EXTENDS Integers, FiniteSets, TLC
VARIABLES chan, row, source, srcVer, mirrors,
          run, again, unseen, readVer, readRepo, listed, work,
          synced, listedCurrent, person, saw, events,
          crossWrite, orphanWrite, ownTop
vars == <<chan, row, source, srcVer, mirrors,
          run, again, unseen, readVer, readRepo, listed, work,
          synced, listedCurrent, person, saw, events,
          crossWrite, orphanWrite, ownTop>>

Repos == {"A", "B"}
Outside == {"A1", "B1"}
RepoOf(o) == IF o = "A1" THEN "A" ELSE "B"
MaxEvents == 2

Init ==
    /\ chan = "none" /\ row = "none" /\ source = "nessa" /\ srcVer = 0
    /\ mirrors = [o \in Outside |-> 0]
    /\ run = "idle" /\ again = FALSE /\ unseen = FALSE
    /\ readVer = 0 /\ readRepo = "nessa" /\ listed = {} /\ work = {}
    /\ synced = -1 /\ listedCurrent = FALSE
    /\ person = "idle" /\ saw = "nessa"
    /\ events = 0
    /\ crossWrite = FALSE /\ orphanWrite = FALSE /\ ownTop = FALSE

Runner == <<run, again, unseen, readVer, readRepo, listed, work>>
Flags == <<crossWrite, orphanWrite, ownTop>>

\* A reason to read: an armed source set to a repository, the person
\* opening the layout or pressing Sync now, the timer, or a live GitHub
\* event. With no run, it starts one; before the read has begun, it is the
\* same read; once the read has begun, it asks for one more run.
Wake ==
    /\ unseen' = TRUE
    /\ IF run = "idle" THEN run' = "list" /\ UNCHANGED again
       ELSE IF run = "list" THEN UNCHANGED <<run, again>>
       ELSE again' = TRUE /\ UNCHANGED run

\* The store's unique index on mirrors: one per outside issue, keyed by
\* GitHub's repository id and the issue number, checked in the write.
Free(o) == mirrors[o] = 0

\* The store's fence: a run's write is taken only while the project's
\* source version is the one the run read.
Fresh == srcVer = readVer

\* New project with repository A: the handler stores the source as a
\* pending row under the channel's id first. A pending row is a GitHub
\* source to issues.create, and nothing syncs it.
WritePending ==
    /\ chan = "none" /\ row = "none"
    /\ row' = "pending" /\ source' = "A" /\ srcVer' = srcVer + 1
    /\ listedCurrent' = FALSE
    /\ UNCHANGED <<chan, mirrors, Runner, synced, person, saw, events, Flags>>

\* projects.create runs its own checks and may refuse.
CreateChannel ==
    /\ chan = "none" /\ row = "pending"
    /\ chan' \in {"exists", "refused"}
    /\ UNCHANGED <<row, source, srcVer, mirrors, Runner, synced, listedCurrent,
                   person, saw, events, Flags>>

\* A refused create removes its pending row.
DropPending ==
    /\ chan = "refused" /\ row = "pending"
    /\ row' = "none" /\ source' = "nessa" /\ srcVer' = srcVer + 1
    /\ listedCurrent' = FALSE
    /\ UNCHANGED <<chan, mirrors, Runner, synced, person, saw, events, Flags>>

\* Once the channel exists, the row is armed and the first run starts.
Arm ==
    /\ chan = "exists" /\ row = "pending"
    /\ row' = "armed"
    /\ Wake
    /\ UNCHANGED <<chan, source, srcVer, mirrors, readVer, readRepo, listed, work,
                   synced, listedCurrent, person, saw, events, Flags>>

\* The person changes the source in project settings. It never waits for
\* a run: the version moves on and a repository wakes the runner.
SetSource(to) ==
    /\ chan = "exists" /\ row = "armed" /\ source # to /\ events < MaxEvents
    /\ source' = to /\ srcVer' = srcVer + 1 /\ events' = events + 1
    /\ listedCurrent' = FALSE
    /\ IF to \in Repos THEN Wake ELSE UNCHANGED <<run, again, unseen>>
    /\ UNCHANGED <<chan, row, mirrors, readVer, readRepo, listed, work, synced,
                   person, saw, Flags>>

Trigger ==
    /\ row = "armed" /\ source \in Repos /\ events < MaxEvents
    /\ events' = events + 1
    /\ Wake
    /\ UNCHANGED <<chan, row, source, srcVer, mirrors, readVer, readRepo, listed, work,
                   synced, listedCurrent, person, saw, Flags>>

\* The person opens a top-level issue of their own, once: the window reads the
\* project, then asks the store to open it. (A split's child, under a
\* mirror, is allowed in any project and is not top-level.)
PersonAsk ==
    /\ chan = "exists" /\ person = "idle"
    /\ person' = "create" /\ saw' = source
    /\ UNCHANGED <<chan, row, source, srcVer, mirrors, Runner, synced, listedCurrent,
                   events, Flags>>

\* The store opens it only while the project takes its issues from Nessa,
\* read in the insert's own transaction.
Admits == source = "nessa"

PersonCommit ==
    /\ person = "create"
    /\ person' = "done"
    /\ ownTop' = (ownTop \/ (Admits /\ source # "nessa"))
    /\ UNCHANGED <<chan, row, source, srcVer, mirrors, Runner, synced, listedCurrent,
                   saw, events, crossWrite, orphanWrite>>

\* One read of the repository. Which issues it lists, and how a mirror
\* follows them, is ProviderMirrorSync.tla; here it lists the repository's
\* issue. A row that is not armed, or a project that now takes its issues
\* from Nessa, ends the run.
ReadList ==
    /\ run = "list"
    /\ readVer' = srcVer /\ readRepo' = source /\ unseen' = FALSE
    /\ IF row = "armed" /\ source \in Repos
       THEN /\ listed' = {o \in Outside : RepoOf(o) = source}
            /\ work' = listed'
            /\ listedCurrent' = TRUE
            /\ run' = "apply"
       ELSE /\ run' = "idle"
            /\ UNCHANGED <<listed, work, listedCurrent>>
    /\ UNCHANGED <<chan, row, source, srcVer, mirrors, again, synced, person, saw,
                   events, Flags>>

\* Open a mirror for a listed issue that has none.
Apply(o) ==
    /\ run = "apply" /\ o \in work
    /\ LET wrote == Fresh /\ o \in listed /\ Free(o)
       IN /\ mirrors' = [mirrors EXCEPT ![o] = IF wrote THEN @ + 1 ELSE @]
          /\ crossWrite' = (crossWrite \/ (wrote /\ source # RepoOf(o)))
          /\ orphanWrite' = (orphanWrite \/ (wrote /\ chan # "exists"))
    /\ work' = work \ {o}
    /\ UNCHANGED <<chan, row, source, srcVer, run, again, unseen, readVer, readRepo,
                   listed, synced, listedCurrent, person, saw, events, ownTop>>

\* The run ends and marks the source synced, under the same fence. A
\* trigger that came after its read began starts one more run.
Finish ==
    /\ run = "apply" /\ work = {}
    /\ synced' = IF Fresh THEN srcVer ELSE synced
    /\ IF again THEN run' = "list" ELSE run' = "idle"
    /\ again' = FALSE
    /\ UNCHANGED <<chan, row, source, srcVer, mirrors, unseen, readVer, readRepo, listed,
                   work, listedCurrent, person, saw, events, Flags>>

Next ==
    \/ WritePending \/ CreateChannel \/ DropPending \/ Arm
    \/ \E to \in {"nessa"} \cup Repos : SetSource(to)
    \/ Trigger \/ PersonAsk \/ PersonCommit \/ ReadList \/ Finish
    \/ \E o \in Outside : Apply(o)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ chan \in {"none", "exists", "refused"}
    /\ row \in {"none", "pending", "armed"}
    /\ source \in {"nessa"} \cup Repos
    /\ mirrors \in [Outside -> Nat]
    /\ run \in {"idle", "list", "apply"}

\* One mirror per outside issue in a project.
OneMirrorEach == \A o \in Outside : mirrors[o] <= 1

\* A run writes a mirror of repository X only while the project takes its
\* issues from X.
NoCrossRepoWrite == ~crossWrite

\* "Synced" for the current source setting only after a read of it.
MarkMatchesRead == synced = srcVer => listedCurrent

\* No sync writes into a project whose channel does not exist.
NoWriteWithoutProject == ~orphanWrite

\* A channel is never listed before its source is stored.
VisibleHasSource == chan = "exists" => row # "none"

\* No top-level issue of Nessa's own is opened while the project takes its
\* issues from GitHub, or while its GitHub source is pending.
NoOwnTopLevelInTrackedProject == ~ownTop

\* When the runner is idle, no trigger is waiting for a read.
NoLostTrigger == run = "idle" => ~unseen
====
