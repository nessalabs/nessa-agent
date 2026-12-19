---- MODULE IdentityLift -------------------------------------------------------
\* Enterprise layer, E3: an organization's sign-in once the enterprise owns
\* people. The enterprise owns the binding from a sign-in pair to a person
\* and the person's record (who writes which field is PersonFacts'); its
\* view_for decides which people a view lists to an organization: every
\* person in an enterprise of one, otherwise the people the organization
\* carries (those it bound). The organization's registry owns its
\* membership row, whose principal is the person id, and the session it
\* admits; it reads people only from the signed view it holds, which it
\* keeps across a restart, and keeps no binding and no standing of its own.
\* The follower's catching up and the authority being unreachable are
\* SignInCatchUp's.
\*
\* One sign-in pair k, one window that signs in again after its session
\* ends, one organization that can restart. The provider removes k or adds
\* k back; the follower applies it, and a fact for a pair never bound makes
\* its person (which no organization carries yet). An enterprise admin can
\* remove k's person, finally. Two organizations binding k at once is
\* PersonLifecycle's.
EXTENDS Integers, TLC

NewIds == {"n1", "n2"}
None == "none"
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/identity-lift.mjs).
PrincipalFromPerson == TRUE \* FALSE: the org makes the principal from the sign-in pair (a hash), not the person id
ListCarried == TRUE         \* FALSE: a served enterprise's view lists only published members, so a first sign-in is never listed
ListedInView == TRUE        \* FALSE: a window is admitted from a view that does not list its person
CheckEachRequest == TRUE    \* FALSE: a request is served on the session alone, without the view's standing
PersistView == TRUE         \* FALSE: a restarted org holds no view and admits a member it already has
BindRefusesRemoved == TRUE  \* FALSE: the enterprise answers a bind for a removed person
RemovalInView == TRUE       \* FALSE: the standing a view carries ignores an admin's removal

VARIABLES
  mode,     \* "ofOne" or "served", fixed                         owner: the deployment
  listed,   \* the provider lists k                              owner: the provider
  erev,     \* enterprise revision                               owner: the enterprise
  bound,    \* person bound to k, or None                        owner: the enterprise
  plisted,  \* the provider lists k, as last followed            owner: the enterprise (follower)
  removed,  \* an enterprise admin removed k's person            owner: the enterprise (admins)
  remRev,   \* the revision of that removal                      owner: the enterprise (admins)
  carried,  \* the organization carries k's person               owner: the enterprise
  member,   \* the organization published k's person as a member owner: the org (its publication)
  view,     \* [rev, bound, active]: the view the org holds      owner: the org
  pend,     \* NoPend or [p, rev]: a sign-in in progress          owner: the window
  principal,\* the org's principal for k, or None                owner: the org registry
  session,  \* the window holds a session                        owner: the org
  minted,   \* ghost: every principal the org ever made
  servedOut,\* ghost: a request was served while the org's view had k out
  badBind,  \* ghost: an organization came to carry the person after an admin removed them
  blind,    \* ghost: a window was admitted from a view that does not list its person Active
  stuck,    \* ghost: a bound, Active, unended pair's sign-in had nothing to wait for
  hist      \* ghost: [rev -> [p, on]]: whom the enterprise listed Active to the org at each revision

vars == <<mode, listed, erev, bound, plisted, removed, remRev, carried, member,
          view, pend, principal, session, minted, servedOut, badBind, blind, stuck, hist>>

NoView == [rev |-> 0, bound |-> None, active |-> FALSE]
NoPend == [p |-> None, rev |-> -1]

Init ==
  /\ mode \in {"ofOne", "served"}
  /\ listed = TRUE
  /\ erev = 0 /\ bound = None /\ plisted = TRUE /\ removed = FALSE /\ remRev = 0
  /\ carried = FALSE /\ member = FALSE
  /\ view = NoView /\ pend = NoPend
  /\ principal = None /\ session = FALSE
  /\ minted = {} /\ servedOut = FALSE /\ badBind = FALSE /\ blind = FALSE /\ stuck = FALSE
  /\ hist = [r \in 0..MaxRev |-> [p |-> None, on |-> FALSE]]

Ent == <<erev, bound, plisted, removed, remRev, carried>>
Org == <<member, view, pend, principal, session, minted>>
Ghosts == <<servedOut, blind, stuck>>

