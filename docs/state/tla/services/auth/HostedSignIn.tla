---- MODULE HostedSignIn --------------------------------------------------------
\* Hosted sign-in on an org deployment (plan rev 4, contracts 3, 4, 10, 11).
\* One person, one identity provider (IdP), one product socket and the leader.
\* Leader changes, paused old leaders and catch-up are DirectoryFeed.tla's.
\*
\* Owners (one per fact):
\*   idp, changedAt, idpSession, revokedAtSeconds
\*              the identity provider. It decides whether the membership
\*              exists and its role, admin or member (contract 11), and whether
\*              the person's provider session is live. Nessa never writes these.
\*   events     the provider's directory feed: an ordered, replayable list of
\*              membership facts ("admin", "member", "removed"). Nessa reads it.
\*   reg, cursor
\*              the registry store: the person's membership as Nessa sees it
\*              ("none" until first written) and how many feed facts it applied.
\*              Two writers, each conditional on what it read: the just-in-time
\*              create lands only while nothing is recorded for the person; a
\*              feed write only while the cursor is the one it read. Neither
\*              names an org-wide revision, so other people's sign-ins never
\*              refuse a feed write.
\*   pcur, pfact, unapplied, jrole
\*              the leader, for itself: what it read for the feed write and for
\*              a just-in-time create.
\*   tokens     identity tokens the provider issued: [iat, exp, role]. The
\*              client holds them; the gateway keeps none.
\*   sess, deadline, checked
\*              the product socket on the leader: open or not, the exclusive
\*              deadline from the last token it accepted, and whether its
\*              once-a-second re-check ran in the current second.
\*
\* Time is in whole seconds. The socket re-checks at some moment in every
\* second (Tick needs `checked`), so a change written just after a re-check is
\* seen in the next second. The leader owes a feed read once a fact is
\* PollBound seconds old: that is the poll schedule, assumed here and measured
\* by the stress step revocationDelay.mjs.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS
  MaxTime,     \* bound on the clock
  TTL,         \* identity-token lifetime in the token scenario
  PollBound,   \* the leader reads the feed at most this many seconds apart
  MaxTokens,   \* bound on tokens issued
  MaxEvents,   \* bound on membership changes at the provider
  Scenarios    \* the scenarios this config checks, one chosen at Init

Roles == {"admin", "member"}

\* Design choices. Each is a definition so a negative control is one edit
\* (scripts/state-docs/probes/hosted-sign-in.mjs).
JitOnlyWhenUnknown == TRUE   \* a token creates a membership only when none is recorded
TokenSetsRole == FALSE       \* a token never changes a known membership's role
AtomicCursor == TRUE         \* the fact and the cursor land in one write
WriteIfUnchanged == TRUE     \* each registry write lands only if what it read still holds
Recheck == TRUE              \* the socket re-checks the registry every second
RefreshFromToken == TRUE     \* refresh takes its deadline from the new token

VARIABLES scenario, now, idp, changedAt, idpSession, revokedAtSeconds, events,
          reg, cursor, pcur, pfact, unapplied, jrole,
          tokens, sess, deadline, checked

vars == <<scenario, now, idp, changedAt, idpSession, revokedAtSeconds, events,
          reg, cursor, pcur, pfact, unapplied, jrole,
          tokens, sess, deadline, checked>>

idpVars == <<idp, changedAt, idpSession, revokedAtSeconds, events>>
regVars == <<reg, cursor>>
leadVars == <<pcur, pfact, unapplied, jrole>>
sockVars == <<sess, deadline, checked>>

\* Control knobs that read state, so they follow VARIABLES.
Witness == TRUE              \* replaced by a reachability claim in controls
ControlScope == TRUE         \* narrows a control's state space

