---- MODULE DirectoryFeed -------------------------------------------------------
\* The registry's two writers on a hosted org deployment, across leader
\* changes (plan rev 4, contracts 3, 4 and 11): the directory feed, which only
\* the leader reads, and the just-in-time create at a first sign-in. Time and
\* the socket's bounds are HostedSignIn.tla's; this model has no clock.
\*
\* Owners (one per fact):
\*   idp, events  the identity provider: the membership truth and its ordered
\*                feed of facts ("admin", "member", "removed").
\*   reg, cursor, rv, fence
\*                the registry store: the membership as Nessa sees it, how many
\*                facts it applied, its revision, and its own fence. Every
\*                write names the revision it read and carries an epoch.
\*   lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole
\*                each process, for itself: whether it leads and has caught the
\*                feed up, its epoch, and the reads behind its pending writes.
\*   token        the one identity token the provider issued (its role).
\*   Ghost: hi (the highest cursor ever stored); behind (a new leader admitted
\*   a sign-in before it applied every fact that existed when it took over);
\*   head (how many facts existed at the last takeover); failed (a leader
\*   change happened, for a witness); deposed (a write by a process below the
\*   fence landed).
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
RevisionCas == TRUE          \* every registry write names the revision it read
CatchUpBeforeServe == TRUE   \* a new leader reads the feed to its head first

VARIABLES idp, events, reg, cursor, rv, fence,
          lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole,
          token, hi, behind, head, failed, deposed

vars == <<idp, events, reg, cursor, rv, fence, lead, ready, epoch, pcur, prv, pfact,
          unapplied, jrv, jrole, token, hi, behind, head, failed, deposed>>

Witness == TRUE
ControlScope == TRUE

Active(r) == r \in Roles

Init ==
  /\ idp = "admin" /\ events = << >>
  /\ reg = "none" /\ cursor = 0 /\ rv = 0 /\ fence = 1
  /\ lead = "a" /\ ready = TRUE
  /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ pcur = [p \in Procs |-> 0] /\ prv = [p \in Procs |-> 0]
  /\ pfact = [p \in Procs |-> "none"] /\ unapplied = "none"
  /\ jrv = [p \in Procs |-> 0] /\ jrole = [p \in Procs |-> "none"]
  /\ token = "none" /\ hi = 0 /\ behind = FALSE /\ head = 0 /\ failed = FALSE /\ deposed = FALSE

\* The provider's changes follow a fixed script, so a paused leader can hold
\* an older fact than one already applied: removed, then admin again.
Script == <<"removed", "admin">>

