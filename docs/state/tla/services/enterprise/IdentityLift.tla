---- MODULE IdentityLift -------------------------------------------------------
\* Enterprise layer, E3: an organization's sign-in once the enterprise owns
\* people. The enterprise owns the binding from a sign-in pair to a person
\* and the person's record (who writes which of its fields is PersonFacts').
\* The organization's registry owns its membership row, whose principal is
\* the person id, and the session it admits. It reads people only from the
\* signed view it holds, which it keeps across a restart, and it keeps no
\* binding and no standing of its own.
\*
\* One sign-in pair k, one window that signs in again after its session
\* ends, one organization that can restart. The provider removes k or adds
\* k back. The enterprise's directory follower applies the provider's
\* truth; a new follower records that it is catching up, and the
\* enterprise binds no one until it has. An enterprise admin can remove
\* k's person, finally. Two organizations binding k at once is
\* PersonLifecycle's.
EXTENDS Integers, TLC

NewIds == {"n1", "n2"}
None == "none"
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/identity-lift.mjs).
PrincipalFromPerson == TRUE \* FALSE: the org makes the principal from the sign-in pair (a hash), not the person id
RefreshBeforeAdmit == TRUE  \* FALSE: a pair the view lists is admitted from that view, without learning the current revision
ListedInView == TRUE        \* FALSE: a window is admitted from a view that does not list its person
CheckEachRequest == TRUE    \* FALSE: a request is served on the session alone, without the view's standing
CatchUpBeforeAdmit == TRUE  \* FALSE: a window is admitted while the view says the follower is catching up
PersistView == TRUE         \* FALSE: a restarted org holds no view and admits a member it already has

VARIABLES
  listed,   \* the provider lists k                              owner: the provider
  erev,     \* enterprise revision                               owner: the enterprise
  bound,    \* person bound to k, or None                        owner: the enterprise
  plisted,  \* the provider lists k, as last followed            owner: the enterprise (follower)
  removed,  \* an enterprise admin removed k's person            owner: the enterprise (admins)
  caught,   \* the follower has caught up since it took over     owner: the enterprise (follower)
  took,     \* the revision the current follower took over at    owner: the enterprise (follower)
  view,     \* [rev, bound, active, caught]: the view the org holds  owner: the org
  pend,     \* NoPend or [p, rev, start]: a sign-in in progress   owner: the window
  principal,\* the org's principal for k, or None                owner: the org registry
  session,  \* the window holds a session                        owner: the org
  minted,   \* ghost: every principal the org ever made
  servedOut,\* ghost: a request was served while the org's view had k out
  blind,    \* ghost: a window was admitted from a view that does not list its person Active
  behind    \* ghost: a window whose sign-in began after the current follower took
            \* over was admitted before it applied a removal that existed then

vars == <<listed, erev, bound, plisted, removed, caught, took, view, pend,
          principal, session, minted, servedOut, blind, behind>>

NoView == [rev |-> 0, bound |-> None, active |-> FALSE, caught |-> TRUE]
NoPend == [p |-> None, rev |-> -1, start |-> -1]

Init ==
  /\ listed = TRUE
  /\ erev = 0 /\ bound = None /\ plisted = TRUE /\ removed = FALSE
  /\ caught = TRUE /\ took = 0
  /\ view = NoView /\ pend = NoPend
  /\ principal = None /\ session = FALSE
  /\ minted = {} /\ servedOut = FALSE /\ blind = FALSE /\ behind = FALSE

Ent == <<erev, bound, plisted, removed, caught, took>>
Org == <<view, pend, principal, session, minted>>
Ghosts == <<servedOut, blind, behind>>

Active == plisted /\ ~removed
Current == [rev |-> erev, bound |-> bound, active |-> Active, caught |-> caught]

\* ---- the provider and the enterprise ----

Provider ==
  /\ listed' = ~listed
  /\ UNCHANGED Ent /\ UNCHANGED Org /\ UNCHANGED Ghosts

\* The follower applies the provider's truth for k in one write, as the next
\* revision, and records that it has caught up. A fact for a pair never
\* bound makes its person, so a later sign-in finds that record.
Follow ==
  /\ erev < MaxRev
  /\ bound = None \/ plisted # listed \/ ~caught
  /\ erev' = erev + 1
  /\ IF bound = None THEN bound' = CHOOSE n \in NewIds : TRUE ELSE UNCHANGED bound
  /\ plisted' = listed /\ caught' = TRUE
  /\ UNCHANGED <<listed, removed, took>> /\ UNCHANGED Org /\ UNCHANGED Ghosts

\* A new follower takes over and records, under its fence, that it is
\* catching up, while the provider has a removal it has not applied.
Takeover ==
  /\ erev < MaxRev /\ caught /\ ~listed /\ plisted
  /\ erev' = erev + 1 /\ caught' = FALSE /\ took' = erev + 1
  /\ UNCHANGED <<listed, bound, plisted, removed>> /\ UNCHANGED Org /\ UNCHANGED Ghosts

\* An enterprise admin removes k's person, finally.
Remove ==
  /\ erev < MaxRev /\ bound # None /\ ~removed
  /\ erev' = erev + 1 /\ removed' = TRUE
  /\ UNCHANGED <<listed, bound, plisted, caught, took>> /\ UNCHANGED Org /\ UNCHANGED Ghosts

