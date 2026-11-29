---- MODULE IssueSourceSync ----
\* A project that takes its issues from a GitHub repository, read only
\* (crates/nessa-issues/src/application/service.rs, IssuesService::sync).
\* GitHub opens and closes its issues at any time. A sync reads the open
\* issues, possibly cut short, and then applies one outside issue at a time:
\* open a Nessa issue linked to it, reopen its mirror, or close a mirror
\* that is no longer open there. Syncs, source changes, a person's new issue
\* and a person's new link each take the service's one issue lock.
EXTENDS Naturals, FiniteSets, TLC
\* The repository's issues and two syncs that may run at once.
CONSTANTS Outside, Syncers
VARIABLES source, gh, mirrors, mstatus, lock, pc, snapOpen, snapComplete,
          openAtRead, snapMirrored, work, events, wrongClose, strayWrite, ownInTracked
vars == <<source, gh, mirrors, mstatus, lock, pc, snapOpen, snapComplete,
          openAtRead, snapMirrored, work, events, wrongClose, strayWrite, ownInTracked>>

None == "none"
MaxEvents == 2

Sym == Permutations(Outside) \cup Permutations(Syncers)

Init ==
    /\ source = "repo"
    /\ gh = [g \in Outside |-> "absent"]
    /\ mirrors = [g \in Outside |-> 0]
    /\ mstatus = [g \in Outside |-> "open"]
    /\ lock = None
    /\ pc = [s \in Syncers |-> "idle"]
    /\ snapOpen = [s \in Syncers |-> {}]
    /\ snapComplete = [s \in Syncers |-> TRUE]
    /\ openAtRead = [s \in Syncers |-> {}]
    /\ snapMirrored = [s \in Syncers |-> {}]
    /\ work = [s \in Syncers |-> {}]
    /\ events = 0
    /\ wrongClose = FALSE /\ strayWrite = FALSE /\ ownInTracked = FALSE

Tracker == <<lock, pc, snapOpen, snapComplete, openAtRead, snapMirrored, work>>
Flags == <<wrongClose, strayWrite, ownInTracked>>

\* GitHub opens, closes and reopens its issues; Nessa never writes there.
GhOpen(g) ==
    /\ gh[g] \in {"absent", "closed"} /\ events < MaxEvents
    /\ gh' = [gh EXCEPT ![g] = "open"] /\ events' = events + 1
    /\ UNCHANGED <<source, mirrors, mstatus, Tracker, Flags>>

GhClose(g) ==
    /\ gh[g] = "open" /\ events < MaxEvents
    /\ gh' = [gh EXCEPT ![g] = "closed"] /\ events' = events + 1
    /\ UNCHANGED <<source, mirrors, mstatus, Tracker, Flags>>

\* The person switches the project between Nessa and the repository. It
\* waits for a running sync, so a sync's writes never outlive its source.
SetSource(to) ==
    /\ lock = None /\ source # to /\ events < MaxEvents
    /\ source' = to /\ events' = events + 1
    /\ UNCHANGED <<gh, mirrors, mstatus, Tracker, Flags>>

\* The person opens an issue of their own. The store opens it only in a
\* project that takes its issues from Nessa.
PersonCreate ==
    /\ lock = None /\ events < MaxEvents
    /\ IF source = "nessa"
       THEN ownInTracked' = (ownInTracked \/ source = "repo")
       ELSE UNCHANGED ownInTracked
    /\ events' = events + 1
    /\ UNCHANGED <<source, gh, mirrors, mstatus, Tracker, wrongClose, strayWrite>>

\* The person closes or reopens a mirror in Nessa. A later sync follows GitHub.
PersonMove(g) ==
    /\ mirrors[g] > 0 /\ events < MaxEvents
    /\ mstatus' = [mstatus EXCEPT ![g] = IF @ = "open" THEN "closed" ELSE "open"]
    /\ events' = events + 1
    /\ UNCHANGED <<source, gh, mirrors, Tracker, Flags>>

