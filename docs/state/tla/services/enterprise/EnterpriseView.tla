---- MODULE EnterpriseView ------------------------------------------------------
\* Enterprise layer, E0: one organization's gateway and its signed copy of
\* enterprise facts, its view. The enterprise (the authority) publishes
\* revisions signed with its current key. Revision RemovedAt removes the
\* sibling organization; revision RotateAt comes with a statement, signed
\* with the old key, that rotates the enterprise key to New. The authority
\* signs its current revision again, with a newer issued-at, so a quiet
\* enterprise's view can always be made fresh. Deliveries reach the gateway in any order
\* and any number of times; a forger with its own key sends a view and a
\* rotation. The authority can go offline (it stops signing) so the held view
\* ages; past its maximum age the gateway ends its visitor sessions. The
\* gateway admits its own member and visitors from the sibling against the
\* view it holds.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Old, New, Forged, MaxRev, RemovedAt, RotateAt, MaxClock, MaxAge

\* Design choices; a negative control is one edit.
ApplyOnlyNewer == TRUE      \* FALSE: an older revision replaces the held one
CheckKey == TRUE            \* FALSE: a view is applied whatever key signed it
CheckRotationSigner == TRUE \* FALSE: a rotation is taken whatever key signed it
CheckFresh == TRUE          \* FALSE: a visitor is admitted on a view past its maximum age
OwnIgnoresAge == TRUE       \* FALSE: an own member is refused because the view is old
EndSessionsOnApply == TRUE  \* FALSE: a visitor session outlives the view that removed its org
AcceptRefresh == TRUE       \* FALSE: a newer signature of the held revision is dropped
EndVisitorsOnAge == TRUE    \* FALSE: a visitor session outlives the view's maximum age

Keys == {Old, New, Forged}
None == -1

VARIABLES
  clock,    \* 0..MaxClock                                   owner: time
  pubRev,   \* newest revision published                     owner: the enterprise
  sent,     \* [revision -> clock of its newest signature, None if never]
            \* an older signature of a revision is only ever dropped, so the
            \* newest one stands for all of them          owner: the network
  held,     \* [rev, at, gone] the view the gateway holds    owner: the gateway
  pinned,   \* the enterprise key the gateway trusts         owner: the gateway
  sessions, \* live sessions: "p" (own member), "sib" (visitor)  owner: the gateway
  peak,     \* ghost: highest revision the gateway ever held
  applied,  \* ghost: things gone in some view the gateway applied
  bad,      \* ghost: a view signed by a key outside the rotation chain was applied
  crossOld, \* ghost: a visitor was admitted while the view was past its age
  ownOld,   \* ghost: an own member was admitted while the view was past its age
  causes,   \* ghost: why the gateway refused its own member
  refused,  \* ghost: why the gateway dropped a delivery
  agedOut   \* ghost: a visitor session ended because the view grew old

vars == <<clock, pubRev, sent, held, pinned, sessions,
          peak, applied, bad, crossOld, ownOld, causes, refused, agedOut>>
Auth == <<clock, pubRev, sent>>

Gone(r) == IF r >= RemovedAt THEN {"sib"} ELSE {}
KeyOf(r) == IF r >= RotateAt THEN New ELSE Old
\* Keys the enterprise itself rotated to, each by a statement signed with the
\* key before it.
Chain == IF pubRev >= RotateAt THEN {Old, New} ELSE {Old}

ViewMsg(r, t, g, k) == [rev |-> r, at |-> t, gone |-> g, key |-> k]
RotMsg(o, n, k) == [old |-> o, new |-> n, key |-> k]

\* The forger's own key signs a view that brings everything back and is
\* dated as late as possible, and a rotation that pins its own key.
ForgedView == ViewMsg(MaxRev, MaxClock, {}, Forged)
ForgedRot == RotMsg(Old, Forged, Forged)

