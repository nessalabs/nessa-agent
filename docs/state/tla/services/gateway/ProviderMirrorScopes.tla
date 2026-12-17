---- MODULE ProviderMirrorScopes ----
EXTENDS Naturals, Sequences, FiniteSets, TLC

\* One registration with several scopes (GitHub: one per repository). Each
\* scope has its own change log, cursor, full scan and epoch. An item's
\* address is modelled by its scope alone: a scope holds at most one item at
\* a time, which is enough for moves, reuse and removal.
\*
\* A provider may never log a removal (GitHub gives no deletion evidence):
\* then it owes the scope a cursor expiry, and the full scan that follows
\* finds the deletion. A full scan lists every item in the scope, each with
\* its own classification.
\*
\* The store keeps one link per handle it minted a Nessa issue for
\* (`known`): the scope it was last put in (`at`) and whether its mirror is
\* open (`shared`). A local-only put of a known handle withdraws its mirror
\* and records where it is; a local-only put of any other handle is skipped.
\*
\* The provider can revoke the caller's access to a scope (`revoked`) and
\* grant it again. The gateway learns of it when it opens the scope
\* (`fenced`): it then withdraws every mirror in that scope (`lost`), drops
\* what is in flight for it by epoch, and owes the scope a full scan once
\* access returns.
CONSTANTS Handles, Scopes, MaxLog, MaxBumps, LoggedRemovals

None == "none"

VARIABLES upstream, local, logs, cursor, epoch, links, mints, inflight,
          following, scanning, owed, gone, bumps, revoked, fenced, lost
vars == <<upstream, local, logs, cursor, epoch, links, mints, inflight,
          following, scanning, owed, gone, bumps, revoked, fenced, lost>>

Access == <<revoked, fenced, lost>>

LogLength == LET Sum[S \in SUBSET Scopes] ==
                   IF S = {} THEN 0
                   ELSE LET s == CHOOSE x \in S: TRUE IN Len(logs[s]) + Sum[S \ {s}]
             IN Sum[Scopes]

Occupied(s) == \E h \in Handles: upstream[h] = s

Init ==
  /\ upstream = [h \in Handles |-> None]
  /\ local = [h \in Handles |-> FALSE]
  /\ logs = [s \in Scopes |-> <<>>]
  /\ cursor = [s \in Scopes |-> 0]
  /\ epoch = [s \in Scopes |-> 0]
  /\ links = [h \in Handles |-> [known |-> FALSE, at |-> None, shared |-> FALSE]]
  /\ mints = [h \in Handles |-> 0]
  /\ inflight = {}
  /\ following = TRUE
  /\ scanning = [s \in Scopes |-> FALSE]
  /\ owed = [s \in Scopes |-> FALSE]
  /\ gone = [h \in Handles |-> FALSE]
  /\ bumps = 0
  /\ revoked = [s \in Scopes |-> FALSE]
  /\ fenced = [s \in Scopes |-> FALSE]
  /\ lost = [h \in Handles |-> FALSE]

Sync == <<cursor, epoch, links, mints, inflight, following, scanning, bumps>>

\* Upstream puts handle h in scope s, shareable or local-only, and logs the
\* put there. A scope h leaves logs nothing, so the provider owes it a full
\* scan, as it does after a deletion it has no evidence of.
Put ==
  \E h \in Handles, s \in Scopes, l \in BOOLEAN:
    /\ LogLength < MaxLog
    /\ <<upstream[h], local[h]>> # <<s, l>>
    /\ upstream[h] = s \/ ~Occupied(s)
    /\ upstream' = [upstream EXCEPT ![h] = s]
    /\ local' = [local EXCEPT ![h] = l]
    /\ gone' = IF l THEN [gone EXCEPT ![h] = TRUE] ELSE gone
    /\ logs' = [logs EXCEPT ![s] = Append(@, [handle |-> h, at |-> s, local |-> l])]
    /\ owed' = IF upstream[h] \notin {None, s} THEN [owed EXCEPT ![upstream[h]] = TRUE] ELSE owed
    /\ UNCHANGED Sync
    /\ UNCHANGED Access

