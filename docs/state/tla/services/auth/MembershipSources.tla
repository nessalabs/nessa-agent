---- MODULE MembershipSources ---------------------------------------------------
\* Who may be a member of a hosted org gateway when the identity provider has
\* no ordered event feed (docs/state/services/auth/auth-membership-sources.md).
\* Two sources, checked as two scenarios against the same registry guards:
\*
\*   roster   Nessa keeps the member list. An admin invites an email with a
\*            role; the first sign-in whose token carries that verified email
\*            uses the invite up and becomes a member. The provider only says
\*            who a person is. Subjects "p" and "p2" both hold the invited
\*            email (p2 got the mailbox later).
\*   listing  The provider can only list its current members. The leader
\*            reads the list, and when it differs from the one the registry
\*            was last reconciled with, writes the whole list in one write.
\*            The provider plays "admin, gone, admin again", so the list
\*            returns to an earlier content. A sign-in never creates standing.
\*
\* Owners (one per fact):
\*   word     the admin: their last word for each subject that became a member.
\*   invite, reg, listed, fence
\*            the registry store: the waiting invite, each subject's standing,
\*            the list content last written, and its fence. A new leader
\*            raises the fence when it opens the store, before it reads or
\*            serves (Claim). Every write carries the writer's epoch and lands
\*            only if what it read still holds.
\*   idp, version, token
\*            the identity provider: p's membership there, how many times it
\*            changed, and whether it issued p a token that still verifies.
\*   lead, ready, epoch, bind, pend
\*            each process, for itself: whether it leads, whether it claimed
\*            the registry for its epoch, its epoch, and the reads behind its
\*            pending writes.
\*   Ghost: issued, used, twice (invites the admin made, the ones a subject
\*   was let in by, and whether one was used twice);
\*   asof (the provider version the registry was last known to agree
\*   with), regress (a list older than asof was written), deposed (a write by
\*   a process that no longer leads landed after the leader was ready), steps,
\*   lostAdmin (an admin's action left nobody an admin).
EXTENDS Naturals, Sequences

CONSTANTS
  MaxSteps,    \* admin actions (roster) or provider changes (listing)
  MaxEpoch     \* bound on leader changes

Procs == {"a", "b"}
Roles == {"admin", "member"}
People == {"p", "p2"}
Invited == {"p", "p2"}       \* the subjects whose verified email is the invited one

\* Design choices; a negative control is one edit
\* (scripts/state-docs/probes/membership-sources.mjs).
InviteRequired == TRUE        \* a token alone never makes a member
WriteIfUnchanged == TRUE      \* each registry write lands only if what it read still holds
InviteUsedUp == TRUE          \* letting a subject in uses the invite up
ClaimFirst == TRUE            \* a new leader raises the store's fence before it reads or serves
AdmitNeverCreates == TRUE     \* with a listing, a sign-in never creates standing
KeepAnAdmin == TRUE           \* the only admin is never removed or made a member

VARIABLES scenario, word, invite, reg, steps, bind, issued, used, twice,
          idp, version, token, listed, pend, asof, regress,
          lead, ready, epoch, fence, deposed, lostAdmin

vars == <<scenario, word, invite, reg, steps, bind, issued, used, twice, idp, version, token,
          listed, pend, asof, regress, lead, ready, epoch, fence, deposed, lostAdmin>>

Witness == TRUE
ControlScope == TRUE

None == <<"none">>
Script == <<"admin", "none", "admin">>

Init ==
  /\ scenario \in {"roster", "listing"}
  /\ word = [x \in People |-> "out"]
  /\ invite = None /\ steps = 0 /\ issued = 0 /\ used = {} /\ twice = FALSE
  /\ reg = [x \in People |-> "none"]
  /\ bind = [p \in Procs |-> None]
  /\ idp = "none" /\ version = 0 /\ token = "none" /\ listed = "none"
  /\ pend = [p \in Procs |-> None]
  /\ asof = 0 /\ regress = FALSE
  /\ lead = "a" /\ ready = TRUE
  /\ epoch = [p \in Procs |-> IF p = "a" THEN 1 ELSE 0]
  /\ fence = 1 /\ deposed = FALSE /\ lostAdmin = FALSE

Fenced(p) == epoch[p] >= fence
Serving == lead # "none" /\ ready
\* What a landed write by p does to the fence and the ghost.
Lands(p) ==
  /\ fence' = epoch[p]
  /\ deposed' = (deposed \/ (Serving /\ p # lead))

\* Whether taking x's admin role away would leave nobody an admin.
OnlyAdmin(x) == reg[x] = "admin" /\ \A y \in People \ {x} : reg[y] # "admin"

\* ---- roster -------------------------------------------------------------------

\* An admin's request is one registry write on the serving leader. Each
\* invite is a new one: it carries its own number.
AdminInvite(r) ==
  /\ scenario = "roster" /\ Serving /\ steps < MaxSteps
  /\ invite' = <<r, issued + 1>> /\ issued' = issued + 1 /\ steps' = steps + 1
  /\ UNCHANGED <<lostAdmin, used, twice, scenario, word, reg, bind, idp, version, token,
                 listed, pend, asof, regress, lead, ready, epoch, fence, deposed>>

AdminWithdraw ==
  /\ scenario = "roster" /\ Serving /\ steps < MaxSteps /\ invite # None
  /\ invite' = None /\ steps' = steps + 1
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, reg, bind, idp, version,
                 token, listed, pend, asof, regress, lead, ready, epoch, fence,
                 deposed>>

AdminRemove(x) ==
  /\ scenario = "roster" /\ Serving /\ steps < MaxSteps
  /\ reg[x] \in Roles
  /\ (KeepAnAdmin => ~OnlyAdmin(x))
  /\ lostAdmin' = (lostAdmin \/ OnlyAdmin(x))
  /\ reg' = [reg EXCEPT ![x] = "removed"] /\ word' = [word EXCEPT ![x] = "out"]
  /\ steps' = steps + 1
  /\ UNCHANGED <<issued, used, twice, scenario, invite, bind, idp, version, token,
                 listed, pend, asof, regress, lead, ready, epoch, fence, deposed>>

AdminSetRole(x, r) ==
  /\ scenario = "roster" /\ Serving /\ steps < MaxSteps
  /\ reg[x] \in Roles /\ reg[x] # r
  /\ (KeepAnAdmin => ~OnlyAdmin(x))
  /\ lostAdmin' = (lostAdmin \/ OnlyAdmin(x))
  /\ reg' = [reg EXCEPT ![x] = r] /\ word' = [word EXCEPT ![x] = r]
  /\ steps' = steps + 1
  /\ UNCHANGED <<issued, used, twice, scenario, invite, bind, idp, version, token,
                 listed, pend, asof, regress, lead, ready, epoch, fence, deposed>>

\* Restoring a removed person by their Nessa id: only from removed.
AdminRestore(x, r) ==
  /\ scenario = "roster" /\ Serving /\ steps < MaxSteps
  /\ reg[x] = "removed"
  /\ reg' = [reg EXCEPT ![x] = r] /\ word' = [word EXCEPT ![x] = r]
  /\ steps' = steps + 1
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, invite, bind, idp, version, token,
                 listed, pend, asof, regress, lead, ready, epoch, fence, deposed>>

InviteFor(x) == IF x \in Invited THEN invite ELSE None

\* A sign-in by a subject with no active standing: the leader reads the
\* invite their email matches, then writes the binding.
BindRead(pr, x) ==
  /\ scenario = "roster" /\ Serving /\ lead = pr /\ bind[pr] = None
  /\ reg[x] \notin Roles
  /\ LET seen == IF InviteRequired \/ InviteFor(x) # None
                   THEN InviteFor(x) ELSE <<"member", 0>>
     IN /\ seen # None
        /\ bind' = [bind EXCEPT ![pr] = <<x, seen, invite, reg[x]>>]
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, idp,
                 version, token, listed, pend, asof, regress, lead, ready, epoch,
                 fence, deposed>>

\* The ghost word is what the admin holds for that email when the write lands.
BindWrite(pr) ==
  /\ bind[pr] # None
  /\ LET x == bind[pr][1] role == bind[pr][2][1] gen == bind[pr][2][2] IN
     IF Fenced(pr) /\ (WriteIfUnchanged => (invite = bind[pr][3] /\ reg[x] = bind[pr][4]))
       THEN /\ reg' = [reg EXCEPT ![x] = role]
            /\ word' = [word EXCEPT ![x] = IF InviteFor(x) = None THEN "out" ELSE InviteFor(x)[1]]
            /\ invite' = IF x \in Invited /\ InviteUsedUp THEN None ELSE invite
            /\ twice' = (twice \/ (gen > 0 /\ gen \in used))
            /\ used' = IF gen > 0 THEN used \cup {gen} ELSE used
            /\ Lands(pr)
       ELSE UNCHANGED <<reg, word, invite, used, twice, fence, deposed>>
  /\ bind' = [bind EXCEPT ![pr] = None]
  /\ UNCHANGED <<lostAdmin, issued, scenario, steps, idp, version, token, listed, pend, asof,
                 regress, lead, ready, epoch>>

\* ---- listing ------------------------------------------------------------------

Change ==
  /\ scenario = "listing" /\ version < MaxSteps /\ version < Len(Script)
  /\ idp' = Script[version + 1] /\ version' = version + 1
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, token, listed,
                 pend, asof, regress, lead, ready, epoch, fence, deposed>>

\* The provider issues p a token; it keeps verifying after p is removed.
Issue ==
  /\ scenario = "listing" /\ token = "none" /\ idp \in Roles
  /\ token' = idp
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 listed, pend, asof, regress, lead, ready, epoch, fence, deposed>>

\* Only with AdmitNeverCreates = FALSE: a sign-in creates the unknown person.
AdmitCreates ==
  /\ ~AdmitNeverCreates
  /\ scenario = "listing" /\ Serving /\ token # "none" /\ reg["p"] = "none"
  /\ reg' = [reg EXCEPT !["p"] = token] /\ Lands(lead)
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, steps, bind, idp, version, token,
                 listed, pend, asof, regress, lead, ready, epoch>>

\* A process that believes it leads reads the member list and finds it
\* differs from the one the registry holds. The leader reads only after it
\* claimed the registry; a stopped leader may still read.
Poll(pr) ==
  /\ scenario = "listing" /\ epoch[pr] > 0 /\ pend[pr] = None
  /\ (pr = lead => ready)
  /\ idp # listed
  /\ pend' = [pend EXCEPT ![pr] = <<idp, version, listed>>]
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 token, listed, asof, regress, lead, ready, epoch, fence, deposed>>

\* The serving leader reads the list and it is the one the registry holds.
Confirm ==
  /\ scenario = "listing" /\ Serving /\ pend[lead] = None
  /\ idp = listed /\ asof < version
  /\ asof' = version
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 token, listed, pend, regress, lead, ready, epoch, fence, deposed>>

Standing(old, new) ==
  IF new \in Roles THEN new ELSE IF old = "none" THEN "none" ELSE "removed"

WriteList(pr) ==
  /\ pend[pr] # None
  /\ IF Fenced(pr) /\ (WriteIfUnchanged => listed = pend[pr][3])
       THEN /\ reg' = [reg EXCEPT !["p"] = Standing(reg["p"], pend[pr][1])]
            /\ listed' = pend[pr][1]
            /\ regress' = (regress \/ pend[pr][2] < asof)
            /\ asof' = pend[pr][2]
            /\ Lands(pr)
       ELSE UNCHANGED <<reg, listed, regress, asof, fence, deposed>>
  /\ pend' = [pend EXCEPT ![pr] = None]
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, steps, bind, idp, version, token,
                 lead, ready, epoch>>

\* ---- leader -------------------------------------------------------------------

\* The leader stops (crash or long pause); its pending reads stay with it.
Stop ==
  /\ lead # "none" /\ epoch[lead] < MaxEpoch
  /\ lead' = "none" /\ ready' = FALSE
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 token, listed, pend, asof, regress, epoch, fence, deposed>>

\* Another process takes the lease at the next epoch. The store's fence
\* moves when that process opens the store (Claim).
Takeover(q) ==
  /\ lead = "none" /\ epoch[q] = 0
  /\ lead' = q /\ epoch' = [epoch EXCEPT ![q] = MaxEpoch]
  /\ ready' = ~ClaimFirst
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 token, listed, pend, asof, regress, fence, deposed>>

\* The new leader opens the store, which raises the fence to its epoch, then
\* reads and serves.
Claim ==
  /\ lead # "none" /\ ~ready /\ Fenced(lead)
  /\ fence' = epoch[lead] /\ ready' = TRUE
  /\ UNCHANGED <<lostAdmin, issued, used, twice, scenario, word, invite, reg, steps, bind, idp, version,
                 token, listed, pend, asof, regress, lead, epoch, deposed>>

Next ==
  \/ AdminWithdraw \/ Change \/ Issue \/ AdmitCreates \/ Confirm \/ Stop \/ Claim
  \/ AdminInvite("member")
  \/ \E x \in Invited : AdminRemove(x)
  \/ \E x \in Invited, r \in Roles : AdminSetRole(x, r)
  \/ \E x \in Invited : AdminRestore(x, "member")
  \/ \E p \in Procs : BindWrite(p) \/ Poll(p) \/ WriteList(p) \/ Takeover(p)
  \/ \E p \in Procs, x \in People : BindRead(p, x)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ reg \in [People -> Roles \cup {"none", "removed"}]
  /\ invite = None \/ invite[1] \in Roles
  /\ lead \in Procs \cup {"none"}

\* Roster: a subject is a member only with the role the admin last held for
\* them (the invite that let them in, a role change or a restore) and has not
\* taken back since. With no waiting invite for their email nobody is let in.
RosterFollowsAdmin ==
  scenario = "roster" =>
    \A x \in People : reg[x] \in Roles => reg[x] = word[x]

\* Roster: one invite lets one subject in, once.
OneInviteOneMember == ~twice

\* Roster: once somebody is an admin, somebody always is. Only an admin's
\* own action takes an admin role away (a sign-in binds only a subject with
\* no active standing), and it is refused for the only admin.
RosterKeepsAnAdmin == ~lostAdmin

\* Listing: the registry's standing is exactly the list it last wrote.
RegistryIsTheList ==
  scenario = "listing" =>
    (reg["p"] \in Roles <=> listed \in Roles) /\ (reg["p"] \in Roles => reg["p"] = listed)

\* Listing: the registry never goes back to a member list older than one it
\* was already known to agree with.
ListingNeverRegresses == ~regress

\* No write from a process that no longer leads lands once the leader serves.
NoDeposedWrite == ~deposed

Constraint == ControlScope
================================================================================
