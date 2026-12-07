---- MODULE EnterpriseOrgSet ---------------------------------------------------
\* Enterprise layer, E0: the set of organizations an enterprise holds. Each
\* enterprise keeps one row per organization (None, Invited, Joined, Leaving,
\* Left) under one revision sequence. Every organization starts alone, in an
\* enterprise of one (`solo`). An enterprise admin issues an invite; the
\* organization's admin signs an acceptance that names that invite and the
\* enterprise the organization is in as it signs (`gen`: which of its own
\* enterprises of one); the store joins the organization when it is shown
\* that acceptance, and the enterprise of one ends. A joined organization
\* leaves by its own admin's request or by an enterprise admin removing it,
\* passes through Leaving while its shares are ended, and ends at Left, at
\* once alone again in a new enterprise of one. Two admins write at once:
\* each reads an enterprise's revision, then writes against the revision it
\* read. An invite is issued at most once per enterprise and organization.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS Ents, Orgs, Writers, Quick, None, MaxBehind

\* Design choices; a negative control is one edit.
CheckRevision == TRUE        \* FALSE: a change commits over a revision its writer never read
CountUp == TRUE              \* FALSE: a restored backup puts back an older revision number
CheckOrgFree == TRUE         \* FALSE: an organization joins while another enterprise still holds it
JoinNeedsInvite == TRUE      \* FALSE: an acceptance of another enterprise's invite joins this one
JoinNeedsAcceptance == TRUE  \* FALSE: an enterprise admin joins an organization that never accepted
ProofNamesOrg == TRUE        \* FALSE: an acceptance signed with another organization's key is taken
InviteSingleUse == TRUE      \* FALSE: an acceptance that was already used joins the organization again
AcceptanceCurrent == TRUE    \* FALSE: an acceptance signed before the organization last moved still joins
SoloOnLeave == TRUE          \* FALSE: an organization that left is in no enterprise

VARIABLES
  st,      \* [Ents -> [Orgs -> status]]          owner: each enterprise's store
  rev,     \* [Ents -> revision]                  owner: each enterprise's store
  acc,     \* signed acceptances <<e, o, gen>>    owner: each organization's admin
  solo,    \* [Orgs -> in its own enterprise of one] owner: that enterprise of one
  gen,     \* [Orgs -> which enterprise of one]  owner: the organization
  seen,    \* [Writers -> None or [e, r]]         owner: each writer (what it read)
  issued,  \* ghost: invites an enterprise admin issued
  uses,    \* ghost: [Ents -> [Orgs -> times the invite joined the organization]]
  peak,    \* ghost: [Ents -> highest revision ever committed]
  lost,    \* ghost: a change committed over a revision its writer had not read
  reused   \* ghost: a join used an acceptance signed before the org last moved

vars == <<st, rev, acc, solo, gen, seen, issued, uses, peak, lost, reused>>

Sym == Permutations(Ents) \cup Permutations(Orgs)

Held(o) == {e \in Ents : st[e][o] \in {"Joined", "Leaving"}}
Free(o) == Held(o) = {}

\* The quick admin reads and writes with nothing in between. A writer in
\* Writers keeps what it read while others commit.
Admins == Writers \cup {Quick}
Reads(w, e) == IF w = Quick THEN TRUE ELSE seen[w] # None /\ seen[w].e = e
SeenRev(w, e) == IF w = Quick THEN rev[e] ELSE seen[w].r

Init ==
  /\ st = [e \in Ents |-> [o \in Orgs |-> "None"]]
  /\ rev = [e \in Ents |-> 0]
  /\ acc = {}
  /\ solo = [o \in Orgs |-> TRUE]
  /\ gen = [o \in Orgs |-> 0]
  /\ seen = [w \in Writers |-> None]
  /\ issued = {}
  /\ uses = [e \in Ents |-> [o \in Orgs |-> 0]]
  /\ peak = [e \in Ents |-> 0]
  /\ lost = FALSE
  /\ reused = FALSE

\* The slow admin reads only in an enterprise's first revisions, where an
\* invite, a join and a leave can already race; this keeps the model small.
SlowReadsBelow == 3

Read(w, e) ==
  /\ seen[w] = None /\ rev[e] < SlowReadsBelow
  /\ seen' = [seen EXCEPT ![w] = [e |-> e, r |-> rev[e]]]
  /\ UNCHANGED <<st, rev, acc, solo, gen, issued, uses, peak, lost, reused>>