\* Upstream deletes h. With evidence it logs a removal in h's scope;
\* without, the provider owes that scope a cursor expiry.
Remove ==
  \E h \in Handles, logged \in LoggedRemovals:
    /\ upstream[h] # None
    /\ LET s == upstream[h] IN
       /\ upstream' = [upstream EXCEPT ![h] = None]
       /\ gone' = [gone EXCEPT ![h] = TRUE]
       /\ IF logged
            THEN /\ LogLength < MaxLog
                 /\ logs' = [logs EXCEPT ![s] = Append(@, [handle |-> h, at |-> None, local |-> FALSE])]
                 /\ UNCHANGED owed
            ELSE /\ owed' = [owed EXCEPT ![s] = TRUE]
                 /\ UNCHANGED logs
       /\ UNCHANGED local
       /\ UNCHANGED Sync
       /\ UNCHANGED Access
    /\ UNCHANGED Access

InFlight(s) == \E q \in inflight: q.scope = s

FetchChange ==
  \E s \in Scopes:
    /\ following /\ ~scanning[s] /\ ~InFlight(s) /\ ~revoked[s] /\ ~fenced[s]
    /\ cursor[s] < Len(logs[s])
    /\ inflight' = inflight \cup
         {[scope |-> s, kind |-> "change", epoch |-> epoch[s], base |-> cursor[s], snap |-> {}]}
    /\ UNCHANGED <<upstream, local, logs, cursor, epoch, links, mints, following, scanning,
                   owed, gone, bumps>>
    /\ UNCHANGED Access

\* A full scan returns every item in the scope as it is now. A change page
\* from before the scan may still be in flight: a restart lost it here, and
\* its late answer can still arrive.
FetchScan ==
  \E s \in Scopes:
    /\ following /\ scanning[s] /\ ~revoked[s] /\ ~fenced[s]
    /\ ~\E q \in inflight: q.scope = s /\ q.kind = "scan"
    /\ inflight' = inflight \cup
         {[scope |-> s, kind |-> "scan", epoch |-> epoch[s], base |-> Len(logs[s]),
           snap |-> {<<h, local[h]>> : h \in {x \in Handles: upstream[x] = s}}]}
    /\ owed' = [owed EXCEPT ![s] = FALSE]
    /\ UNCHANGED <<upstream, local, logs, cursor, epoch, links, mints, following, scanning,
                   gone, bumps>>
    /\ UNCHANGED Access

\* puts: handle -> local flag of the puts a commit in scope s applies.
\* clears: handles whose link sits in s and that the commit says are gone.
\* A put of a handle last seen in another scope moves its link there and
\* sends the scope it left into a full scan (rule 1); a removal only clears
\* a link that sits in the committing scope (rule 2). A put at an address
\* another handle's open link holds says that handle left it: its mirror
\* closes, keeping its issue and where it was last shown.
Settle(puts, clears, s) ==
  [h \in Handles |->
     IF h \in DOMAIN puts /\ (~puts[h] \/ links[h].known)
       THEN [known |-> links[h].known \/ ~puts[h], at |-> s, shared |-> ~puts[h]]
     ELSE IF h \in clears THEN [links[h] EXCEPT !.at = None, !.shared = FALSE]
     ELSE IF DOMAIN puts # {} /\ links[h].at = s THEN [links[h] EXCEPT !.shared = FALSE]
     ELSE links[h]]

