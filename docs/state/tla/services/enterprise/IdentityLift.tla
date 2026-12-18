---- MODULE IdentityLift -------------------------------------------------------
\* Enterprise layer, E3: an organization's sign-in once the enterprise owns
\* people. The enterprise owns the binding from a sign-in pair to a person,
\* that person's standing, the provider's role for them and the directory
\* sync position. The organization's registry owns its membership row (the
\* principal, the role and whether the organization ended it) and the
\* sessions it admits. The organization reads people only from the view it
\* applied; it keeps no copy of a binding or a standing.
\*
\* One sign-in pair k signs in at one organization from a window, and signs
\* in again after its session ends. Two organizations binding k at once is
\* PersonLifecycle's (OneBindingOnePerson). The provider can remove k or change k's role at any time; the
\* enterprise's directory follower applies those facts, and a new follower
\* (a leader change) must catch up before the enterprise binds anyone. An
\* enterprise admin can suspend, restore or remove k's person. The
\* organization may be the only one in its enterprise (an enterprise of one,
\* where the provider's role is the organization's role, as today) or one of
\* a served enterprise (where only the organization's admin sets roles).
EXTENDS Integers, TLC

Procs == {"w"}
NewIds == {"n1", "n2"}
Roles == {"admin", "member"}
Outs == {"suspended", "removed"}
None == "none"
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/identity-lift.mjs).
ResolveAtEnterprise == TRUE \* FALSE: the org mints its own principal for a pair its view does not list
WaitForBindRevision == TRUE \* FALSE: a first sign-in is admitted from a view older than its bind
AdmitFromView == TRUE       \* FALSE: the org admits from the standing it copied at first sign-in
EndOnApply == TRUE          \* FALSE: applying a view that takes k out leaves k's sessions
KeepLocalEnd == TRUE        \* FALSE: a view showing k Active opens a membership the org ended
FeedWritesOnlyStanding == TRUE \* FALSE: a provider role fact writes the org's role directly
ProviderRoleOnlyOfOne == TRUE  \* FALSE: a served enterprise's org takes the provider's role too
CatchUpBeforeBind == TRUE   \* FALSE: a new directory follower binds before it caught up

VARIABLES
  mode,     \* "ofOne" or "served", fixed                         owner: the deployment
  idp,      \* the provider's truth for k: [st, role]             owner: the provider
  erev,     \* enterprise revision                                owner: the enterprise
  bound,    \* person bound to k, or None                         owner: the enterprise
  est,      \* that person's standing                             owner: the enterprise
  erole,    \* the provider's role for that person, as last fed   owner: the enterprise
  caught,   \* the directory follower has applied the provider's truth since it took over
            \*                                                     owner: the enterprise
  view,     \* [rev, bound, st, role]: the view the org applied   owner: the org
  pend,     \* [Procs -> NoPend or [p, rev, st]]: a bind answer      owner: each sign-in
  principal,\* the org's principal for k, or None                 owner: the org registry
  role,     \* that principal's role                              owner: the org registry
  ended,    \* the org's admin ended k's membership               owner: the org registry
  intent,   \* the role the org's admin last chose (served)       owner: the org registry
  copied,   \* the standing copied at first sign-in (only read under ~AdmitFromView)
            \*                                                     owner: the org registry
  sessions, \* windows admitted for k                             owner: the org
  minted,   \* ghost: every principal the org ever made
  orgEnded, \* ghost: the org's admin ended k's membership at some point
  removedIn,\* ghost: a window was admitted whose bind answered a removed person
  staleBind \* ghost: a bind was answered while a removal the follower had not applied existed

vars == <<mode, idp, erev, bound, est, erole, caught, view, pend, principal,
          role, ended, intent, copied, sessions, minted, staleBind, orgEnded, removedIn>>

NoView == [rev |-> 0, bound |-> None, st |-> "active", role |-> "member"]
NoPend == [p |-> None, rev |-> -1, st |-> "active"]

Init ==
  /\ mode \in {"ofOne", "served"}
  /\ idp = [st |-> "active", role |-> "member"]
  /\ erev = 0 /\ bound = None /\ est = "active" /\ erole = "member"
  /\ caught = TRUE
  /\ view = NoView
  /\ pend = [s \in Procs |-> NoPend]
  /\ principal = None /\ role = "member" /\ ended = FALSE /\ intent = "member"
  /\ copied = "active"
  /\ sessions = {}
  /\ minted = {} /\ staleBind = FALSE /\ orgEnded = FALSE /\ removedIn = FALSE

Org == <<view, pend, principal, role, ended, intent, copied, sessions, minted, orgEnded>>

