---- MODULE HostedSignIn --------------------------------------------------------
\* Hosted sign-in on an org deployment (plan rev 4, contracts 3, 4, 10, 11).
\* One person, one identity provider (IdP), one product socket and the leader.
\* Leader changes, paused old leaders and catch-up are DirectoryFeed.tla's.
\*
\* Owners (one per fact):
\*   idp, changedAt, idpSession, revokedAt
\*              the identity provider. It decides whether the membership
\*              exists and its role, admin or member (contract 11), and whether
\*              the person's provider session is live. Nessa never writes these.
\*   events     the provider's directory feed: an ordered, replayable list of
\*              membership facts ("admin", "member", "removed"). Nessa reads it.
\*   reg, cursor, rv
\*              the registry store: the person's membership as Nessa sees it
\*              ("none" until first written), how many feed facts it applied,
\*              and its revision. EVERY registry write, the just-in-time
\*              create at sign-in and each feed fact alike, names the revision
\*              it read (CAS) and carries the writer's epoch (fence). One
\*              authority, two writers, one guard.
\*   fence      the registry store's own fence (contract 3).
\*   lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole
\*              the leader, for itself: its epoch, and what it read for the
\*              feed write and for a just-in-time create.
\*   tokens     identity tokens the provider issued: [iat, exp, role]. The
\*              client holds them; the gateway keeps none.
\*   sess, deadline, checked
\*              the product socket on the leader: open or not, the exclusive
\*              deadline from the last token it accepted, and whether its
\*              once-a-second re-check ran in the current second.
\*   Ghost: hi (the highest
\*   feed cursor the registry ever stored); acc (expiry of the token the socket
\*   accepted last).
\*
\* Time is in whole seconds. The socket re-checks at some moment in every
\* second (Tick needs `checked`), so a change written just after a re-check is
\* seen in the next second. The leader owes a feed read once a fact is
\* PollBound seconds old.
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
Procs == {"a"}   \* leader changes: DirectoryFeed.tla
Roles == {"admin", "member"}

\* Design choices. Each is a definition so a negative control is one edit
\* (scripts/state-docs/probes/hosted-sign-in.mjs).
JitOnlyWhenUnknown == TRUE   \* a token creates a membership only when none is recorded
TokenSetsRole == FALSE       \* a token never changes a known membership's role
AtomicCursor == TRUE         \* the fact and the cursor land in one write
FenceCheck == TRUE           \* the registry refuses a write below its fence
RevisionCas == TRUE          \* every registry write names the revision it read
Recheck == TRUE              \* the socket re-checks the registry every second
RefreshFromToken == TRUE     \* refresh takes its deadline from the new token

VARIABLES scenario, now, idp, changedAt, idpSession, revokedAt, events,
          reg, cursor, rv, fence,
          lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole,
          tokens, sess, deadline, checked, hi, acc

vars == <<scenario, now, idp, changedAt, idpSession, revokedAt, events,
          reg, cursor, rv, fence,
          lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole,
          tokens, sess, deadline, checked, hi, acc>>

idpVars == <<idp, changedAt, idpSession, revokedAt, events>>
regVars == <<reg, cursor, rv, fence, hi>>
procVars == <<lead, ready, epoch, pcur, prv, pfact, unapplied, jrv, jrole>>
sockVars == <<sess, deadline, checked, acc>>

\* Control knobs that read state, so they follow VARIABLES.
Witness == TRUE              \* replaced by a reachability claim in controls
ControlScope == TRUE         \* narrows a control's state space

\* Bounds per scenario, so the two stay small together: "feed" makes one
\* change at the provider and races it with a first sign-in, "token" signs
\* out at the provider with refreshes.
TimeCap == MaxTime
EventCap == IF scenario = "feed" THEN MaxEvents ELSE 0
TokenCap == IF scenario = "token" THEN MaxTokens ELSE 1

Active(r) == r \in Roles

TypeOK ==
  /\ now \in 0..MaxTime
  /\ idp \in Roles \cup {"removed"}
  /\ reg \in Roles \cup {"none", "removed"}
  /\ cursor \in 0..MaxEvents
  /\ sess \in {"closed", "open"}
  /\ lead \in Procs \cup {"none"}