StartSync(s) ==
    /\ pc[s] = "idle" /\ lock = None /\ source = "repo"
    /\ lock' = s /\ pc' = [pc EXCEPT ![s] = "read"]
    /\ UNCHANGED <<source, gh, mirrors, mstatus, snapOpen, snapComplete, openAtRead,
                   snapMirrored, work, events, Flags>>

\* One read of the repository's open issues, and of the project's issues
\* that already link to one. A read cut short holds only some of the open
\* issues, and says so.
ReadTracker(s) ==
    /\ pc[s] = "read"
    /\ LET open == {g \in Outside : gh[g] = "open"} IN
       \E part \in SUBSET open, complete \in BOOLEAN :
          \* A cut-short read that happened to hold every open issue acts
          \* as a complete one that closes nothing, which `complete` covers.
          /\ complete = (part = open)
          /\ snapOpen' = [snapOpen EXCEPT ![s] = part]
          /\ snapComplete' = [snapComplete EXCEPT ![s] = complete]
          /\ openAtRead' = [openAtRead EXCEPT ![s] = open]
    /\ snapMirrored' = [snapMirrored EXCEPT ![s] = {g \in Outside : mirrors[g] > 0}]
    /\ work' = [work EXCEPT ![s] = Outside]
    /\ pc' = [pc EXCEPT ![s] = "apply"]
    /\ UNCHANGED <<source, gh, mirrors, mstatus, lock, events, Flags>>

\* Whether the sync may close a mirror the read did not list.
MayClose(s) == snapComplete[s]

\* Apply the read to one outside issue.
Apply(s, g) ==
    /\ pc[s] = "apply" /\ g \in work[s]
    /\ LET listed == g \in snapOpen[s]
           create == listed /\ g \notin snapMirrored[s]
           reopen == listed /\ mirrors[g] > 0 /\ mstatus[g] = "closed"
           close == ~listed /\ MayClose(s) /\ mirrors[g] > 0 /\ mstatus[g] = "open"
           wrote == create \/ reopen \/ close
       IN /\ mirrors' = [mirrors EXCEPT ![g] = IF create THEN @ + 1 ELSE @]
          /\ mstatus' = [mstatus EXCEPT ![g] =
                           IF create \/ reopen THEN "open" ELSE IF close THEN "closed" ELSE @]
          /\ wrongClose' = (wrongClose \/ (close /\ g \in openAtRead[s]))
          /\ strayWrite' = (strayWrite \/ (wrote /\ source # "repo"))
    /\ work' = [work EXCEPT ![s] = @ \ {g}]
    /\ UNCHANGED <<source, gh, lock, pc, snapOpen, snapComplete, openAtRead, snapMirrored,
                   events, ownInTracked>>

FinishSync(s) ==
    /\ pc[s] = "apply" /\ work[s] = {}
    /\ pc' = [pc EXCEPT ![s] = "idle"]
    /\ lock' = IF lock = s THEN None ELSE lock
    /\ UNCHANGED <<source, gh, mirrors, mstatus, snapOpen, snapComplete, openAtRead,
                   snapMirrored, work, events, Flags>>

Next ==
    \/ \E g \in Outside : GhOpen(g) \/ GhClose(g) \/ PersonMove(g)
    \/ \E to \in {"nessa", "repo"} : SetSource(to)
    \/ PersonCreate
    \/ \E s \in Syncers :
        \/ StartSync(s) \/ ReadTracker(s) \/ FinishSync(s)
        \/ \E g \in Outside : Apply(s, g)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ source \in {"nessa", "repo"}
    /\ gh \in [Outside -> {"absent", "open", "closed"}]
    /\ mirrors \in [Outside -> 0..2]
    /\ lock \in Syncers \cup {None}

\* One Nessa issue per outside issue.
OneMirrorEach == \A g \in Outside : mirrors[g] <= 1

\* A sync closes a mirror only when its read showed the outside issue was
\* not open; a read cut short closes nothing.
NoWrongClose == ~wrongClose

\* A sync writes only while the project still takes its issues from the
\* repository it read.
NoStrayWrite == ~strayWrite

\* A project that takes its issues from GitHub has none of Nessa's own.
NoOwnIssueInTrackedProject == ~ownInTracked
====