Left(puts, s) ==
  {links[h].at : h \in {x \in DOMAIN puts: links[x].at # None /\ links[x].at # s}}

Apply(p, puts, clears, base) ==
  LET s == p.scope
      left == Left(puts, s)
  IN /\ links' = Settle(puts, clears, s)
     /\ mints' = [h \in Handles |->
                    IF h \in DOMAIN puts /\ ~puts[h] /\ ~links[h].known
                      THEN mints[h] + 1 ELSE mints[h]]
     /\ cursor' = [cursor EXCEPT ![s] = base]
     /\ epoch' = [x \in Scopes |-> IF x \in left THEN epoch[x] + 1 ELSE epoch[x]]
     /\ scanning' = [x \in Scopes |-> IF x \in left THEN TRUE
                                      ELSE IF x = s THEN FALSE ELSE scanning[x]]
     /\ lost' = [h \in Handles |-> lost[h] /\ ~links'[h].shared]

Current(p) ==
  /\ following
  /\ p.epoch = epoch[p.scope]
  /\ IF p.kind = "change" THEN ~scanning[p.scope] /\ p.base = cursor[p.scope]
     ELSE scanning[p.scope]

CommitChange(p) ==
  LET c == logs[p.scope][p.base + 1]
  IN IF c.at # None
       THEN Apply(p, c.handle :> c.local, {}, p.base + 1)
       ELSE Apply(p, <<>>, IF links[c.handle].at = p.scope THEN {c.handle} ELSE {}, p.base + 1)

CommitScan(p) ==
  LET listed == {x[1] : x \in p.snap}
      puts == [h \in listed |-> CHOOSE l \in BOOLEAN: <<h, l>> \in p.snap]
  IN Apply(p, puts, {h \in Handles: h \notin listed /\ links[h].at = p.scope}, p.base)

Commit ==
  \E p \in inflight:
    /\ inflight' = inflight \ {p}
    /\ IF Current(p)
         THEN IF p.kind = "change" THEN CommitChange(p) ELSE CommitScan(p)
         ELSE UNCHANGED <<cursor, epoch, links, mints, scanning, lost>>
    /\ UNCHANGED <<upstream, local, logs, following, owed, gone, bumps, revoked, fenced>>

CursorExpired ==
  \E s \in Scopes:
    /\ following /\ ~scanning[s] /\ bumps < MaxBumps
    /\ epoch' = [epoch EXCEPT ![s] = @ + 1]
    /\ scanning' = [scanning EXCEPT ![s] = TRUE]
    /\ bumps' = bumps + 1
    /\ UNCHANGED <<upstream, local, logs, cursor, links, mints, inflight, following, owed, gone>>
    /\ UNCHANGED Access

\* The provider answers cursorExpired on its own when it owes a scan.
Owed ==
  \E s \in Scopes:
    /\ following /\ owed[s] /\ ~scanning[s]
    /\ epoch' = [epoch EXCEPT ![s] = @ + 1]
    /\ scanning' = [scanning EXCEPT ![s] = TRUE]
    /\ UNCHANGED <<upstream, local, logs, cursor, links, mints, inflight, following, owed, gone,
                   bumps>>
    /\ UNCHANGED Access

Release ==
  /\ following /\ bumps < MaxBumps
  /\ following' = FALSE
  /\ epoch' = [s \in Scopes |-> epoch[s] + 1]
  /\ scanning' = [s \in Scopes |-> FALSE]
  /\ bumps' = bumps + 1
  /\ UNCHANGED <<upstream, local, logs, cursor, links, mints, inflight, owed, gone>>
  /\ UNCHANGED Access

Select ==
  /\ ~following
  /\ following' = TRUE
  /\ epoch' = [s \in Scopes |-> epoch[s] + 1]
  /\ scanning' = [s \in Scopes |-> TRUE]
  /\ UNCHANGED <<upstream, local, logs, cursor, links, mints, inflight, owed, gone, bumps>>
  /\ UNCHANGED Access

\* The provider revokes the caller's access to scope s, or grants it again.
Revoke ==
  \E s \in Scopes:
    /\ ~revoked[s] /\ bumps < MaxBumps
    /\ revoked' = [revoked EXCEPT ![s] = TRUE]
    /\ bumps' = bumps + 1
    /\ UNCHANGED <<upstream, local, logs, cursor, epoch, links, mints, inflight, following,
                   scanning, owed, gone, fenced, lost>>

