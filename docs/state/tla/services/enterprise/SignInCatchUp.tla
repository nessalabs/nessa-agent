---- MODULE SignInCatchUp ------------------------------------------------------
\* Enterprise layer, E3: an organization's sign-in while the enterprise's
\* directory follower may be behind the provider. The enterprise owns the
\* binding and the person's standing, and the follower owns how far it has
\* applied the provider's truth. A new follower records, under its fence,
\* that it is catching up; the view carries that mark. The organization
\* owns the view it holds and the session it admits (IdentityLift owns who a
\* view lists and the principal it makes).
\*
\* One sign-in pair k, one window that signs in again after its session
\* ends, one organization that can lose its way to the authority (over the
\* network for a served enterprise; the store, for an enterprise of one).
\* The provider removes k or adds k back. Who a view lists is IdentityLift's;
\* here the view lists k once bound.
EXTENDS Integers, TLC

NewIds == {"n1"}
None == "none"
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/sign-in-catch-up.mjs).
RefreshBeforeAdmit == TRUE  \* FALSE: a pair the view lists is admitted from that view without learning the current revision, even when the authority is reachable
CatchUpBeforeAdmit == TRUE  \* FALSE: a window that reached the authority is admitted while the view says the follower is catching up
HeldViewInOutage == TRUE    \* FALSE: during an outage the held view must also say the follower has caught up
BindGuard == TRUE           \* FALSE: the enterprise answers a bind while its follower is catching up

VARIABLES
  reach,    \* the organization reaches the authority             owner: the network
  listed,   \* the provider lists k                              owner: the provider
  erev,     \* enterprise revision                               owner: the enterprise
  bound,    \* person bound to k, or None                        owner: the enterprise
  plisted,  \* the provider lists k, as last followed            owner: the enterprise (follower)
  caught,   \* the follower has caught up since it took over     owner: the enterprise (follower)
  took,     \* the revision the current follower took over at    owner: the enterprise (follower)
  view,     \* [rev, bound, active, caught]: the view the org holds  owner: the org
  pend,     \* NoPend or [p, rev, start, reached]: a sign-in in progress   owner: the window
  session,  \* the window holds a session                        owner: the org
  gone,     \* ghost: the provider had removed k when the current follower took over,
            \* and that follower has not applied it yet
  badBind,  \* ghost: a bind made or answered k's person while gone held
  behind    \* ghost: a reachable sign-in begun after the current follower took
            \* over was admitted before the follower applied a removal that existed then

vars == <<reach, listed, erev, bound, plisted, caught, took, view, pend, session,
          gone, badBind, behind>>

NoView == [rev |-> 0, bound |-> None, active |-> FALSE, caught |-> TRUE]
NoPend == [p |-> None, rev |-> -1, start |-> -1, reached |-> FALSE]

Init ==
  /\ reach = TRUE /\ listed = TRUE
  /\ erev = 0 /\ bound = None /\ plisted = TRUE /\ caught = TRUE /\ took = 0
  /\ view = NoView /\ pend = NoPend /\ session = FALSE
  /\ gone = FALSE /\ badBind = FALSE /\ behind = FALSE

Ent == <<erev, bound, plisted, caught, took>>
Current == [rev |-> erev, bound |-> bound, active |-> plisted, caught |-> caught]

\* ---- the provider, the network and the enterprise ----

Provider ==
  /\ listed' = ~listed
  /\ UNCHANGED <<reach, view, pend, session, gone, badBind, behind>> /\ UNCHANGED Ent

Network ==
  /\ reach' = ~reach
  /\ UNCHANGED <<listed, view, pend, session, gone, badBind, behind>> /\ UNCHANGED Ent

\* The follower applies the provider's truth for k in one write, as the
\* next revision, and records that it has caught up.
Follow ==
  /\ erev < MaxRev
  /\ plisted # listed \/ ~caught
  /\ erev' = erev + 1 /\ plisted' = listed /\ caught' = TRUE /\ gone' = FALSE
  /\ UNCHANGED <<reach, listed, bound, took, view, pend, session, badBind, behind>>

\* A new follower takes over, perhaps while the provider has a removal the
\* old one did not apply, and records under its fence that it is catching
\* up (it cannot know yet whether it is behind).
Takeover ==
  /\ erev < MaxRev /\ caught
  /\ erev' = erev + 1 /\ caught' = FALSE /\ took' = erev + 1
  /\ gone' = (~listed /\ plisted)
  /\ UNCHANGED <<reach, listed, bound, plisted, view, pend, session, badBind, behind>>