Active == plisted /\ (RemovalInView => ~removed)
Listed == mode = "ofOne" \/ (IF ListCarried THEN carried ELSE member)
Current == [rev |-> erev, bound |-> IF Listed THEN bound ELSE None,
            active |-> Listed /\ Active]

\* ---- the provider and the enterprise ----

Provider ==
  /\ listed' = ~listed
  /\ UNCHANGED <<mode>> /\ UNCHANGED Ent /\ UNCHANGED Org /\ UNCHANGED Ghosts

\* The follower applies the provider's truth for k in one write, as the next
\* revision. A fact for a pair never bound makes its person.
Follow ==
  /\ erev < MaxRev
  /\ bound = None \/ plisted # listed
  /\ erev' = erev + 1
  /\ IF bound = None THEN bound' = CHOOSE n \in NewIds : TRUE ELSE UNCHANGED bound
  /\ plisted' = listed
  /\ UNCHANGED <<mode, listed, removed, remRev, carried>> /\ UNCHANGED Org
  /\ UNCHANGED Ghosts

\* An enterprise admin removes k's person, finally.
Remove ==
  /\ erev < MaxRev /\ bound # None /\ ~removed
  /\ erev' = erev + 1 /\ removed' = TRUE /\ remRev' = erev + 1
  /\ UNCHANGED <<mode, listed, bound, plisted, carried>> /\ UNCHANGED Org
  /\ UNCHANGED Ghosts

\* ---- the org ----

\* A window signs in. When its view lists the pair it waits for the view it
\* holds. Otherwise it asks the enterprise to bind the pair: the enterprise
\* never answers for a removed person; it answers the person and the
\* revision the binding stands at, and from then on the organization
\* carries the person (a bind by a carrier commits nothing new).
Bind ==
  /\ pend = NoPend /\ ~session
  /\ IF view.bound # None THEN
       /\ pend' = [p |-> view.bound, rev |-> view.rev]
       /\ UNCHANGED Ent
     ELSE
       /\ BindRefusesRemoved => ~removed
       /\ IF bound = None THEN
            /\ erev < MaxRev
            /\ bound' = CHOOSE n \in NewIds : TRUE
            /\ erev' = erev + 1 /\ carried' = TRUE
            /\ pend' = [p |-> bound', rev |-> erev + 1]
            /\ UNCHANGED <<plisted, removed, remRev>>
          ELSE IF carried \/ mode = "ofOne" THEN
            /\ pend' = [p |-> bound, rev |-> erev]
            /\ UNCHANGED Ent
          ELSE
            /\ erev < MaxRev
            /\ erev' = erev + 1 /\ carried' = TRUE
            /\ pend' = [p |-> bound, rev |-> erev + 1]
            /\ UNCHANGED <<bound, plisted, removed, remRev>>
  /\ UNCHANGED <<mode, listed, member, view, principal, session, minted>>
  /\ UNCHANGED <<servedOut, blind, stuck>>

\* The org applies the enterprise's current view.
Apply ==
  /\ erev > view.rev
  /\ view' = Current
  /\ UNCHANGED <<mode, listed, member, pend, principal, session, minted>>
  /\ UNCHANGED Ent /\ UNCHANGED Ghosts

\* The org publishes its members: everyone it holds a membership for.
Publish ==
  /\ principal # None /\ ~member /\ erev < MaxRev
  /\ member' = TRUE /\ erev' = erev + 1
  /\ UNCHANGED <<mode, listed, bound, plisted, removed, remRev, carried>>
  /\ UNCHANGED <<view, pend, principal, session, minted>> /\ UNCHANGED Ghosts

\* The sweep ends the session of a person the held view has out.
Sweep ==
  /\ session /\ ~view.active
  /\ session' = FALSE
  /\ UNCHANGED <<mode, listed, member, view, pend, principal, minted>>
  /\ UNCHANGED Ent /\ UNCHANGED Ghosts

ListsActive(p) == view.bound = p /\ view.active

\* The org admits the window: only from a view at least the revision the
\* bind answered, listing the person Active. The first admission makes the
\* principal. Under the PersistView control a restarted org with no view
\* admits a member it already has.
Admit ==
  /\ pend # NoPend
  /\ \/ /\ view.rev >= pend.rev
        /\ ListedInView => ListsActive(pend.p)
     \/ ~PersistView /\ view = NoView /\ principal # None
  /\ pend' = NoPend /\ session' = TRUE
  /\ blind' = (blind \/ hist[view.rev].p # pend.p \/ ~hist[view.rev].on)
  /\ principal' = IF principal # None THEN principal
                  ELSE IF PrincipalFromPerson THEN pend.p ELSE "hashed"
  /\ minted' = minted \cup {principal'}
  /\ UNCHANGED <<mode, listed, member, view, servedOut, stuck>> /\ UNCHANGED Ent

