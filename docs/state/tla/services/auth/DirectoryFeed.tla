---- MODULE DirectoryFeed -------------------------------------------------------
\* The registry's two writers on a hosted org deployment, across leader
\* changes (plan rev 4, contracts 3, 4 and 11): the directory feed, which only
\* the leader reads, and the just-in-time create at a first sign-in. Time and
\* the socket's bounds are HostedSignIn.tla's; this model has no clock.
\*
\* Owners (one per fact):
\*   idp, events  the identity provider: the membership truth and its ordered
\*                feed of facts ("admin", "member", "removed").
\*   reg, cursor, fence
\*                the registry store: the membership as Nessa sees it, how many
\*                facts it applied, and its own fence. Every write carries the
\*                writer's epoch and lands only if what it read still holds:
\*                the just-in-time create only while nothing is recorded for
\*                the person, a feed write only while the cursor is the one it
\*                read. Neither names an org-wide revision.
\*   lead, ready, epoch, pcur, pfact, unapplied, jrole
\*                each process, for itself: whether it leads and has caught the
\*                feed up, its epoch, and the reads behind its pending writes.
\*   token        the one identity token the provider issued (its role).
\*   Ghost: hi (the highest cursor ever stored); stale (a sign-in was admitted
\*   or a person created while the provider says removed and that removal
\*   already existed when the current leader took over); head (how many facts
\*   existed at the last takeover); failed (a leader change happened);
\*   deposed (a write by a process below the fence landed).
EXTENDS Naturals, Sequences

CONSTANTS
  MaxEvents,   \* how much of Script the provider plays (at most 2)
  MaxEpoch     \* bound on leader changes

Procs == {"a", "b"}
Roles == {"admin", "member"}

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/hosted-sign-in.mjs).
AtomicCursor == TRUE         \* the fact and the cursor land in one write
FenceCheck == TRUE           \* the registry refuses a write below its fence
WriteIfUnchanged == TRUE     \* each registry write lands only if what it read still holds
CatchUpBeforeServe == TRUE   \* a new leader reads the feed to its head first

VARIABLES idp, events, reg, cursor, fence,
          lead, ready, epoch, pcur, pfact, unapplied, jrole,
          token, hi, stale, head, failed, deposed

vars == <<idp, events, reg, cursor, fence, lead, ready, epoch, pcur, pfact,
          unapplied, jrole, token, hi, stale, head, failed, deposed>>

Witness == TRUE
ControlScope == TRUE

Active(r) == r \in Roles

Init ==
  /\ idp = "admin" /\ events = << >>
  /\ reg = "none" /\ cursor = 0 /\ fence = 1
  /\ lead = "a" /\ ready = TRUE
  /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ pcur = [p \in Procs |-> 0]
  /\ pfact = [p \in Procs |-> "none"] /\ unapplied = "none"
  /\ jrole = [p \in Procs |-> "none"]
  /\ token = "none" /\ hi = 0 /\ stale = FALSE /\ head = 0 /\ failed = FALSE /\ deposed = FALSE

\* The provider's changes follow a fixed script, so a paused leader can hold
\* an older fact than one already applied: removed, then admin again.
Script == <<"removed", "admin">>