\* Bounds per scenario, so the two stay small together: "feed" makes one
\* change at the provider and races it with a first sign-in, "token" signs
\* out at the provider with refreshes. In "feed" tokens live longer than the
\* event path, so only the re-check can meet the event bound.
EventCap == IF scenario = "feed" THEN MaxEvents ELSE 0
TokenCap == IF scenario = "token" THEN MaxTokens ELSE 1
Lifetime == IF scenario = "feed" THEN TTL + PollBound ELSE TTL

Active(r) == r \in Roles

TypeOK ==
  /\ now \in 0..MaxTime
  /\ idp \in Roles \cup {"removed"}
  /\ reg \in Roles \cup {"none", "removed"}
  /\ cursor \in 0..MaxEvents
  /\ sess \in {"closed", "open"}

Init ==
  /\ scenario \in Scenarios
  /\ now = 0
  /\ idp = "admin" /\ changedAt = 0
  /\ idpSession = "live" /\ revokedAtSeconds = 0
  /\ events = << >>
  /\ reg = "none" /\ cursor = 0
  /\ pcur = 0 /\ pfact = "none" /\ unapplied = "none" /\ jrole = "none"
  /\ tokens = {} /\ sess = "closed" /\ deadline = 0 /\ checked = FALSE

Live(t) == now < t.exp

\* ---- The identity provider ---------------------------------------------------
Change(r) ==
  /\ r # idp /\ Len(events) < EventCap
  /\ idp' = r /\ changedAt' = now
  /\ events' = Append(events, r)
  /\ UNCHANGED <<scenario, now, idpSession, revokedAtSeconds, regVars, leadVars, tokens,
                 sockVars>>

\* An admin signs the person out at the provider. No feed fact follows.
Revoke ==
  /\ scenario = "token" /\ idpSession = "live"
  /\ idpSession' = "revoked" /\ revokedAtSeconds' = now
  /\ UNCHANGED <<scenario, now, idp, changedAt, events, regVars, leadVars, tokens,
                 sockVars>>

\* An org-scoped token, only to a member with a live provider session.
Issue ==
  /\ Active(idp) /\ idpSession = "live"
  /\ Cardinality(tokens) < TokenCap
  /\ tokens' = tokens \cup {[iat |-> now, exp |-> now + Lifetime, role |-> idp]}
  /\ UNCHANGED <<scenario, now, idpVars, regVars, leadVars, sockVars>>

\* ---- Sign-in and refresh -----------------------------------------------------
\* The verifier checked issuer, signature, audience, organization and expiry.
\* A known active membership admits the socket at once; an unknown one is
\* created from the token in a separate, conditional registry write first.
SignIn(t) ==
  /\ sess = "closed" /\ t \in tokens /\ Live(t)
  /\ \/ Active(reg)
     \/ (~JitOnlyWhenUnknown /\ reg = "removed")
  /\ sess' = "open" /\ deadline' = t.exp /\ checked' = FALSE
  /\ reg' = IF TokenSetsRole \/ reg = "removed" THEN t.role ELSE reg
  /\ UNCHANGED <<scenario, now, idpVars, cursor, leadVars, tokens>>

\* Just in time: read "none" ...
JitRead(t) ==
  /\ sess = "closed" /\ t \in tokens /\ Live(t)
  /\ reg = "none" /\ jrole = "none"
  /\ jrole' = t.role
  /\ UNCHANGED <<scenario, now, idpVars, regVars, pcur, pfact, unapplied, tokens,
                 sockVars>>

\* ... then create the membership, only if still nothing is recorded. The
\* client's sign-in then reads again; this step opens no socket.
JitWrite ==
  /\ jrole # "none"
  /\ reg' = IF ~WriteIfUnchanged \/ reg = "none" THEN jrole ELSE reg
  /\ jrole' = "none"
  /\ UNCHANGED <<scenario, now, idpVars, cursor, pcur, pfact, unapplied, tokens,
                 sockVars>>