\* The role the registry derives for k: the provider's in an enterprise of
\* one, the org admin's choice otherwise.
RoleFrom(v) ==
  IF mode = "ofOne" \/ ~ProviderRoleOnlyOfOne THEN v.role ELSE intent

\* ---- the provider and the enterprise ----

\* The provider removes k, or gives k another role. Nothing at the
\* enterprise changes until the follower applies it.
Provider ==
  /\ idp.st = "active"
  /\ \/ idp' = [idp EXCEPT !.st = "removed"]
     \/ idp.role = "member" /\ idp' = [idp EXCEPT !.role = "admin"]
  /\ UNCHANGED <<mode, erev, bound, est, erole, caught, staleBind, removedIn>> /\ UNCHANGED Org

\* The enterprise's directory follower applies the provider's truth for k
\* in one write, as the next revision. A fact for a pair never bound mints
\* the person, so a later sign-in finds the record the fact made. The
\* follower writes standing and the provider's role, never an org's role.
FedSt == IF idp.st = "removed" THEN "removed" ELSE est

Follow ==
  /\ IF bound = None \/ FedSt # est \/ idp.role # erole THEN
       /\ erev < MaxRev /\ est # "removed"
       /\ erev' = erev + 1
       /\ IF bound = None THEN bound' = CHOOSE n \in NewIds : TRUE ELSE UNCHANGED bound
       /\ est' = FedSt
       /\ erole' = idp.role
       /\ IF FeedWritesOnlyStanding \/ principal = None THEN UNCHANGED role
          ELSE role' = idp.role
     ELSE
       /\ ~caught
       /\ UNCHANGED <<erev, bound, est, erole, role>>
  /\ caught' = TRUE
  /\ UNCHANGED <<mode, idp, staleBind, removedIn, view, pend, principal, ended, intent,
                 copied, sessions, minted, orgEnded>>

\* The follower is replaced (a leader change). The new one has not applied
\* the provider's truth yet.
Takeover ==
  /\ caught /\ idp.st = "removed" /\ est # "removed"
  /\ caught' = FALSE
  /\ UNCHANGED <<mode, idp, erev, bound, est, erole, staleBind, removedIn>> /\ UNCHANGED Org

\* An enterprise admin suspends, restores or removes k's person.
Admin ==
  /\ erev < MaxRev /\ bound # None /\ est # "removed"
  /\ \E to \in ({"suspended", "active"} \ {est}) :
       /\ erev' = erev + 1 /\ est' = to
  /\ UNCHANGED <<mode, idp, bound, erole, caught, staleBind, removedIn>> /\ UNCHANGED Org

\* ---- the org ----

\* A window signs in. The org looks the pair up in the view it holds; if the
\* view does not list it, the org asks the enterprise to bind it, which
\* answers the person and the revision it is bound at. The enterprise binds
\* only once its follower has caught up.
Bind(s) ==
  /\ pend[s] = NoPend /\ s \notin sessions
  /\ IF view.bound # None THEN
       /\ pend' = [pend EXCEPT ![s] = [p |-> view.bound, rev |-> view.rev, st |-> view.st]]
       /\ UNCHANGED <<erev, bound, est, erole, staleBind, removedIn>>
     ELSE IF ResolveAtEnterprise THEN
       /\ CatchUpBeforeBind => caught
       /\ erev < MaxRev
       /\ staleBind' = (staleBind \/ (~caught /\ idp.st = "removed"))
       /\ IF bound = None THEN
            /\ bound' = CHOOSE n \in NewIds : TRUE
            /\ erev' = erev + 1
            /\ est' = "active" /\ erole' = idp.role
            /\ pend' = [pend EXCEPT ![s] = [p |-> bound', rev |-> erev + 1, st |-> "active"]]
          ELSE
            /\ pend' = [pend EXCEPT ![s] = [p |-> bound, rev |-> erev, st |-> est]]
            /\ UNCHANGED <<erev, bound, est, erole>>
     ELSE
       /\ \E n \in NewIds :
            pend' = [pend EXCEPT ![s] = [p |-> n, rev |-> 0, st |-> "active"]]
       /\ UNCHANGED <<erev, bound, est, erole, staleBind, removedIn>>
  /\ UNCHANGED <<mode, idp, caught, removedIn, view, principal, role, ended, intent, copied,
                 sessions, minted, orgEnded>>

Current == [rev |-> erev, bound |-> bound, st |-> est, role |-> erole]