\* A sign-in finds the enterprise's current view does not list its person
\* though the enterprise has them Active: nothing it can wait for admits it.
Starve ==
  /\ pend # NoPend /\ view.rev >= erev /\ bound # None /\ Active /\ ~Listed
  /\ stuck' = TRUE
  /\ UNCHANGED <<mode, listed, member, view, pend, principal, session, minted>>
  /\ UNCHANGED Ent /\ UNCHANGED <<servedOut, blind>>

\* A request on the window's session reads the view's standing.
Request ==
  /\ session
  /\ CheckEachRequest => view.active
  /\ servedOut' = (servedOut \/ ~view.active)
  /\ UNCHANGED <<mode, listed, blind, stuck>> /\ UNCHANGED Ent
  /\ UNCHANGED Org

\* The org restarts: the session and a sign-in in progress end; the view it
\* holds survives only if it was kept.
Restart ==
  /\ session \/ pend # NoPend
  /\ session' = FALSE /\ pend' = NoPend
  /\ view' = IF PersistView THEN view ELSE NoView
  /\ UNCHANGED <<mode, listed, member, principal, minted>> /\ UNCHANGED Ent
  /\ UNCHANGED Ghosts

\* ---- rules ----

\* The org's principal for k is the person the enterprise bound k to, and
\* the org never made a second principal for k.
PrincipalIsPerson ==
  /\ principal \in {None, bound}
  /\ minted \subseteq {bound}

\* A window is admitted only for a person the enterprise listed Active to
\* the organization at the revision of the view the organization admits
\* from (with no view held, revision 0, when no one is listed).
AdmitOnlyListedActive == ~blind

\* No request is served while the org's view has k out of Active.
NoServeOut == ~servedOut

\* No organization comes to carry a person after an admin removed them:
\* the enterprise answers no bind for a removed person.
NoBindForRemoved == ~badBind

\* Once the org holds a view at or after an admin's removal, that view has
\* the person out: the enterprise's truth reaches the org's view.
RemovalReachesView == (removed /\ view.rev >= remRev) => ~view.active

\* A bound, Active person's sign-in always has a view to wait for: the
\* enterprise lists a person to the organization that bound them before
\* they are a published member.
FirstSignInListed == ~stuck

TypeOK ==
  /\ erev \in 0..MaxRev
  /\ bound \in NewIds \cup {None}
  /\ view.rev \in 0..erev
  /\ principal \in NewIds \cup {None, "hashed"}
  /\ minted \subseteq NewIds \cup {"hashed"}

Healthy ==
  /\ PrincipalIsPerson /\ AdmitOnlyListedActive /\ NoServeOut /\ NoBindForRemoved
  /\ RemovalReachesView /\ FirstSignInListed

\* The enterprise's truth at a revision: the person it lists Active to the
\* organization, written down as each revision commits.
Truth == [p |-> IF mode = "ofOne" \/ carried THEN bound ELSE None,
          on |-> (mode = "ofOne" \/ carried) /\ plisted /\ ~removed /\ bound # None]

Next ==
  /\ Healthy
  /\ \/ Provider \/ Follow \/ Remove
     \/ Bind \/ Admit \/ Starve \/ Request \/ Sweep \/ Apply \/ Publish \/ Restart
  /\ hist' = IF erev' # erev THEN [hist EXCEPT ![erev'] = Truth'] ELSE hist
  /\ badBind' = (badBind \/ (removed /\ ~carried /\ carried'))

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoSession == ~session
NoServedSession == ~(mode = "served" /\ session)
NoReSignIn == ~(session /\ minted # {} /\ view.rev >= 2)
NoRemovedSeen == ~(view.bound # None /\ ~view.active)
NoKeptViewAfterRestart == ~(principal # None /\ ~session /\ pend = NoPend /\ view.rev >= 2 /\ view.active)
NoFollowerMadePerson == ~(bound # None /\ ~carried /\ principal = None /\ mode = "served" /\ erev = 1)

Witness == TRUE
=============================================================================