Change ==
  /\ Len(events) < MaxEvents
  /\ idp' = Script[Len(events) + 1] /\ events' = Append(events, idp')
  /\ UNCHANGED <<reg, cursor, rv, fence, lead, ready, epoch, pcur, prv, pfact,
                 unapplied, jrv, jrole, token, hi, behind, head, failed, deposed>>

Issue ==
  /\ token = "none" /\ Active(idp)
  /\ token' = idp
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, lead, ready, epoch, pcur, prv,
                 pfact, unapplied, jrv, jrole, hi, behind, head, failed, deposed>>

Accepts(p, read) ==
  /\ FenceCheck => epoch[p] >= fence
  /\ RevisionCas => rv = read

\* A sign-in on the leader. A known active membership admits at once; an
\* unknown one starts a just-in-time create (read, then guarded write).
SignIn ==
  /\ lead # "none" /\ ready /\ token # "none" /\ Active(reg)
  /\ behind' = (behind \/ (failed /\ cursor < head))
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, lead, ready, epoch, pcur, prv,
                 pfact, unapplied, jrv, jrole, token, hi, head, failed, deposed>>

JitRead ==
  /\ lead # "none" /\ ready /\ token # "none" /\ reg = "none" /\ jrole[lead] = "none"
  /\ jrv' = [jrv EXCEPT ![lead] = rv] /\ jrole' = [jrole EXCEPT ![lead] = token]
  /\ behind' = (behind \/ (failed /\ cursor < head))
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, lead, ready, epoch, pcur, prv,
                 pfact, unapplied, token, hi, head, failed, deposed>>

JitWrite(p) ==
  /\ jrole[p] # "none"
  /\ IF Accepts(p, jrv[p])
       THEN /\ reg' = jrole[p] /\ rv' = rv + 1
            /\ deposed' = (deposed \/ epoch[p] < fence)
       ELSE UNCHANGED <<reg, rv, deposed>>
  /\ jrole' = [jrole EXCEPT ![p] = "none"]
  /\ UNCHANGED <<idp, events, cursor, fence, lead, ready, epoch, pcur, prv, pfact,
                 unapplied, jrv, token, hi, behind, head, failed>>

ReadFeed(p) ==
  /\ epoch[p] > 0 /\ pfact[p] = "none" /\ cursor < Len(events)
  /\ pcur' = [pcur EXCEPT ![p] = cursor] /\ prv' = [prv EXCEPT ![p] = rv]
  /\ pfact' = [pfact EXCEPT ![p] = events[cursor + 1]]
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, lead, ready, epoch, unapplied,
                 jrv, jrole, token, hi, behind, head, failed, deposed>>

WriteFeed(p) ==
  /\ pfact[p] # "none"
  /\ IF Accepts(p, prv[p])
       THEN IF AtomicCursor
              THEN /\ reg' = pfact[p] /\ cursor' = pcur[p] + 1 /\ rv' = rv + 1
                   /\ unapplied' = unapplied
                   /\ deposed' = (deposed \/ epoch[p] < fence)
              ELSE /\ cursor' = pcur[p] + 1 /\ rv' = rv + 1
                   /\ unapplied' = pfact[p] /\ reg' = reg
                   /\ deposed' = (deposed \/ epoch[p] < fence)
       ELSE UNCHANGED <<reg, cursor, rv, unapplied, deposed>>
  /\ pfact' = [pfact EXCEPT ![p] = "none"]
  /\ hi' = IF cursor' > hi THEN cursor' ELSE hi
  /\ UNCHANGED <<idp, events, fence, lead, ready, epoch, pcur, prv, jrv, jrole, token,
                 behind, head, failed>>

\* Only with AtomicCursor = FALSE: the second half, by the leader.
FinishWrite ==
  /\ unapplied # "none" /\ lead # "none"
  /\ reg' = unapplied /\ unapplied' = "none" /\ rv' = rv + 1
  /\ UNCHANGED <<idp, events, cursor, fence, lead, ready, epoch, pcur, prv, pfact, jrv,
                 jrole, token, hi, behind, head, failed, deposed>>

\* The leader stops (crash or long pause): a half-done write is lost; its
\* pending reads stay with it, so it may write them later (a zombie).
Stop ==
  /\ lead # "none" /\ fence < MaxEpoch
  /\ lead' = "none" /\ ready' = FALSE /\ unapplied' = "none"
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, epoch, pcur, prv, pfact, jrv,
                 jrole, token, hi, behind, head, failed, deposed>>

\* After the lease TTL another process takes the lease and raises the fence.
Takeover(q) ==
  /\ lead = "none" /\ epoch[q] < fence
  /\ lead' = q /\ epoch' = [epoch EXCEPT ![q] = fence + 1] /\ fence' = fence + 1
  /\ ready' = ~CatchUpBeforeServe
  /\ head' = Len(events) /\ failed' = TRUE
  /\ UNCHANGED <<idp, events, reg, cursor, rv, pcur, prv, pfact, unapplied, jrv, jrole,
                 token, hi, behind, deposed>>

CatchUp ==
  /\ lead # "none" /\ ~ready /\ cursor = Len(events) /\ pfact[lead] = "none"
  /\ ready' = TRUE
  /\ UNCHANGED <<idp, events, reg, cursor, rv, fence, lead, epoch, pcur, prv, pfact,
                 unapplied, jrv, jrole, token, hi, behind, head, failed, deposed>>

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

\* A new leader admits no sign-in before it applied every fact that existed
\* when it took the lease (the lease gap is not added to the event path).
ServeCaughtUp == ~behind

\* No write from a process below the store's fence lands (contract 3).
NoDeposedWrite == ~deposed

Constraint == ControlScope
================================================================================
