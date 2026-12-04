---- MODULE HostedSignIn --------------------------------------------------------
\* Hosted sign-in on an org deployment (plan rev 4, contracts 10 and 11).
\* One person, one identity provider (IdP), one product socket, and two gateway
\* processes that take turns leading the deployment.
\*
\* Owners (one per fact):
\*   idp, removedAt, idpSession, revokedAt
\*              the identity provider. It decides whether the membership
\*              exists (contract 11) and whether the person's provider session
\*              is still live. Nessa never writes these.
\*   events     the provider's directory feed: an ordered, replayable list of
\*              membership facts. Nessa reads it; a read may lag.
\*   reg, cursor
\*              the registry store: the person's membership as Nessa sees it,
\*              and how many feed facts it has applied. Both change in ONE
\*              fenced write (AtomicCursor), refused below the store's fence.
\*   fence      the registry store's own fence (contract 3).
\*   lead, epoch, pcur, pfact, unapplied
\*              each gateway process, for itself: the epoch it believes it
\*              holds, the cursor it read, the fact it is about to write.
\*   tokens     identity tokens the provider issued: [iat, exp]. The client
\*              holds them; the gateway keeps none.
\*   sess, deadline
\*              the product socket on the leader: open or not, and the
\*              exclusive deadline it took from the last token it accepted.
\*   Ghost: failed, whether a leader change happened (for the witness);
\*   hi, the highest cursor the registry ever stored.
\*
\* Time is in whole seconds (Tick). The socket re-checks the registry every
\* second (contract 10) and the leader polls the feed at most PollBound
\* seconds apart. Both are urgent: Tick waits while either is owed, so a
\* design that never re-checks shows up as a broken bound, not a deadlock.
\* A failover is instant here; in the product it adds the lease TTL to the
\* event path (the feed is read only by the leader).
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
  MaxTime,     \* bound on the clock
  TTL,         \* identity-token lifetime
  PollBound,   \* the leader reads the feed at most this many seconds apart
  MaxTokens,   \* bound on tokens issued
  MaxEvents,   \* bound on membership changes at the provider
  MaxEpoch,    \* bound on leader changes
  Scenarios    \* the scenarios this config checks, one chosen at Init

None == 0
Procs == {"a", "b"}

\* Design choices. Each is a definition so a negative control is one edit
\* (scripts/state-docs/probes/hosted-sign-in.mjs).
JitOnlyWhenUnknown == TRUE   \* a token creates a membership only when none is recorded
AtomicCursor == TRUE         \* the fact and the cursor land in one write
FenceCheck == TRUE           \* the registry refuses a write below its fence
CursorCas == TRUE            \* the write names the cursor it read
Recheck == TRUE              \* the socket re-checks the registry every second
RefreshFromToken == TRUE     \* refresh takes its deadline from the new token

VARIABLES scenario, hi, now, idp, removedAt, idpSession, revokedAt, events,
          reg, cursor, fence,
          lead, epoch, pcur, pfact, unapplied,
          tokens, sess, deadline, failed

vars == <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
          lead, epoch, pcur, pfact, unapplied, tokens, sess, deadline, failed>>

\* Control knobs that read state, so they follow VARIABLES.
Witness == TRUE              \* replaced by a reachability claim in controls
ControlScope == TRUE         \* narrows a control's state space

\* Bounds per scenario, so the three together stay small: "feed" removes
\* once with a slow clock, "token" signs out with refreshes, "failover"
\* changes leader during remove, add, remove with a short clock.
TimeCap == IF scenario = "failover" THEN 1 ELSE MaxTime
EventCap == CASE scenario = "feed" -> 1 [] scenario = "failover" -> MaxEvents [] OTHER -> 0
TokenCap == IF scenario = "failover" THEN 1 ELSE MaxTokens

Facts == {"add", "remove"}
Token == [iat : 0..MaxTime, exp : 0..(MaxTime + TTL)]

TypeOK ==
  /\ now \in 0..MaxTime
  /\ idp \in {"member", "removed"}
  /\ idpSession \in {"live", "revoked"}
  /\ reg \in {"none", "active", "removed"}
  /\ cursor \in 0..MaxEvents
  /\ sess \in {"closed", "open"}
  /\ lead \in Procs \cup {"none"}

