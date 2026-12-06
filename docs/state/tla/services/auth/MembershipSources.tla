---- MODULE MembershipSources ---------------------------------------------------
\* Who may be a member of a hosted org gateway when the identity provider has
\* no ordered event feed (docs/state/services/auth/auth-membership-sources.md).
\* Two sources, checked as two scenarios against the same registry guards:
\*
\*   roster   Nessa keeps the member list. An admin invites an email with a
\*            role; the first sign-in whose token carries that verified email
\*            binds the invite to that person. The provider only says who a
\*            person is. Person "p" is the one the admin means; person "q"
\*            signs in at the same issuer and was never invited.
\*   listing  The provider can only list its current members. The leader
\*            reads the list, and when it differs from the one the registry
\*            was last reconciled with, writes the whole list in one write.
\*            The provider plays "removed, then admin again", so the list
\*            returns to an earlier content.
\*
\* Owners (one per fact):
\*   want     the admin: their last word for p ("out", or a role).
\*   invite, reg, listed, fence
\*            the registry store: the pending invite for p's email, each
\*            person's standing, the list content last written, and its fence.
\*            Every write carries the writer's epoch and lands only if what
\*            it read still holds.
\*   idp, version
\*            the identity provider: p's membership there and how many times
\*            it changed.
\*   lead, epoch, bind, pend
\*            each process, for itself: whether it leads, its epoch, and the
\*            reads behind its pending writes.
\*   Ghost: asof (the provider version the registry was last known to agree
\*   with), regress (a list older than asof was written), deposed (a write by
\*   a process below the fence landed), steps (admin actions done).
EXTENDS Naturals, Sequences

CONSTANTS
  MaxSteps,    \* admin actions (roster) or provider changes (listing)
  MaxEpoch     \* bound on leader changes

Procs == {"a", "b"}
Roles == {"admin", "member"}
People == {"p", "q"}

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/membership-sources.mjs).
InviteRequired == TRUE        \* a token alone never makes a member
WriteIfUnchanged == TRUE      \* each registry write lands only if what it read still holds
RemovalClearsInvite == TRUE   \* removing a person withdraws their pending invite
FenceCheck == TRUE            \* the registry refuses a write below its fence

VARIABLES scenario, want, invite, reg, steps, bind,
          idp, version, listed, pend, asof, regress,
          lead, epoch, fence, deposed

vars == <<scenario, want, invite, reg, steps, bind, idp, version, listed, pend,
          asof, regress, lead, epoch, fence, deposed>>

Witness == TRUE
ControlScope == TRUE

None == <<"none">>
Script == <<"removed", "admin">>

Init ==
  /\ scenario \in {"roster", "listing"}
  /\ want = "out" /\ invite = "none" /\ steps = 0
  /\ reg = [x \in People |-> IF scenario = "listing" /\ x = "p" THEN "admin" ELSE "none"]
  /\ bind = [p \in Procs |-> None]
  /\ idp = "admin" /\ version = 0 /\ listed = "admin"
  /\ pend = [p \in Procs |-> None]
  /\ asof = 0 /\ regress = FALSE
  /\ lead = "a" /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ fence = 1 /\ deposed = FALSE

Fenced(p) == FenceCheck => epoch[p] >= fence

\* ---- roster -------------------------------------------------------------------

\* An admin's request is one registry write on the leader.
AdminInvite(r) ==
  /\ scenario = "roster" /\ lead # "none" /\ steps < MaxSteps
  /\ reg["p"] \notin Roles
  /\ invite' = r /\ want' = r /\ steps' = steps + 1
  /\ UNCHANGED <<scenario, reg, bind, idp, version, listed, pend, asof, regress,
                 lead, epoch, fence, deposed>>

AdminSetRole(r) ==
  /\ scenario = "roster" /\ lead # "none" /\ steps < MaxSteps
  /\ reg["p"] \in Roles /\ reg["p"] # r
  /\ reg' = [reg EXCEPT !["p"] = r] /\ want' = r /\ steps' = steps + 1
  /\ UNCHANGED <<scenario, invite, bind, idp, version, listed, pend, asof,
                 regress, lead, epoch, fence, deposed>>

AdminRemove ==
  /\ scenario = "roster" /\ lead # "none" /\ steps < MaxSteps
  /\ want # "out"
  /\ reg' = [reg EXCEPT !["p"] = IF reg["p"] = "none" THEN "none" ELSE "removed"]
  /\ invite' = IF RemovalClearsInvite THEN "none" ELSE invite
  /\ want' = "out" /\ steps' = steps + 1
  /\ UNCHANGED <<scenario, bind, idp, version, listed, pend, asof, regress,
                 lead, epoch, fence, deposed>>

\* The invite a person's verified email matches: only p's.
InviteFor(x) == IF x = "p" THEN invite ELSE "none"