\* ---- the org ----

\* A window signs in. When the view lists the pair, the org refreshes to
\* learn the current revision if it can reach the authority, and otherwise
\* admits from the view it holds (contracts rule 6). Otherwise it asks the
\* enterprise to bind the pair, which needs the authority and is answered
\* only while the follower is caught up.
SignIn ==
  /\ pend = NoPend /\ ~session
  /\ IF view.bound # None THEN
       /\ pend' = [p |-> view.bound, start |-> erev, reached |-> reach,
                   rev |-> IF RefreshBeforeAdmit /\ reach THEN erev ELSE view.rev]
       /\ UNCHANGED <<Ent, badBind>>
     ELSE
       /\ reach
       /\ BindGuard => caught
       /\ badBind' = (badBind \/ gone)
       /\ IF bound = None THEN
            /\ erev < MaxRev
            /\ bound' = CHOOSE n \in NewIds : TRUE
            /\ erev' = erev + 1
            /\ pend' = [p |-> bound', rev |-> erev + 1, start |-> erev + 1, reached |-> TRUE]
            /\ UNCHANGED <<plisted, caught, took>>
          ELSE
            /\ pend' = [p |-> bound, rev |-> erev, start |-> erev, reached |-> TRUE]
            /\ UNCHANGED Ent
  /\ UNCHANGED <<reach, listed, view, session, gone, behind>>

Apply ==
  /\ reach /\ erev > view.rev
  /\ view' = Current
  /\ UNCHANGED <<reach, listed, pend, session, gone, badBind, behind>> /\ UNCHANGED Ent

\* The org admits the window from a view at least the revision it learned,
\* listing the person Active. A sign-in that reached the authority also
\* needs the view to say the follower has caught up; during an outage the
\* held view is enough, whatever its mark (contracts rule 6).
Admit ==
  /\ pend # NoPend
  /\ view.rev >= pend.rev /\ view.bound = pend.p /\ view.active
  /\ IF pend.reached THEN CatchUpBeforeAdmit => view.caught
     ELSE ~HeldViewInOutage => view.caught
  /\ pend' = NoPend /\ session' = TRUE
  /\ behind' = (behind \/ (pend.reached /\ ~caught /\ pend.start >= took /\ ~listed /\ plisted))
  /\ UNCHANGED <<reach, listed, view, gone, badBind>> /\ UNCHANGED Ent

\* The session ends: the sweep, sign-out or a restart; a sign-in in
\* progress may be dropped the same way.
End ==
  /\ session \/ pend # NoPend
  /\ session' = FALSE /\ pend' = NoPend
  /\ UNCHANGED <<reach, listed, view, gone, badBind, behind>> /\ UNCHANGED Ent

\* ---- rules ----

\* No reachable sign-in begun after the current follower took over is
\* admitted while the provider removed k before that and the follower has
\* not applied it. Residuals, stated: a sign-in already under way at the
\* takeover is ordered before it, a sign-in while the authority cannot be
\* reached is admitted from the held view (contracts rules 5 and 6), and
\* before any takeover the follower's own polling lag is the feed's.
NoAdmitBehindProvider == ~behind

\* The enterprise never makes or answers k's person while the provider had
\* removed k when the current follower took over and that follower has not
\* applied it.
NoBindForGonePair == ~badBind

\* An outage never locks out a member the held view lists Active: a sign-in
\* that could not reach the authority can always be admitted from it.
NoOutageLockout ==
  (pend # NoPend /\ ~pend.reached /\ view.bound = pend.p /\ view.active
   /\ view.rev >= pend.rev) => ENABLED Admit

TypeOK ==
  /\ erev \in 0..MaxRev
  /\ bound \in NewIds \cup {None}
  /\ view.rev \in 0..erev
  /\ took \in 0..erev

Healthy == NoAdmitBehindProvider /\ NoBindForGonePair /\ NoOutageLockout

Next ==
  /\ Healthy
  /\ \/ Provider \/ Network \/ Follow \/ Takeover \/ SignIn \/ Apply \/ Admit \/ End

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoSession == ~session
NoTakeover == caught
NoOutageSignIn == ~(session /\ ~reach /\ ~caught)
NoAdmitAfterCatchUp == ~(session /\ took > 0 /\ caught /\ view.rev > took)

Witness == TRUE
=============================================================================
