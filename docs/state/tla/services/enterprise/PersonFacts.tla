---- MODULE PersonFacts --------------------------------------------------------
\* Enterprise layer, E3: who writes a person's standing and role once the
\* enterprise owns people. In the enterprise's person record, what the
\* provider says (listed or not, and its role, written only by the
\* directory follower) and what an enterprise admin decided (Active,
\* Suspended or Removed, written only by admins) are separate fields; the
\* standing a view carries is derived from both. The organization's
\* registry alone writes the membership's role and whether the organization
\* ended it.
\*
\* One person p, already a member of one organization. The provider removes
\* p, adds p back, or makes p an admin; the follower applies it. An
\* enterprise admin suspends, restores or removes p; removal is final. The
\* organization is an enterprise of one that takes the provider's role, or
\* one of a served enterprise whose admin sets roles (an enterprise of one
\* whose admin sets roles behaves as that case here). Sessions and their
\* checks are IdentityLift's.
EXTENDS Integers, TLC

Roles == {"admin", "member"}
MaxRev == 3

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/person-facts.mjs).
SplitStanding == TRUE            \* FALSE: the follower and enterprise admins write one standing field
KeepLocalEnd == TRUE             \* FALSE: a view showing p Active opens a membership the org ended
FeedWritesOnlyEnterprise == TRUE \* FALSE: a provider role fact writes the org's role directly
ProviderRoleOnlyOfOne == TRUE    \* FALSE: a served enterprise's org takes the provider's role too

VARIABLES
  mode,     \* [ent, roles], fixed                               owner: the deployment
  idp,      \* the provider's truth for p: [listed, role]        owner: the provider
  erev,     \* enterprise revision                               owner: the enterprise
  plisted,  \* the provider lists p, as last followed            owner: the enterprise (follower)
  prole,    \* the provider's role for p, as last followed       owner: the enterprise (follower)
  ast,      \* the admin's standing                              owner: the enterprise (admins)
  one,      \* the one field the control writes                  owner: nobody under the design
  view,     \* [rev, st, role]: the view the org holds           owner: the org
  role,     \* p's membership role                               owner: the org registry
  ended,    \* the org's admin ended p's membership              owner: the org registry
  intent,   \* the role the org's admin last chose               owner: the org registry
  orgEnded  \* ghost: the org's admin ended the membership at some point

vars == <<mode, idp, erev, plisted, prole, ast, one, view, role, ended, intent,
          orgEnded>>

Init ==
  /\ mode \in {[ent |-> "ofOne", roles |-> "provider"], [ent |-> "served", roles |-> "org"]}
  /\ idp = [listed |-> TRUE, role |-> "member"]
  /\ erev = 0 /\ plisted = TRUE /\ prole = "member"
  /\ ast = "active" /\ one = "active"
  /\ view = [rev |-> 0, st |-> "active", role |-> "member"]
  /\ role = "member" /\ ended = FALSE /\ intent = "member"
  /\ orgEnded = FALSE

Ent == <<erev, plisted, prole, ast, one>>

\* The standing a view carries: removed only by an admin, out while the
\* admin suspended p or the provider does not list p.
Eff ==
  IF ~SplitStanding THEN one
  ELSE IF ast = "removed" THEN "removed"
  ELSE IF ast = "suspended" \/ ~plisted THEN "out"
  ELSE "active"

TakesProviderRole ==
  mode.roles = "provider" \/ (~ProviderRoleOnlyOfOne /\ mode.ent = "served")

\* The view as the org reads it: the provider's role is in every view, but
\* an org that does not take it never reads it, so it is left out here.
Current == [rev |-> erev, st |-> Eff, role |-> IF TakesProviderRole THEN prole ELSE "member"]

RoleFrom(v) == IF TakesProviderRole THEN v.role ELSE intent

\* The provider changes p only while the follower can still apply it. Its
\* role for p changes only where an org reads that role; elsewhere it is a
\* fact no org reads, left out here.
Provider ==
  /\ erev < MaxRev
  /\ \/ idp.listed /\ idp' = [idp EXCEPT !.listed = FALSE]
     \/ ~idp.listed /\ idp' = [idp EXCEPT !.listed = TRUE]
     \/ TakesProviderRole /\ idp.role = "member" /\ idp' = [idp EXCEPT !.role = "admin"]
     \/ TakesProviderRole /\ idp.role = "admin" /\ idp' = [idp EXCEPT !.role = "member"]
  /\ UNCHANGED <<mode, erev, plisted, prole, ast, one, view, role, ended, intent,
                 orgEnded>>