\* The store refuses a write against a revision that is no longer the stored
\* one. The writer reads again.
Conflict(w) ==
  /\ CheckRevision
  /\ seen[w] # None /\ seen[w].r # rev[seen[w].e]
  /\ seen' = [seen EXCEPT ![w] = None]
  /\ UNCHANGED <<st, rev, acc, solo, gen, issued, uses, peak, lost, reused>>

\* One commit: the row changes and the enterprise's revision goes up by one.
Commit(w, e, o, next) ==
  /\ Reads(w, e)
  /\ \A x \in Writers \ {w} :
       seen[x] # None /\ seen[x].e = e => rev[e] - seen[x].r < MaxBehind
  /\ CheckRevision => SeenRev(w, e) = rev[e]
  /\ st' = [st EXCEPT ![e][o] = next]
  /\ rev' = [rev EXCEPT ![e] = @ + 1]
  /\ peak' = [peak EXCEPT ![e] = IF rev[e] + 1 > @ THEN rev[e] + 1 ELSE @]
  /\ lost' = (lost \/ SeenRev(w, e) # rev[e])
  /\ seen' = [x \in Writers |-> IF x = w THEN None ELSE seen[x]]

\* An enterprise admin invites an organization.
Invite(w, e, o) ==
  /\ st[e][o] = "None" /\ <<e, o>> \notin issued
  /\ Commit(w, e, o, "Invited")
  /\ issued' = issued \cup {<<e, o>>}
  /\ UNCHANGED <<acc, solo, gen, uses, reused>>

\* The organization's admin signs one acceptance for the invite it was sent,
\* while the organization is alone, naming that enterprise of one. An
\* organization in a larger enterprise leaves first. The signed acceptance
\* can be shown to the store any number of times.
Accept(e, o) ==
  /\ st[e][o] = "Invited"
  /\ solo[o]
  /\ ~\E g \in 0..Cardinality(Ents) : <<e, o, g>> \in acc
  /\ acc' = acc \cup {<<e, o, gen[o]>>}
  /\ UNCHANGED <<st, rev, solo, gen, seen, issued, uses, peak, lost, reused>>

\* The acceptances the store would take for organization o.
Proofs(e, o) ==
  {a \in acc : /\ ProofNamesOrg => a[2] = o
               /\ AcceptanceCurrent => a[3] = gen[o]
               /\ JoinNeedsInvite => a[1] = e}

Accepted(e, o) == ~JoinNeedsAcceptance \/ Proofs(e, o) # {}

InviteOpen(e, o) ==
  \/ st[e][o] = "Invited"
  \/ ~JoinNeedsInvite /\ st[e][o] = "None"
  \/ ~InviteSingleUse /\ st[e][o] \in {"Leaving", "Left"}

\* The store joins the organization when it is shown the acceptance. The
\* organization's enterprise of one ends in the same step.
Join(w, e, o) ==
  /\ InviteOpen(e, o)
  /\ Accepted(e, o)
  /\ CheckOrgFree => Held(o) \subseteq {e}
  /\ Commit(w, e, o, "Joined")
  /\ uses' = [uses EXCEPT ![e][o] = @ + 1]
  /\ solo' = [solo EXCEPT ![o] = FALSE]
  /\ reused' = (reused \/ (JoinNeedsAcceptance /\ \A a \in Proofs(e, o) : a[3] # gen[o]))
  /\ UNCHANGED <<acc, gen, issued>>

\* The organization's admin asks to leave.
Leave(w, e, o) ==
  /\ st[e][o] = "Joined"
  /\ Commit(w, e, o, "Leaving")
  /\ UNCHANGED <<acc, solo, gen, issued, uses, reused>>

\* An enterprise admin removes a joined organization.
Remove(w, e, o) ==
  /\ st[e][o] = "Joined"
  /\ Commit(w, e, o, "Leaving")
  /\ UNCHANGED <<acc, solo, gen, issued, uses, reused>>

\* The organization's shares have ended; the enterprise records that it left.
\* In the same step the organization is alone in a new enterprise of one.
Finish(w, e, o) ==
  /\ st[e][o] = "Leaving"
  /\ Commit(w, e, o, "Left")
  /\ solo' = [solo EXCEPT ![o] = SoloOnLeave]
  /\ gen' = [gen EXCEPT ![o] = @ + 1]
  /\ UNCHANGED <<acc, issued, uses, reused>>

\* Only when CountUp is off: a restore puts revision 1 back to 0.
Restore(e) ==
  /\ ~CountUp
  /\ rev[e] = 1
  /\ rev' = [rev EXCEPT ![e] = @ - 1]
  /\ UNCHANGED <<st, acc, solo, gen, seen, issued, uses, peak, lost, reused>>