Init ==
  /\ scenario \in Scenarios
  /\ hi = 0
  /\ now = 0
  /\ idp = "member" /\ removedAt = None
  /\ idpSession = "live" /\ revokedAt = None
  /\ events = << >>
  /\ reg = "none" /\ cursor = 0 /\ fence = 1
  /\ lead = "a" /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ pcur = [p \in Procs |-> None] /\ pfact = [p \in Procs |-> "none"]
  /\ unapplied = "none"
  /\ tokens = {} /\ sess = "closed" /\ deadline = 0
  /\ failed = FALSE

Live(t) == now < t.exp

\* ---- The identity provider ---------------------------------------------------
Remove ==
  /\ scenario \in {"feed", "failover"}
  /\ idp = "member" /\ Len(events) < EventCap
  /\ idp' = "removed" /\ removedAt' = now
  /\ events' = Append(events, "remove")
  /\ UNCHANGED <<scenario, hi, now, idpSession, revokedAt, reg, cursor, fence, lead, epoch, pcur,
                 pfact, unapplied, tokens, sess, deadline, failed>>

Add ==
  /\ scenario = "failover"
  /\ idp = "removed" /\ Len(events) < EventCap
  /\ idp' = "member"
  /\ events' = Append(events, "add")
  /\ UNCHANGED <<scenario, hi, now, removedAt, idpSession, revokedAt, reg, cursor, fence, lead, epoch,
                 pcur, pfact, unapplied, tokens, sess, deadline, failed>>

\* An admin signs the person out at the provider. No feed fact follows.
Revoke ==
  /\ scenario = "token"
  /\ idpSession = "live"
  /\ idpSession' = "revoked" /\ revokedAt' = now
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, events, reg, cursor, fence, lead, epoch, pcur,
                 pfact, unapplied, tokens, sess, deadline, failed>>

\* The provider issues an org-scoped token only to a member with a live session.
Issue ==
  /\ idp = "member" /\ idpSession = "live"
  /\ Cardinality(tokens) < TokenCap
  /\ tokens' = tokens \cup {[iat |-> now, exp |-> now + TTL]}
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
                 lead, epoch, pcur, pfact, unapplied, sess, deadline, failed>>

\* ---- Sign-in and refresh on the leader --------------------------------------
\* The verifier checked issuer, audience, signature and expiry. The registry
\* decides the rest: a known membership must be active; an unknown one is
\* created from the token (just in time).
Admits == reg = "active" \/ (reg = "none") \/ (~JitOnlyWhenUnknown /\ reg = "removed")

SignIn(t) ==
  /\ lead # "none" /\ sess = "closed" /\ t \in tokens /\ Live(t)
  /\ Admits
  /\ reg' = "active"
  /\ sess' = "open" /\ deadline' = t.exp
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, cursor, fence,
                 lead, epoch, pcur, pfact, unapplied, tokens, failed>>

Refresh(t) ==
  /\ sess = "open" /\ t \in tokens
  /\ Live(t)
  /\ reg = "active"
  /\ deadline' = IF RefreshFromToken THEN t.exp ELSE now + TTL
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
                 lead, epoch, pcur, pfact, unapplied, tokens, sess, failed>>

\* The 1 s re-check reads the registry and closes the socket.
CanRecheck == Recheck /\ sess = "open" /\ reg # "active"
RecheckClose ==
  /\ CanRecheck
  /\ sess' = "closed"
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
                 lead, epoch, pcur, pfact, unapplied, tokens, deadline, failed>>

CanExpire == sess = "open" /\ now >= deadline
ExpireClose ==
  /\ CanExpire
  /\ sess' = "closed"
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
                 lead, epoch, pcur, pfact, unapplied, tokens, deadline, failed>>

\* ---- The directory feed, read by whoever believes it leads -----------------
Apply(f, r) == IF f = "remove" THEN "removed" ELSE "active"

ReadFeed(p) ==
  /\ epoch[p] > 0 /\ pfact[p] = "none"
  /\ cursor < Len(events)
  /\ pcur' = [pcur EXCEPT ![p] = cursor]
  /\ pfact' = [pfact EXCEPT ![p] = events[cursor + 1]]
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence,
                 lead, epoch, unapplied, tokens, sess, deadline, failed>>

StoreAccepts(p) ==
  /\ FenceCheck => epoch[p] >= fence
  /\ CursorCas => cursor = pcur[p]