\* The org applies the enterprise's current view (an older one is dropped:
\* EnterpriseView owns that). Applying one that takes k out ends k's
\* sessions. The registry derives k's role from it.
Apply ==
  /\ erev > view.rev
  /\ view' = Current
  /\ IF EndOnApply /\ est # "active" THEN sessions' = {} ELSE UNCHANGED sessions
  /\ IF principal # None THEN role' = RoleFrom(Current) ELSE UNCHANGED role
  /\ IF ~KeepLocalEnd /\ est = "active" THEN ended' = FALSE ELSE UNCHANGED ended
  /\ UNCHANGED <<mode, idp, erev, bound, est, erole, caught, staleBind, removedIn, pend,
                 principal, intent, copied, minted, orgEnded>>

Standing == IF AdmitFromView THEN view.st ELSE copied

\* The org admits a window whose bind it holds: only once its view is at
\* least the bind's revision, lists the person Active, and its membership
\* was not ended. The first admission makes the principal: the person id.
Admit(s) ==
  /\ pend[s] # NoPend
  /\ WaitForBindRevision => view.rev >= pend[s].rev
  /\ Standing = "active" /\ ~ended
  /\ pend' = [pend EXCEPT ![s] = NoPend]
  /\ sessions' = sessions \cup {s}
  /\ removedIn' = (removedIn \/ pend[s].st = "removed")
  /\ IF principal = None THEN
       /\ principal' = pend[s].p
       /\ minted' = minted \cup {pend[s].p}
       /\ role' = RoleFrom(view)
       /\ copied' = IF AdmitFromView THEN copied ELSE view.st
     ELSE
       /\ minted' = minted \cup {pend[s].p}
       /\ UNCHANGED <<principal, role, copied>>
  /\ UNCHANGED <<mode, idp, erev, bound, est, erole, caught, staleBind, view,
                 ended, intent, orgEnded>>

\* The org's admin ends k's membership locally; its sessions end with it.
End ==
  /\ principal # None /\ ~ended
  /\ ended' = TRUE /\ sessions' = {} /\ orgEnded' = TRUE
  /\ UNCHANGED <<mode, idp, erev, bound, est, erole, caught, staleBind, removedIn, view,
                 pend, principal, role, intent, copied, minted>>

\* In a served enterprise, the org's admin sets k's role.
SetRole ==
  /\ mode = "served" /\ principal # None
  /\ intent = "member" /\ intent' = "admin" /\ role' = "admin"
  /\ UNCHANGED <<mode, idp, erev, bound, est, erole, caught, staleBind, removedIn, view,
                 pend, principal, ended, copied, sessions, minted, orgEnded>>

\* ---- rules ----

\* The org's principal for k is the person the enterprise bound k to, and
\* the org never made a second principal for k.
PrincipalIsPerson ==
  /\ principal \in {None, bound}
  /\ minted \subseteq {bound}

\* No window of k is served while the org's view has k out of Active.
NotServedOut == view.st # "active" => sessions = {}

\* A membership the org ended has no session, and stays ended.
LocalEndHolds == orgEnded => (ended /\ sessions = {})

\* Only the org writes a role: in an enterprise of one it is the provider's
\* role as the org last applied it, in a served enterprise the org admin's.
RoleIsTheOrgs ==
  principal # None =>
    role = IF mode = "ofOne" THEN view.role ELSE intent

\* No bind is answered while the provider removed k and the enterprise's
\* follower had not caught up, so a removed person never signs in again.
NoStaleBind == ~staleBind

\* A window whose bind answered a removed person is never admitted, whatever
\* older view the org still holds.
NoRemovedSignIn == ~removedIn

TypeOK ==
  /\ mode \in {"ofOne", "served"}
  /\ erev \in 0..MaxRev
  /\ bound \in NewIds \cup {None}
  /\ est \in {"active"} \cup Outs
  /\ erole \in Roles /\ role \in Roles /\ intent \in Roles
  /\ caught \in BOOLEAN /\ ended \in BOOLEAN
  /\ view.rev \in 0..erev
  /\ principal \in NewIds \cup {None}
  /\ sessions \subseteq Procs
  /\ minted \subseteq NewIds

Healthy == PrincipalIsPerson /\ NotServedOut /\ LocalEndHolds /\ RoleIsTheOrgs /\ NoStaleBind /\ NoRemovedSignIn

Next ==
  /\ Healthy
  /\ \/ Provider \/ Follow \/ Takeover \/ Admin
     \/ \E s \in Procs : Bind(s) \/ Admit(s)
     \/ Apply \/ End \/ SetRole

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoSession == sessions = {}
NoServedRole == ~(mode = "served" /\ principal # None /\ role = "admin")
NoProviderAdmin == ~(mode = "ofOne" /\ principal # None /\ role = "admin")
NoRemovalSeen == view.st # "removed"
NoRestoredSession == ~(est = "active" /\ erev >= 3 /\ sessions # {})
NoEndedMember == ~ended
NoTakeover == caught

Witness == TRUE
=============================================================================