Init ==
  /\ scenario \in Scenarios
  /\ now = 0
  /\ idp = "admin" /\ changedAt = 0
  /\ idpSession = "live" /\ revokedAt = 0
  /\ events = << >>
  /\ reg = "none" /\ cursor = 0 /\ rv = 0 /\ fence = 1
  /\ lead = "a" /\ ready = TRUE
  /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ pcur = [p \in Procs |-> 0] /\ prv = [p \in Procs |-> 0]
  /\ pfact = [p \in Procs |-> "none"] /\ unapplied = "none"
  /\ jrv = [p \in Procs |-> 0] /\ jrole = [p \in Procs |-> "none"]
  /\ tokens = {} /\ sess = "closed" /\ deadline = 0 /\ checked = FALSE
  /\ hi = 0 /\ acc = 0

Live(t) == now < t.exp

\* ---- The identity provider ---------------------------------------------------
Change(r) ==
  /\ r # idp /\ Len(events) < EventCap
  /\ idp' = r /\ changedAt' = now
  /\ events' = Append(events, r)
  /\ UNCHANGED <<scenario, now, idpSession, revokedAt, regVars, procVars, tokens,
                 sockVars>>

\* An admin signs the person out at the provider. No feed fact follows.
Revoke ==
  /\ scenario = "token" /\ idpSession = "live"
  /\ idpSession' = "revoked" /\ revokedAt' = now
  /\ UNCHANGED <<scenario, now, idp, changedAt, events, regVars, procVars, tokens,
                 sockVars>>

\* An org-scoped token, only to a member with a live provider session.
Issue ==
  /\ Active(idp) /\ idpSession = "live"
  /\ Cardinality(tokens) < TokenCap
  /\ tokens' = tokens \cup {[iat |-> now, exp |-> now + TTL, role |-> idp]}
  /\ UNCHANGED <<scenario, now, idpVars, regVars, procVars, sockVars>>

\* ---- Registry writes: one guard for both writers ----------------------------
Accepts(p, read) ==
  /\ FenceCheck => epoch[p] >= fence
  /\ RevisionCas => rv = read

Bump == rv' = rv + 1

\* ---- Sign-in and refresh -----------------------------------------------------
\* The verifier checked issuer, signature, audience, organization and expiry.
\* A known active membership admits the socket at once; an unknown one is
\* created from the token in a separate, guarded registry write first.
SignIn(t) ==
  /\ lead # "none" /\ ready /\ sess = "closed" /\ t \in tokens /\ Live(t)
  /\ \/ Active(reg)
     \/ (~JitOnlyWhenUnknown /\ reg = "removed")
  /\ sess' = "open" /\ deadline' = t.exp /\ acc' = t.exp /\ checked' = FALSE
  /\ IF TokenSetsRole \/ reg = "removed"
       THEN /\ reg' = t.role /\ Bump
       ELSE UNCHANGED <<reg, rv>>
  /\ UNCHANGED <<scenario, now, idpVars, cursor, fence, hi, procVars, tokens>>

\* Just in time: read "none" and remember the revision read.
JitRead(t) ==
  /\ lead # "none" /\ ready /\ sess = "closed" /\ t \in tokens /\ Live(t)
  /\ reg = "none" /\ jrole[lead] = "none"
  /\ jrv' = [jrv EXCEPT ![lead] = rv] /\ jrole' = [jrole EXCEPT ![lead] = t.role]
  /\ UNCHANGED <<scenario, now, idpVars, regVars, lead, ready, epoch, pcur, prv, pfact,
                 unapplied, tokens, sockVars>>

\* ... then write the membership. Refused when another write landed between.
\* The client's sign-in then reads again; this step opens no socket.
JitWrite(p) ==
  /\ jrole[p] # "none"
  /\ IF Accepts(p, jrv[p])
       THEN /\ reg' = jrole[p] /\ Bump
       ELSE UNCHANGED <<reg, rv>>
  /\ jrole' = [jrole EXCEPT ![p] = "none"]
  /\ UNCHANGED <<scenario, now, idpVars, cursor, fence, hi, lead, ready, epoch, pcur, prv,
                 pfact, unapplied, jrv, tokens, sockVars>>

Refresh(t) ==
  /\ sess = "open" /\ t \in tokens /\ Live(t) /\ Active(reg)
  /\ deadline' = IF RefreshFromToken THEN t.exp ELSE now + TTL
  /\ acc' = t.exp
  /\ UNCHANGED <<scenario, now, idpVars, regVars, procVars, tokens, sess, checked>>

\* The re-check reads the registry once in each second.
RecheckNow ==
  /\ Recheck /\ sess = "open" /\ ~checked
  /\ checked' = TRUE
  /\ sess' = IF Active(reg) THEN "open" ELSE "closed"
  /\ UNCHANGED <<scenario, now, idpVars, regVars, procVars, tokens, deadline, acc>>