\* A sign-in by a person with no active standing: the leader reads the invite
\* their email matches, then writes the binding.
BindRead(pr, x) ==
  /\ scenario = "roster" /\ lead = pr /\ bind[pr] = None
  /\ reg[x] \notin Roles
  /\ LET role == IF InviteRequired \/ InviteFor(x) # "none"
                   THEN InviteFor(x) ELSE "member"
     IN /\ role # "none"
        /\ bind' = [bind EXCEPT ![pr] = <<x, role, invite, reg[x]>>]
  /\ UNCHANGED <<scenario, want, invite, reg, steps, idp, version, listed, pend,
                 asof, regress, lead, epoch, fence, deposed>>

BindWrite(pr) ==
  /\ bind[pr] # None
  /\ LET x == bind[pr][1] role == bind[pr][2] IN
     IF Fenced(pr) /\ (WriteIfUnchanged => (invite = bind[pr][3] /\ reg[x] = bind[pr][4]))
       THEN /\ reg' = [reg EXCEPT ![x] = role]
            /\ invite' = IF x = "p" THEN "none" ELSE invite
            /\ deposed' = (deposed \/ epoch[pr] < fence)
       ELSE UNCHANGED <<reg, invite, deposed>>
  /\ bind' = [bind EXCEPT ![pr] = None]
  /\ UNCHANGED <<scenario, want, steps, idp, version, listed, pend, asof,
                 regress, lead, epoch, fence>>

\* ---- listing ------------------------------------------------------------------

Change ==
  /\ scenario = "listing" /\ version < MaxSteps /\ version < Len(Script)
  /\ idp' = Script[version + 1] /\ version' = version + 1
  /\ UNCHANGED <<scenario, want, invite, reg, steps, bind, listed, pend, asof,
                 regress, lead, epoch, fence, deposed>>

\* A process that believes it leads reads the member list and finds it
\* differs from the one the registry holds.
Poll(pr) ==
  /\ scenario = "listing" /\ epoch[pr] > 0 /\ pend[pr] = None
  /\ idp # listed
  /\ pend' = [pend EXCEPT ![pr] = <<idp, version, listed>>]
  /\ UNCHANGED <<scenario, want, invite, reg, steps, bind, idp, version, listed,
                 asof, regress, lead, epoch, fence, deposed>>

\* The leader reads the list and it is the one the registry holds.
Confirm ==
  /\ scenario = "listing" /\ lead # "none" /\ pend[lead] = None
  /\ idp = listed /\ asof < version
  /\ asof' = version
  /\ UNCHANGED <<scenario, want, invite, reg, steps, bind, idp, version, listed,
                 pend, regress, lead, epoch, fence, deposed>>

WriteList(pr) ==
  /\ pend[pr] # None
  /\ IF Fenced(pr) /\ (WriteIfUnchanged => listed = pend[pr][3])
       THEN /\ reg' = [reg EXCEPT !["p"] = pend[pr][1]]
            /\ listed' = pend[pr][1]
            /\ regress' = (regress \/ pend[pr][2] < asof)
            /\ asof' = pend[pr][2]
            /\ deposed' = (deposed \/ epoch[pr] < fence)
       ELSE UNCHANGED <<reg, listed, regress, asof, deposed>>
  /\ pend' = [pend EXCEPT ![pr] = None]
  /\ UNCHANGED <<scenario, want, invite, steps, bind, idp, version, lead, epoch,
                 fence>>

\* ---- leader -------------------------------------------------------------------

\* The leader stops (crash or long pause); its pending reads stay with it.
Stop ==
  /\ lead # "none" /\ fence < MaxEpoch
  /\ lead' = "none"
  /\ UNCHANGED <<scenario, want, invite, reg, steps, bind, idp, version, listed,
                 pend, asof, regress, epoch, fence, deposed>>

Takeover(q) ==
  /\ lead = "none" /\ epoch[q] < fence
  /\ lead' = q /\ epoch' = [epoch EXCEPT ![q] = fence + 1] /\ fence' = fence + 1
  /\ UNCHANGED <<scenario, want, invite, reg, steps, bind, idp, version, listed,
                 pend, asof, regress, deposed>>

Next ==
  \/ AdminRemove \/ Change \/ Confirm \/ Stop
  \/ \E r \in Roles : AdminInvite(r) \/ AdminSetRole(r)
  \/ \E p \in Procs : BindWrite(p) \/ Poll(p) \/ WriteList(p) \/ Takeover(p)
  \/ \E p \in Procs, x \in People : BindRead(p, x)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ reg \in [People -> Roles \cup {"none", "removed"}]
  /\ invite \in Roles \cup {"none"}
  /\ lead \in Procs \cup {"none"}

\* Roster: a person is a member only with the role the admin last gave them,
\* a pending invite is the admin's last word, and nobody uninvited gets in.
RosterFollowsAdmin ==
  scenario = "roster" =>
    /\ (reg["p"] \in Roles => reg["p"] = want)
    /\ (invite # "none" => invite = want)
    /\ reg["q"] \notin Roles

\* Listing: the registry never goes back to a member list older than one it
\* was already known to agree with.
ListingNeverRegresses == ~regress

\* No write from a process below the store's fence lands.
NoDeposedWrite == ~deposed

Constraint == ControlScope
================================================================================