Views ==
  {ViewMsg(r, sent[r], Gone(r), KeyOf(r)) : r \in {x \in 0..MaxRev : sent[x] # None}}
    \cup {ForgedView}
Rots == (IF pubRev >= RotateAt THEN {RotMsg(Old, New, Old)} ELSE {}) \cup {ForgedRot}

Stale == clock - held.at > MaxAge

Init ==
  /\ clock = 0 /\ pubRev = 0
  /\ sent = [r \in 0..MaxRev |-> IF r = 0 THEN 0 ELSE None]
  /\ held = [rev |-> 0, at |-> 0, gone |-> {}]
  /\ pinned = Old
  /\ sessions = {}
  /\ peak = 0 /\ applied = {} /\ bad = FALSE
  /\ crossOld = FALSE /\ ownOld = FALSE /\ causes = {} /\ refused = {}
  /\ agedOut = FALSE

Gw == <<held, pinned, sessions, peak, applied, bad, crossOld, ownOld, causes, refused,
        agedOut>>

\* Time passes. When the held view passes its maximum age, the gateway ends
\* every visitor session in the same step.
Tick ==
  /\ clock < MaxClock
  /\ clock' = clock + 1
  /\ LET old == clock + 1 - held.at > MaxAge
         cut == EndVisitorsOnAge /\ old /\ "sib" \in sessions
     IN /\ sessions' = IF cut THEN sessions \ {"sib"} ELSE sessions
        /\ agedOut' = (agedOut \/ cut)
  /\ UNCHANGED <<pubRev, sent>>
  /\ UNCHANGED <<held, pinned, peak, applied, bad, crossOld, ownOld, causes, refused>>

\* The enterprise publishes the next revision. Revision RotateAt is signed
\* with New and goes out with the rotation statement.
Publish ==
  /\ pubRev < MaxRev /\ sent[pubRev] < clock
  /\ pubRev' = pubRev + 1
  /\ sent' = [sent EXCEPT ![pubRev + 1] = clock]
  /\ UNCHANGED clock /\ UNCHANGED Gw

\* The enterprise signs its current revision again. An authority that is
\* offline simply never takes this step (or Publish), so the view ages.
Refresh ==
  /\ sent[pubRev] < clock
  /\ sent' = [sent EXCEPT ![pubRev] = clock]
  /\ UNCHANGED <<clock, pubRev>> /\ UNCHANGED Gw

Refreshes(m) == m.rev = held.rev /\ m.at > held.at
Newer(m) == m.rev > held.rev \/ (AcceptRefresh /\ Refreshes(m))

\* The gateway applies view m when key k is pinned.
Applies(m, k) == (~CheckKey \/ m.key = k) /\ (~ApplyOnlyNewer \/ Newer(m))

\* A view is delivered. The gateway applies it only if the pinned key signed
\* it and it is newer than the held one. A later signature of the held
\* revision only makes the view fresh again.
DeliverView(m) ==
  /\ IF CheckKey /\ m.key # pinned THEN
       /\ refused' = refused \cup {"key"}
       /\ UNCHANGED <<held, sessions, peak, applied, bad>>
     ELSE IF ~Applies(m, pinned) THEN
       /\ refused' = refused \cup {"older"}
       /\ UNCHANGED <<held, sessions, peak, applied, bad>>
     ELSE
       /\ held' = [rev |-> m.rev, at |-> m.at, gone |-> m.gone]
       /\ sessions' = IF EndSessionsOnApply THEN sessions \ m.gone ELSE sessions
       /\ peak' = IF m.rev > peak THEN m.rev ELSE peak
       /\ applied' = applied \cup m.gone
       /\ bad' = (bad \/ m.key \notin Chain)
       /\ UNCHANGED refused
  /\ UNCHANGED Auth /\ UNCHANGED <<pinned, crossOld, ownOld, causes, agedOut>>

\* A rotation is delivered. The gateway takes it only if it names the pinned
\* key as the old one and the pinned key signed it.
DeliverRot(m) ==
  /\ m.old = pinned /\ m.new # pinned
  /\ IF CheckRotationSigner /\ m.key # pinned THEN
       /\ refused' = refused \cup {"rotation"}
       /\ UNCHANGED pinned
     ELSE
       /\ pinned' = m.new
       /\ UNCHANGED refused
  /\ UNCHANGED Auth
  /\ UNCHANGED <<held, sessions, peak, applied, bad, crossOld, ownOld, causes,
                 agedOut>>

\* The gateway decides whether its own member may start a session.
AdmitOwn ==
  /\ "p" \notin sessions
  /\ IF ~OwnIgnoresAge /\ Stale THEN
       /\ causes' = causes \cup {"age"}
       /\ UNCHANGED <<sessions, ownOld>>
     ELSE
       /\ sessions' = sessions \cup {"p"}
       /\ ownOld' = (ownOld \/ Stale)
       /\ UNCHANGED causes
  /\ UNCHANGED Auth
  /\ UNCHANGED <<held, pinned, peak, applied, bad, crossOld, refused, agedOut>>

\* The gateway decides whether a visitor from the sibling may start a session.
AdmitCross ==
  /\ "sib" \notin sessions
  /\ "sib" \notin held.gone
  /\ ~(CheckFresh /\ Stale)
  /\ sessions' = sessions \cup {"sib"}
  /\ crossOld' = (crossOld \/ Stale)
  /\ UNCHANGED Auth
  /\ UNCHANGED <<held, pinned, peak, applied, bad, ownOld, causes, refused,
                 agedOut>>

\* ---- rules ----

\* The revision the gateway holds never goes down.
ViewNeverGoesBack == held.rev = peak

\* Only a view signed by the pinned key, or by a key the enterprise rotated
\* to with a statement signed by the key pinned before, is ever applied.
OnlyPinnedKeyAccepted == ~bad /\ pinned \in Chain

\* No visitor is admitted while the held view is past its maximum age.
CrossOrgNeedsFreshView == ~crossOld

\* Past the maximum age no visitor session is live: the gateway ends them.
OldViewEndsVisitors == Stale => "sib" \notin sessions

\* The signature the authority makes now of its newest revision, and the
\* keys the gateway pins now or after taking the rotation sent with it.
SignNow == ViewMsg(pubRev, clock, Gone(pubRev), KeyOf(pubRev))
PinnableKeys ==
  {pinned} \cup {r.new : r \in {x \in Rots : x.old = pinned /\ x.key = pinned}}

\* Whenever the held view is past its maximum age, an online authority can
\* make it fresh: it can sign its newest revision now (or already has), and
\* the gateway applies that signature, at most after taking the rotation.
\* This holds while nothing changes, so a quiet enterprise stays fresh.
QuietEnterpriseStaysFresh ==
  Stale =>
    /\ ENABLED Refresh \/ sent[pubRev] = clock
    /\ \E k \in PinnableKeys : Applies(SignNow, k)
    /\ clock - SignNow.at <= MaxAge

\* Age alone never refuses an own member.
OwnMembersNotCutByAge == "age" \notin causes

\* Once the gateway applied a view in which something is gone, it holds it
\* gone and serves no session for it again.
RemovalAppliedSticks == applied \subseteq held.gone /\ sessions \cap applied = {}

TypeOK ==
  /\ clock \in 0..MaxClock /\ pubRev \in 0..MaxRev
  /\ \A r \in 0..MaxRev : sent[r] \in {None} \cup 0..MaxClock
  /\ held.rev \in 0..MaxRev /\ held.at \in 0..MaxClock /\ held.gone \subseteq {"sib"}
  /\ pinned \in Keys /\ sessions \subseteq {"p", "sib"} /\ applied \subseteq {"sib"}
  /\ causes \subseteq {"age"} /\ refused \subseteq {"key", "older", "rotation"}
  /\ agedOut \in BOOLEAN

\* A broken model stops growing.
Healthy ==
  /\ ViewNeverGoesBack /\ OnlyPinnedKeyAccepted /\ CrossOrgNeedsFreshView
  /\ OwnMembersNotCutByAge /\ RemovalAppliedSticks /\ OldViewEndsVisitors
  /\ QuietEnterpriseStaysFresh

Next ==
  /\ Healthy
  /\ \/ Tick \/ Publish \/ Refresh
     \/ \E m \in Views : DeliverView(m)
     \/ \E m \in Rots : DeliverRot(m)
     \/ AdmitOwn \/ AdmitCross

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoRotationApplied == pinned = Old
NoNewKeyView == ~(pinned = New /\ held.rev >= RotateAt)
NoRemovalApplied == applied = {}
NoStaleView == ~Stale
NoRefreshApplied == ~(held.rev = 0 /\ held.at > 0)
NoForgeryRefused == "key" \notin refused
NoReplayDropped == "older" \notin refused
NoForgedRotationRefused == "rotation" \notin refused
NoOwnWhileStale == ~ownOld
NoVisitorAgedOut == ~agedOut
NoStaleBeforeRotation == ~(Stale /\ pinned = Old /\ pubRev >= RotateAt)

Witness == TRUE
=============================================================================