\* ---- the org ----

\* A window signs in. The org learns the enterprise's current revision
\* either way: from a bind answer, or from a refresh when its view already
\* lists the pair. The enterprise binds only while its follower is caught
\* up, and never a removed person.
Bind ==
  /\ pend = NoPend /\ ~session
  /\ IF view.bound # None THEN
       /\ pend' = [p |-> view.bound, start |-> erev,
                   rev |-> IF RefreshBeforeAdmit THEN erev ELSE view.rev]
       /\ UNCHANGED Ent
     ELSE
       /\ caught /\ ~removed
       /\ IF bound = None THEN
            /\ erev < MaxRev
            /\ bound' = CHOOSE n \in NewIds : TRUE
            /\ erev' = erev + 1
            /\ pend' = [p |-> bound', rev |-> erev + 1, start |-> erev + 1]
            /\ UNCHANGED <<plisted, removed, caught, took>>
          ELSE
            /\ pend' = [p |-> bound, rev |-> erev, start |-> erev]
            /\ UNCHANGED Ent
  /\ UNCHANGED <<listed, view, principal, session, minted>> /\ UNCHANGED Ghosts

\* The org applies the enterprise's current view (older views are the
\* view page's).
Apply ==
  /\ erev > view.rev
  /\ view' = Current
  /\ UNCHANGED <<listed, pend, principal, session, minted>> /\ UNCHANGED Ent
  /\ UNCHANGED Ghosts

\* The sweep ends the session of a person the held view has out. It runs
\* through the same admission policy as a request.
Sweep ==
  /\ session /\ ~view.active
  /\ session' = FALSE
  /\ UNCHANGED <<listed, view, pend, principal, minted>> /\ UNCHANGED Ent
  /\ UNCHANGED Ghosts

ListsActive(p) == view.bound = p /\ view.active

\* The org admits the window: only from a view at least the revision it
\* learned at sign-in, listing the person Active, with the follower caught
\* up. The first admission makes the principal. Under the PersistView
\* control a restarted org with no view admits a member it already has.
Admit ==
  /\ pend # NoPend
  /\ \/ /\ view.rev >= pend.rev
        /\ ListedInView => ListsActive(pend.p)
        /\ CatchUpBeforeAdmit => view.caught
     \/ ~PersistView /\ view = NoView /\ principal # None
  /\ pend' = NoPend /\ session' = TRUE
  /\ blind' = (blind \/ ~ListsActive(pend.p))
  /\ behind' = (behind \/ (~caught /\ pend.start >= took /\ ~listed /\ plisted))
  /\ principal' = IF principal # None THEN principal
                  ELSE IF PrincipalFromPerson THEN pend.p ELSE "hashed"
  /\ minted' = minted \cup {principal'}
  /\ UNCHANGED <<listed, view, servedOut>> /\ UNCHANGED Ent

\* A request on the window's session. Every request reads the view's
\* standing for its person.
Request ==
  /\ session
  /\ CheckEachRequest => view.active
  /\ servedOut' = (servedOut \/ ~view.active)
  /\ UNCHANGED <<listed, blind, behind>> /\ UNCHANGED Ent /\ UNCHANGED Org

\* The org restarts: the session and a sign-in in progress end; the view it
\* holds survives only if it was kept.
Restart ==
  /\ session \/ pend # NoPend
  /\ session' = FALSE /\ pend' = NoPend
  /\ view' = IF PersistView THEN view ELSE NoView
  /\ UNCHANGED <<listed, principal, minted>> /\ UNCHANGED Ent /\ UNCHANGED Ghosts

\* ---- rules ----

\* The org's principal for k is the person the enterprise bound k to, and
\* the org never made a second principal for k.
PrincipalIsPerson ==
  /\ principal \in {None, bound}
  /\ minted \subseteq {bound}

\* A window is admitted only from a view that lists its person Active.
AdmitOnlyListedActive == ~blind

\* No request is served while the org's view has k out of Active.
NoServeOut == ~servedOut

\* No window whose sign-in began after the current follower took over is
\* admitted while the provider removed k before that and the follower has
\* not applied it. (A sign-in already under way when the follower is
\* replaced is ordered before the takeover: the ordinary lag of a feed.)
NoAdmitBehindProvider == ~behind

TypeOK ==
  /\ erev \in 0..MaxRev
  /\ bound \in NewIds \cup {None}
  /\ view.rev \in 0..erev
  /\ principal \in NewIds \cup {None, "hashed"}
  /\ minted \subseteq NewIds \cup {"hashed"}

Healthy == PrincipalIsPerson /\ AdmitOnlyListedActive /\ NoServeOut /\ NoAdmitBehindProvider

Next ==
  /\ Healthy
  /\ \/ Provider \/ Follow \/ Takeover \/ Remove
     \/ Bind \/ Admit \/ Request \/ Sweep \/ Apply \/ Restart

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoSession == ~session
NoReSignIn == ~(session /\ view.rev >= 2 /\ minted # {})
NoRemovedSeen == ~(view.bound # None /\ ~view.active)
NoTakeover == caught
NoKeptViewAfterRestart == ~(principal # None /\ ~session /\ pend = NoPend /\ view.rev >= 2 /\ view.active)

Witness == TRUE
=============================================================================