CanExpire == sess = "open" /\ now >= deadline
ExpireClose ==
  /\ CanExpire
  /\ sess' = "closed"
  /\ UNCHANGED <<scenario, now, idpVars, regVars, procVars, tokens, deadline, checked,
                 acc>>

\* ---- The directory feed ------------------------------------------------------
ReadFeed(p) ==
  /\ epoch[p] > 0 /\ pfact[p] = "none"
  /\ cursor < Len(events)
  /\ pcur' = [pcur EXCEPT ![p] = cursor] /\ prv' = [prv EXCEPT ![p] = rv]
  /\ pfact' = [pfact EXCEPT ![p] = events[cursor + 1]]
  /\ UNCHANGED <<scenario, now, idpVars, regVars, lead, ready, epoch, unapplied, jrv,
                 jrole, tokens, sockVars>>

WriteFeed(p) ==
  /\ pfact[p] # "none"
  /\ IF Accepts(p, prv[p])
       THEN IF AtomicCursor
              THEN /\ reg' = pfact[p] /\ cursor' = pcur[p] + 1 /\ Bump
                   /\ unapplied' = unapplied
              ELSE \* the cursor is saved first; the fact follows in another step
                   /\ cursor' = pcur[p] + 1 /\ Bump
                   /\ unapplied' = pfact[p] /\ reg' = reg
       ELSE UNCHANGED <<reg, cursor, rv, unapplied>>
  /\ pfact' = [pfact EXCEPT ![p] = "none"]
  /\ hi' = IF cursor' > hi THEN cursor' ELSE hi
  /\ UNCHANGED <<scenario, now, idpVars, fence, lead, ready, epoch, pcur, prv, jrv,
                 jrole, tokens, sockVars>>

\* Only with AtomicCursor = FALSE: the second half of the write, by the leader.
FinishWrite ==
  /\ unapplied # "none" /\ lead # "none"
  /\ reg' = unapplied /\ unapplied' = "none" /\ Bump
  /\ UNCHANGED <<scenario, now, idpVars, cursor, fence, hi, lead, ready, epoch, pcur, prv,
                 pfact, jrv, jrole, tokens, sockVars>>

\* ---- Time --------------------------------------------------------------------
FeedOwed == lead # "none" /\ cursor < Len(events) /\ now >= changedAt + PollBound

Tick ==
  /\ now < TimeCap
  /\ (sess = "open" /\ Recheck) => checked
  /\ ~CanExpire /\ ~FeedOwed /\ unapplied = "none"
  /\ now' = now + 1 /\ checked' = FALSE
  /\ UNCHANGED <<scenario, idpVars, regVars, procVars, tokens, sess, deadline, acc>>

Next ==
  \/ \E r \in Roles \cup {"removed"} : Change(r)
  \/ Revoke \/ Issue
  \/ \E t \in tokens : SignIn(t) \/ JitRead(t) \/ Refresh(t)
  \/ RecheckNow \/ ExpireClose
  \/ \E p \in Procs : ReadFeed(p) \/ WriteFeed(p) \/ JitWrite(p)
  \/ FinishWrite
  \/ Tick

Spec == Init /\ [][Next]_vars

\* ---- Rules (each reads provider truth, the registry or the socket) ----------
\* Event path: once the provider removed the person, the socket closes within
\* the poll bound plus the next whole second's re-check.
EventPathBound ==
  (sess = "open" /\ idp = "removed") => now <= changedAt + PollBound + 1

\* Admin power follows the provider within the same bound.
AdminPathBound ==
  (sess = "open" /\ reg = "admin" /\ idp # "admin") => now <= changedAt + PollBound + 1

\* Token path: an admin sign-out produces no fact; the socket closes by the
\* last token's expiry, at most TTL after the sign-out.
TokenPathBound ==
  (sess = "open" /\ idpSession = "revoked") => now <= revokedAt + TTL

\* The socket's deadline is the expiry of the token it accepted last.
DeadlineFromToken == sess = "open" => deadline = acc

\* After the registry applied a fact it holds exactly that fact until the next
\* one: no token creates, revives or re-roles a membership the feed wrote.
RegistryFollowsFeed ==
  (cursor > 0 /\ unapplied = "none") => reg = events[cursor]

\* The registry never goes back to an older feed position: a paused old
\* leader's late write of a fact it read before the leader change is refused.
CursorNeverRegresses == cursor >= hi

Constraint == ControlScope
================================================================================