Refresh(t) ==
  /\ sess = "open" /\ t \in tokens /\ Live(t) /\ Active(reg)
  /\ deadline' = IF RefreshFromToken THEN t.exp ELSE now + Lifetime
  /\ UNCHANGED <<scenario, now, idpVars, regVars, leadVars, tokens, sess, checked>>

\* The re-check reads the registry once in each second.
RecheckNow ==
  /\ Recheck /\ sess = "open" /\ ~checked
  /\ checked' = TRUE
  /\ sess' = IF Active(reg) THEN "open" ELSE "closed"
  /\ UNCHANGED <<scenario, now, idpVars, regVars, leadVars, tokens, deadline>>

CanExpire == sess = "open" /\ now >= deadline
ExpireClose ==
  /\ CanExpire
  /\ sess' = "closed"
  /\ UNCHANGED <<scenario, now, idpVars, regVars, leadVars, tokens, deadline, checked>>

\* ---- The directory feed ------------------------------------------------------
ReadFeed ==
  /\ pfact = "none" /\ cursor < Len(events)
  /\ pcur' = cursor /\ pfact' = events[cursor + 1]
  /\ UNCHANGED <<scenario, now, idpVars, regVars, unapplied, jrole, tokens, sockVars>>

WriteFeed ==
  /\ pfact # "none"
  /\ IF ~WriteIfUnchanged \/ cursor = pcur
       THEN IF AtomicCursor
              THEN /\ reg' = pfact /\ cursor' = pcur + 1
                   /\ unapplied' = unapplied
              ELSE \* the cursor is saved first; the fact follows in another step
                   /\ cursor' = pcur + 1
                   /\ unapplied' = pfact /\ reg' = reg
       ELSE UNCHANGED <<reg, cursor, unapplied>>
  /\ pfact' = "none"
  /\ UNCHANGED <<scenario, now, idpVars, pcur, jrole, tokens, sockVars>>

\* Only with AtomicCursor = FALSE: the second half of the write.
FinishWrite ==
  /\ unapplied # "none"
  /\ reg' = unapplied /\ unapplied' = "none"
  /\ UNCHANGED <<scenario, now, idpVars, cursor, pcur, pfact, jrole, tokens, sockVars>>

\* ---- Time --------------------------------------------------------------------
FeedOwed == cursor < Len(events) /\ now >= changedAt + PollBound

Tick ==
  /\ now < MaxTime
  /\ (sess = "open" /\ Recheck) => checked
  /\ ~CanExpire /\ ~FeedOwed /\ unapplied = "none"
  /\ now' = now + 1 /\ checked' = FALSE
  /\ UNCHANGED <<scenario, idpVars, regVars, leadVars, tokens, sess, deadline>>

Next ==
  \/ \E r \in Roles \cup {"removed"} : Change(r)
  \/ Revoke \/ Issue
  \/ \E t \in tokens : SignIn(t) \/ JitRead(t) \/ Refresh(t)
  \/ RecheckNow \/ ExpireClose
  \/ ReadFeed \/ WriteFeed \/ JitWrite \/ FinishWrite
  \/ Tick

Spec == Init /\ [][Next]_vars

\* ---- Rules (each reads provider truth, the registry or the socket) ----------
\* Event path: once the provider removed the person, the socket closes within
\* the poll bound plus the next whole second's re-check.
EventPathBound ==
  (sess = "open" /\ idp = "removed") => now <= changedAt + PollBound + 1

\* Token path: an admin sign-out produces no fact; the socket closes by the
\* last token's expiry, at most one lifetime after the sign-out.
TokenPathBound ==
  (sess = "open" /\ idpSession = "revoked") => now <= revokedAtSeconds + TTL

\* After the registry applied a fact it holds exactly that fact until the next
\* one: no token creates, revives or re-roles a membership the feed wrote.
RegistryFollowsFeed ==
  (cursor > 0 /\ unapplied = "none") => reg = events[cursor]

Constraint == ControlScope
================================================================================