\* ---- rules ----

\* An organization is Joined or Leaving in at most one enterprise.
OneEnterprisePerOrg == \A o \in Orgs : Cardinality(Held(o)) <= 1

\* Every organization is in exactly one enterprise: Joined in exactly one
\* (its own enterprise of one counts), or, during Leaving, Leaving in exactly
\* one and Joined in none.
EveryOrgInOneEnterprise ==
  \A o \in Orgs : Cardinality(Held(o)) + (IF solo[o] THEN 1 ELSE 0) = 1

\* An organization is joined only after an enterprise admin invited it and
\* its own admin accepted that same invite.
JoinNeedsBothSides ==
  \A e \in Ents, o \in Orgs :
    st[e][o] \in {"Joined", "Leaving", "Left"} =>
      <<e, o>> \in issued /\ \E g \in 0..Cardinality(Ents) : <<e, o, g>> \in acc

\* An acceptance joins only from the enterprise the organization was in when
\* its admin signed it. It never carries over a move.
AcceptanceNotReused == ~reused

\* An enterprise's revision is the highest it ever committed.
RevisionNeverLowered == \A e \in Ents : rev[e] = peak[e]

\* No change commits over a revision its writer did not read.
NoLostUpdate == ~lost

\* An invite joins its organization at most once.
InviteUsedOnce == \A e \in Ents, o \in Orgs : uses[e][o] <= 1

TypeOK ==
  /\ \A e \in Ents, o \in Orgs :
       st[e][o] \in {"None", "Invited", "Joined", "Leaving", "Left"}
  /\ \A e \in Ents : rev[e] \in 0..(4 * Cardinality(Orgs)) /\ peak[e] \in 0..(4 * Cardinality(Orgs))
  /\ acc \subseteq Ents \X Orgs \X (0..Cardinality(Ents))
  /\ solo \in [Orgs -> BOOLEAN] /\ gen \in [Orgs -> 0..Cardinality(Ents)]
  /\ issued \subseteq Ents \X Orgs
  /\ \A w \in Writers :
       seen[w] = None \/ (seen[w].e \in Ents /\ seen[w].r \in 0..rev[seen[w].e])
  /\ lost \in BOOLEAN /\ reused \in BOOLEAN

\* A broken model stops growing.
Healthy ==
  /\ OneEnterprisePerOrg /\ JoinNeedsBothSides /\ RevisionNeverLowered
  /\ NoLostUpdate /\ InviteUsedOnce /\ EveryOrgInOneEnterprise
  /\ AcceptanceNotReused

Next ==
  /\ Healthy
  /\ \/ \E w \in Writers, e \in Ents : Read(w, e)
     \/ \E w \in Writers : Conflict(w)
     \/ \E e \in Ents, o \in Orgs : Accept(e, o)
     \/ \E w \in Admins, e \in Ents, o \in Orgs :
          Invite(w, e, o) \/ Leave(w, e, o) \/ Remove(w, e, o)
     \/ \E e \in Ents, o \in Orgs : Join(Quick, e, o) \/ Finish(Quick, e, o)
     \/ \E e \in Ents : Restore(e)

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoJoin == \A e \in Ents, o \in Orgs : st[e][o] # "Joined"
NoLeft == \A e \in Ents, o \in Orgs : st[e][o] # "Left"
NoMove == \A o \in Orgs : ~\E e, f \in Ents : st[e][o] = "Left" /\ st[f][o] = "Joined"
NoTwoOrgs == \A e \in Ents : ~\A o \in Orgs : st[e][o] = "Joined"
NoStaleWriter == \A w \in Writers : seen[w] = None \/ seen[w].r = rev[seen[w].e]
NoWaitForOther ==
  \A e \in Ents, o \in Orgs :
    ~(st[e][o] = "Invited" /\ <<e, o, gen[o]>> \in acc /\ ~(Held(o) \subseteq {e}))
NoStaleAcceptance ==
  \A e \in Ents, o \in Orgs :
    ~(st[e][o] = "Invited" /\ solo[o] /\ \E g \in 0..(gen[o] - 1) : <<e, o, g>> \in acc)
NoSoloAgain == \A o \in Orgs : ~(solo[o] /\ gen[o] > 0)
NoTwoInvites == \A o \in Orgs : ~\A e \in Ents : st[e][o] = "Invited"

Witness == TRUE
=============================================================================