\* The follower writes only the provider's fields.
Follow ==
  /\ erev < MaxRev /\ <<plisted, prole>> # <<idp.listed, idp.role>>
  /\ erev' = erev + 1
  /\ plisted' = idp.listed /\ prole' = idp.role
  /\ IF SplitStanding THEN UNCHANGED one
     ELSE one' = IF one = "removed" THEN "removed" ELSE IF idp.listed THEN "active" ELSE "out"
  /\ IF FeedWritesOnlyEnterprise THEN UNCHANGED role ELSE role' = idp.role
  /\ UNCHANGED <<mode, idp, ast, view, ended, intent, orgEnded>>

\* An enterprise admin suspends, restores or removes p. Removal is final.
Admin ==
  /\ erev < MaxRev /\ ast # "removed"
  /\ \E to \in ({"suspended", "active", "removed"} \ {ast}) :
       /\ erev' = erev + 1 /\ ast' = to
       /\ IF SplitStanding THEN UNCHANGED one ELSE one' = to
  /\ UNCHANGED <<mode, idp, plisted, prole, view, role, ended, intent, orgEnded>>

\* The org applies the current view; the registry derives the role from it.
\* A role the provider demotes is written as the provider's cause, so the
\* org's last-admin guard does not refuse it (IDP-010 covers the org's
\* own role writes); recovery is re-listing at the provider.
Apply ==
  /\ erev > view.rev
  /\ view' = Current
  /\ role' = RoleFrom(Current)
  /\ IF ~KeepLocalEnd /\ Eff = "active" THEN ended' = FALSE ELSE UNCHANGED ended
  /\ UNCHANGED <<mode, idp, intent, orgEnded>> /\ UNCHANGED Ent

\* The org's admin ends p's membership locally.
End ==
  /\ ~ended
  /\ ended' = TRUE /\ orgEnded' = TRUE
  /\ UNCHANGED <<mode, idp, view, role, intent>> /\ UNCHANGED Ent

\* Where the org owns roles, its admin makes p an admin.
SetRole ==
  /\ mode.roles = "org" /\ intent = "member"
  /\ intent' = "admin" /\ role' = "admin"
  /\ UNCHANGED <<mode, idp, view, ended, orgEnded>> /\ UNCHANGED Ent

\* ---- rules ----

\* An enterprise admin's suspension or removal counts whatever the provider
\* later says: the standing derived for views is out while the admin's
\* decision is not Active, and removed exactly when the admin removed p.
AdminDecisionHolds ==
  /\ ast # "active" => Eff # "active"
  /\ (ast = "removed") <=> (Eff = "removed")

\* A membership the org ended stays ended, whatever later views say.
LocalEndHolds == orgEnded => ended

\* Only the org writes a role: the provider's role as last applied where the
\* org takes it (only an enterprise of one), the org admin's otherwise.
RoleIsTheOrgs == role = IF mode.roles = "provider" THEN view.role ELSE intent

TypeOK ==
  /\ erev \in 0..MaxRev
  /\ ast \in {"active", "suspended", "removed"}
  /\ one \in {"active", "out", "suspended", "removed"}
  /\ prole \in Roles /\ role \in Roles /\ intent \in Roles
  /\ view.rev \in 0..erev

Healthy == AdminDecisionHolds /\ LocalEndHolds /\ RoleIsTheOrgs

Next ==
  /\ Healthy
  /\ \/ Provider \/ Follow \/ Admin \/ Apply \/ End \/ SetRole

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoReAdd == ~(view.st = "active" /\ view.rev = 2 /\ plisted /\ ast = "active")
NoOrgAdmin == ~(mode.roles = "org" /\ role = "admin")
NoProviderAdmin == ~(mode.roles = "provider" /\ role = "admin")
NoOutByProvider == ~(view.st = "out" /\ ast = "active")
NoEndedMember == ~ended
NoRemoved == ast # "removed"
NoDemotion == ~(mode.roles = "provider" /\ view.role = "member" /\ view.rev >= 2 /\ idp.role = "member" /\ erev = 3)

Witness == TRUE
=============================================================================