Change ==
  /\ Len(events) < MaxEvents
  /\ idp' = Script[Len(events) + 1] /\ events' = Append(events, idp')
  /\ UNCHANGED <<reg, cursor, fence, lead, ready, epoch, pcur, pfact,
                 unapplied, jrole, token, hi, stale, head, failed, deposed>>

Issue ==
  /\ token = "none" /\ Active(idp)
  /\ token' = idp
  /\ UNCHANGED <<idp, events, reg, cursor, fence, lead, ready, epoch, pcur,
                 pfact, unapplied, jrole, hi, stale, head, failed, deposed>>

Fenced(p) == FenceCheck => epoch[p] >= fence

\* Provider truth at an admission: the provider says removed and said so
\* already when the current leader took over (no newer fact since).
KnownRemoved == failed /\ idp = "removed" /\ Len(events) = head

\* A sign-in on the leader. A known active membership admits at once; an
\* unknown one starts a just-in-time create (read, then conditional write).
SignIn ==
  /\ lead # "none" /\ ready /\ token # "none" /\ Active(reg)
  /\ stale' = (stale \/ KnownRemoved)
  /\ UNCHANGED <<idp, events, reg, cursor, fence, lead, ready, epoch, pcur,
                 pfact, unapplied, jrole, token, hi, head, failed, deposed>>

JitRead ==
  /\ lead # "none" /\ ready /\ token # "none" /\ reg = "none" /\ jrole[lead] = "none"
  /\ jrole' = [jrole EXCEPT ![lead] = token]
  /\ stale' = (stale \/ KnownRemoved)
  /\ UNCHANGED <<idp, events, reg, cursor, fence, lead, ready, epoch, pcur,
                 pfact, unapplied, token, hi, head, failed, deposed>>

JitWrite(p) ==
  /\ jrole[p] # "none"
  /\ IF Fenced(p) /\ (WriteIfUnchanged => reg = "none")
       THEN /\ reg' = jrole[p]
            /\ deposed' = (deposed \/ epoch[p] < fence)
       ELSE UNCHANGED <<reg, deposed>>
  /\ jrole' = [jrole EXCEPT ![p] = "none"]
  /\ UNCHANGED <<idp, events, cursor, fence, lead, ready, epoch, pcur, pfact,
                 unapplied, token, hi, stale, head, failed>>

ReadFeed(p) ==
  /\ epoch[p] > 0 /\ pfact[p] = "none" /\ cursor < Len(events)
  /\ pcur' = [pcur EXCEPT ![p] = cursor]
  /\ pfact' = [pfact EXCEPT ![p] = events[cursor + 1]]
  /\ UNCHANGED <<idp, events, reg, cursor, fence, lead, ready, epoch, unapplied,
                 jrole, token, hi, stale, head, failed, deposed>>

WriteFeed(p) ==
  /\ pfact[p] # "none"
  /\ IF Fenced(p) /\ (WriteIfUnchanged => cursor = pcur[p])
       THEN IF AtomicCursor
              THEN /\ reg' = pfact[p] /\ cursor' = pcur[p] + 1
                   /\ unapplied' = unapplied
                   /\ deposed' = (deposed \/ epoch[p] < fence)
              ELSE /\ cursor' = pcur[p] + 1
                   /\ unapplied' = pfact[p] /\ reg' = reg
                   /\ deposed' = (deposed \/ epoch[p] < fence)
       ELSE UNCHANGED <<reg, cursor, unapplied, deposed>>
  /\ pfact' = [pfact EXCEPT ![p] = "none"]
  /\ hi' = IF cursor' > hi THEN cursor' ELSE hi
  /\ UNCHANGED <<idp, events, fence, lead, ready, epoch, pcur, jrole, token,
                 stale, head, failed>>

\* Only with AtomicCursor = FALSE: the second half, by the leader.
FinishWrite ==
  /\ unapplied # "none" /\ lead # "none"
  /\ reg' = unapplied /\ unapplied' = "none"
  /\ UNCHANGED <<idp, events, cursor, fence, lead, ready, epoch, pcur, pfact,
                 jrole, token, hi, stale, head, failed, deposed>>

\* The leader stops (crash or long pause): a half-done write is lost; its
\* pending reads stay with it, so it may write them later (a zombie).
Stop ==
  /\ lead # "none" /\ fence < MaxEpoch
  /\ lead' = "none" /\ ready' = FALSE /\ unapplied' = "none"
  /\ UNCHANGED <<idp, events, reg, cursor, fence, epoch, pcur, pfact, jrole,
                 token, hi, stale, head, failed, deposed>>

\* After the lease TTL another process takes the lease and raises the fence.
Takeover(q) ==
  /\ lead = "none" /\ epoch[q] < fence
  /\ lead' = q /\ epoch' = [epoch EXCEPT ![q] = fence + 1] /\ fence' = fence + 1
  /\ ready' = ~CatchUpBeforeServe
  /\ head' = Len(events) /\ failed' = TRUE
  /\ UNCHANGED <<idp, events, reg, cursor, pcur, pfact, unapplied, jrole,
                 token, hi, stale, deposed>>

CatchUp ==
  /\ lead # "none" /\ ~ready /\ cursor = Len(events) /\ pfact[lead] = "none"
  /\ ready' = TRUE
  /\ UNCHANGED <<idp, events, reg, cursor, fence, lead, epoch, pcur, pfact,
                 unapplied, jrole, token, hi, stale, head, failed, deposed>>

Next ==
  \/ Change
  \/ Issue \/ SignIn \/ JitRead \/ FinishWrite \/ Stop \/ CatchUp
  \/ \E p \in Procs : ReadFeed(p) \/ WriteFeed(p) \/ JitWrite(p) \/ Takeover(p)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ reg \in Roles \cup {"none", "removed"}
  /\ lead \in Procs \cup {"none"}

\* After the registry applied a fact it holds exactly that fact until the
\* next one: no token, no paused leader and no lost write changes it.
RegistryFollowsFeed == (cursor > 0 /\ unapplied = "none") => reg = events[cursor]

\* The registry never goes back to an older feed position.
CursorNeverRegresses == cursor >= hi

\* A new leader neither admits nor creates a person the provider had already
\* removed when it took the lease (the lease gap is not added to the event
\* path a second time).
NoAdmitAfterKnownRemoval == ~stale

\* Guard check, not a found bug: no write from a process below the store's
\* fence lands. Contract 3 requires the fence; in this model the conditional
\* writes alone already keep the registry on the feed.
NoDeposedWrite == ~deposed

Constraint == ControlScope
================================================================================
