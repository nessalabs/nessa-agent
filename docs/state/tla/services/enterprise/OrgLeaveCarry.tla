---- MODULE OrgLeaveCarry ------------------------------------------------------
\* Enterprise layer, E2: who a finished leave carries into the organization's
\* new enterprise of one. The organization binds people at the enterprise at
\* their first sign-in (the authority commits, then the organization learns
\* the answer and adds the member), adds people the enterprise already knows
\* from its directory without a bind, drops members, and publishes its
\* membership. It leaves by its own admin's request, carrying a publication of
\* its membership as of that moment, or an enterprise admin removes it. While
\* Leaving it may still bind and publish. The authority finishes the leave:
\* the new enterprise of one holds every person the organization bound in this
\* enterprise, every member it handed over with its leave or while Leaving,
\* and every member of its last publication. A publication while Leaving only
\* adds to what is carried: a later one never takes back an earlier one.
EXTENDS FiniteSets, TLC

CONSTANTS People, Known, None

\* Design choices; a negative control is one edit.
TrackBinds == TRUE              \* FALSE: the authority forgets which organization bound a person
LeaveCarriesPublication == TRUE \* FALSE: an organization's own leave carries no publication
HandoverAddsOnly == TRUE        \* FALSE: a later publication while Leaving takes back an earlier one

VARIABLES
  st,         \* "Joined", "Leaving" or "Left"         owner: the enterprise's store
  bound,      \* people this organization bound          owner: the enterprise's store
  kept,       \* people the finished leave must carry     owner: the enterprise's store
  inflight,   \* binds committed, answer not yet back    owner: the network
  members,    \* the organization's members with an id   owner: the organization registry
  published,  \* members of the kept publication         owner: the enterprise's store
  carried,    \* people the new enterprise of one holds  owner: the new enterprise of one
  own,        \* ghost: the leave was the organization's own
  atLeave,    \* ghost: members when the organization asked to leave
  handed      \* ghost: members of the newest publication handed over while Leaving

vars == <<st, bound, kept, inflight, members, published, carried, own, atLeave, handed>>

Ids == People \cup Known

Init ==
  /\ st = "Joined"
  /\ bound = {}
  /\ kept = {}
  /\ inflight = {}
  /\ members = {}
  /\ published = {}
  /\ carried = None
  /\ own = FALSE
  /\ atLeave = {}
  /\ handed = {}

Held == st \in {"Joined", "Leaving"}

\* A first sign-in at this organization: the authority binds the person.
BindCommit(p) ==
  /\ Held
  /\ p \notin bound /\ p \notin members
  /\ bound' = bound \cup {p}
  /\ kept' = IF TrackBinds THEN kept \cup {p} ELSE kept
  /\ inflight' = inflight \cup {p}
  /\ UNCHANGED <<st, members, published, carried, own, atLeave, handed>>

\* The answer reaches the organization, which adds the member.
BindAck(p) ==
  /\ p \in inflight
  /\ inflight' = inflight \ {p}
  /\ members' = members \cup {p}
  /\ UNCHANGED <<st, bound, kept, published, carried, own, atLeave, handed>>

\* An organization admin adds a person the enterprise already knows, picked
\* from the directory; no bind happens.
AddKnown(p) ==
  /\ Held
  /\ p \in Known /\ p \notin members
  /\ members' = members \cup {p}
  /\ UNCHANGED <<st, bound, kept, inflight, published, carried, own, atLeave, handed>>

Drop(p) ==
  /\ p \in members
  /\ members' = members \ {p}
  /\ UNCHANGED <<st, bound, kept, inflight, published, carried, own, atLeave, handed>>

Publish ==
  /\ st \in {"Joined", "Leaving"}
  /\ published # members
  /\ published' = members
  /\ handed' = IF st = "Leaving" THEN handed \cup members ELSE handed
  /\ kept' = IF st = "Leaving" /\ HandoverAddsOnly THEN kept \cup members ELSE kept
  /\ UNCHANGED <<st, bound, inflight, members, carried, own, atLeave>>

\* The organization's own admin leaves, carrying its membership as of now.
Leave ==
  /\ st = "Joined"
  /\ st' = "Leaving"
  /\ published' = IF LeaveCarriesPublication THEN members ELSE published
  /\ kept' = IF LeaveCarriesPublication THEN kept \cup members ELSE kept
  /\ own' = TRUE
  /\ atLeave' = members
  /\ UNCHANGED <<bound, inflight, members, carried, handed>>

\* An enterprise admin removes the organization; nothing is handed over.
Remove ==
  /\ st = "Joined"
  /\ st' = "Leaving"
  /\ UNCHANGED <<bound, kept, inflight, members, published, carried, own, atLeave, handed>>

\* The authority finishes the leave and makes the enterprise of one.
Finish ==
  /\ st = "Leaving"
  /\ st' = "Left"
  /\ carried' = published \cup kept
  /\ UNCHANGED <<bound, kept, inflight, members, published, own, atLeave, handed>>

\* ---- rules ----

\* Every person this organization bound in the enterprise keeps their record
\* in its new enterprise of one, so their id is never minted again.
KeepsEveryoneBound == st = "Left" => bound \subseteq carried

\* An organization's own leave carries everyone who was its member when it
\* asked to leave.
OwnLeaveKeepsMembers == st = "Left" /\ own => atLeave \subseteq carried

\* Every membership the organization hands over while Leaving is carried,
\* even when a later publication no longer lists the person.
HandedOverKept == st = "Left" => handed \subseteq carried

TypeOK ==
  /\ st \in {"Joined", "Leaving", "Left"}
  /\ bound \subseteq People /\ kept \subseteq Ids /\ inflight \subseteq bound
  /\ members \subseteq Ids /\ published \subseteq Ids
  /\ carried = None \/ carried \subseteq Ids
  /\ own \in BOOLEAN /\ atLeave \subseteq Ids /\ handed \subseteq Ids

Healthy == KeepsEveryoneBound /\ OwnLeaveKeepsMembers /\ HandedOverKept

Next ==
  /\ Healthy
  /\ \/ \E p \in People : BindCommit(p) \/ BindAck(p)
     \/ \E p \in Known : AddKnown(p)
     \/ \E p \in Ids : Drop(p)
     \/ Publish \/ Leave \/ Remove \/ Finish

Spec == Init /\ [][Next]_vars

\* Witnesses (each must be breakable).
NoFinish == st # "Left"
NoBindWhileLeaving == ~(st = "Leaving" /\ inflight # {})
NoKnownAdded == ~(st = "Left" /\ Known \cap carried # {})
NoRemovalHandover == ~(st = "Left" /\ ~own /\ handed # {})
NoExtraCarried == ~(st = "Left" /\ carried \ members # {})

Witness == TRUE
=============================================================================