WriteFeed(p) ==
  /\ pfact[p] # "none"
  /\ IF StoreAccepts(p)
       THEN IF AtomicCursor
              THEN /\ reg' = Apply(pfact[p], reg)
                   /\ cursor' = pcur[p] + 1
                   /\ unapplied' = unapplied
              ELSE \* the cursor is saved first; the fact follows in another step
                   /\ cursor' = pcur[p] + 1
                   /\ unapplied' = pfact[p]
                   /\ reg' = reg
       ELSE UNCHANGED <<scenario, hi, reg, cursor, unapplied>>
  /\ pfact' = [pfact EXCEPT ![p] = "none"]
  /\ hi' = IF cursor' > hi THEN cursor' ELSE hi
  /\ UNCHANGED <<scenario, now, idp, removedAt, idpSession, revokedAt, events, fence, lead, epoch,
                 pcur, tokens, sess, deadline, failed>>

\* Only with AtomicCursor = FALSE: the second half of the write, by the leader.
FinishWrite ==
  /\ unapplied # "none" /\ lead # "none"
  /\ reg' = Apply(unapplied, reg)
  /\ unapplied' = "none"
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, cursor, fence, lead,
                 epoch, pcur, pfact, tokens, sess, deadline, failed>>

\* The leader stops (crash or long pause). Its socket closes; a half-done
\* write is lost; the process may still hold a fact it read (a zombie).
\* Another process takes the lease at the next epoch and raises the fence.
Failover(q) ==
  /\ scenario = "failover"
  /\ lead # "none" /\ q # lead /\ fence < MaxEpoch
  /\ lead' = q
  /\ epoch' = [epoch EXCEPT ![q] = fence + 1]
  /\ fence' = fence + 1
  /\ sess' = "closed"
  /\ unapplied' = "none"
  /\ failed' = TRUE
  /\ UNCHANGED <<scenario, hi, now, idp, removedAt, idpSession, revokedAt, events, reg, cursor, pcur,
                 pfact, tokens, deadline>>

\* ---- Time ------------------------------------------------------------------
\* The leader owes a feed read once the oldest unread fact is PollBound old.
\* Fact i was appended no later than now; we track the age only coarsely:
\* any unread fact must be read before the clock passes removedAt + PollBound.
FeedOwed == cursor < Len(events) /\ idp = "removed" /\ now >= removedAt + PollBound

Tick ==
  /\ now < TimeCap
  /\ ~CanRecheck /\ ~CanExpire
  /\ ~(FeedOwed /\ lead # "none")
  /\ unapplied = "none"
  /\ now' = now + 1
  /\ UNCHANGED <<scenario, hi, idp, removedAt, idpSession, revokedAt, events, reg, cursor, fence, lead,
                 epoch, pcur, pfact, unapplied, tokens, sess, deadline, failed>>

Next ==
  \/ Remove \/ Add \/ Revoke \/ Issue
  \/ \E t \in tokens : SignIn(t) \/ Refresh(t)
  \/ RecheckClose \/ ExpireClose
  \/ \E p \in Procs : ReadFeed(p) \/ WriteFeed(p)
  \/ FinishWrite
  \/ \E q \in Procs : Failover(q)
  \/ Tick

Spec == Init /\ [][Next]_vars

\* ---- Rules (each reads provider truth or the socket, never a guard) --------
\* Event path: once the provider removed the membership, the socket closes
\* within the poll bound plus the 1 s re-check.
EventPathBound ==
  (sess = "open" /\ idp = "removed") => now <= removedAt + PollBound + 1

\* Token path: an admin sign-out produces no fact; the socket closes by the
\* last token's expiry, at most TTL after the sign-out.
TokenPathBound ==
  (sess = "open" /\ idpSession = "revoked") => now <= revokedAt + TTL

\* The socket never outlives every token the provider issued.
DeadlineFromToken ==
  sess = "open" => \E t \in tokens : deadline <= t.exp

\* Once the registry has applied a removal it stays removed until the feed
\* says the person was added again: no token brings a membership back.
RegistryFollowsFeed ==
  (cursor > 0 /\ events[cursor] = "remove" /\ unapplied = "none") => reg # "active"

\* The registry never goes back to an older feed position: a deposed leader's
\* late write of a fact it read before the leader change is refused.
CursorNeverRegresses == cursor >= hi

Constraint == ControlScope

================================================================================