Regrant ==
  \E s \in Scopes:
    /\ revoked[s]
    /\ revoked' = [revoked EXCEPT ![s] = FALSE]
    /\ UNCHANGED <<upstream, local, logs, cursor, epoch, links, mints, inflight, following,
                   scanning, owed, gone, bumps, fenced, lost>>

\* Opening a revoked scope (before a list or a sync) fences it: every mirror
\* in it is withdrawn, keeping its issue, and the scope will be scanned in
\* full once access returns.
SeeRevoked ==
  \E s \in Scopes:
    /\ following /\ revoked[s] /\ ~fenced[s]
    /\ fenced' = [fenced EXCEPT ![s] = TRUE]
    /\ links' = [h \in Handles |->
                   IF links[h].shared /\ links[h].at = s
                     THEN [links[h] EXCEPT !.shared = FALSE] ELSE links[h]]
    /\ lost' = [h \in Handles |-> lost[h] \/ (links[h].shared /\ links[h].at = s)]
    /\ epoch' = [epoch EXCEPT ![s] = @ + 1]
    /\ scanning' = [scanning EXCEPT ![s] = TRUE]
    /\ UNCHANGED <<upstream, local, logs, cursor, mints, inflight, following, owed, gone,
                   bumps, revoked>>

SeeGranted ==
  \E s \in Scopes:
    /\ fenced[s] /\ ~revoked[s]
    /\ fenced' = [fenced EXCEPT ![s] = FALSE]
    /\ UNCHANGED <<upstream, local, logs, cursor, epoch, links, mints, inflight, following,
                   scanning, owed, gone, bumps, revoked, lost>>

\* A restart loses the pages in flight and keeps every saved cursor. A lost
\* page is a page that never commits, which the model already allows: a
\* page may stay in flight while anything else happens, and commits only
\* if it is still current.

Next == Put \/ Remove \/ FetchChange \/ FetchScan \/ Commit \/ CursorExpired \/ Owed
        \/ Release \/ Select \/ Revoke \/ Regrant \/ SeeRevoked \/ SeeGranted

Spec == Init /\ [][Next]_vars

Symmetric == Permutations(Handles) \cup Permutations(Scopes)

Open == {h \in Handles: links[h].shared}

Shared(h) == IF upstream[h] # None /\ ~local[h] THEN upstream[h] ELSE None

TypeOK ==
  /\ bumps \in 0..MaxBumps
  /\ \A s \in Scopes: cursor[s] \in 0..MaxLog
  /\ \A h \in Handles: links[h].shared => links[h].known /\ links[h].at # None

CaughtUp ==
  /\ following /\ inflight = {}
  /\ \A s \in Scopes: ~scanning[s] /\ ~owed[s] /\ cursor[s] = Len(logs[s])
  /\ \A s \in Scopes: ~revoked[s] /\ ~fenced[s]

CaughtUpMatchesUpstream ==
  CaughtUp => \A h \in Handles: (IF links[h].shared THEN links[h].at ELSE None) = Shared(h)

CursorNeverAhead == \A s \in Scopes: cursor[s] <= Len(logs[s])

IdsAreStable == \A h \in Handles: mints[h] <= 1

KnownKeepsItsId == \A h \in Handles: links[h].known => mints[h] = 1

ActiveAddressesUnique ==
  \A h1, h2 \in Open: links[h1].at = links[h2].at => h1 = h2

\* A mirror closes only on evidence: the item was deleted or turned
\* local-only, or it is no longer where its mirror last showed it.
RemovalOnlyFromEvidence ==
  \A h \in Handles:
    (links[h].known /\ ~links[h].shared) => gone[h] \/ lost[h] \/ upstream[h] # links[h].at

\* Once the gateway knows a scope is revoked, no mirror in it stays open.
RevokedKeepsNothing ==
  \A h \in Handles: links[h].shared => ~fenced[links[h].at]

====
