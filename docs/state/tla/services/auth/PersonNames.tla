---------------- MODULE PersonNames ----------------
EXTENDS Naturals, FiniteSets, Sequences
\* Finite safety abstraction of people's display names in one organization,
\* as nessa-auth's registry owns them. "a" is an admin, named at bootstrap;
\* "p" is a member, not registered yet. Only an admin registers a person,
\* giving their name, and only an admin renames anyone, themselves included.
\* A rename names the registry revision it was read at and is refused when
\* the registry moved since. A name travels inside the people answers the
\* windows already read in order (TeamMembers, ShareDialog), so how a window
\* drops an older answer is theirs and not modelled again here.

People == {"a", "p"}
Admins == {"a"}
Names == {"n1", "n2"}
None == "none"
MaxRev == 3
NoBase == MaxRev + 1

VARIABLES name, rev, hist, base, done, lost

vars == <<name, rev, hist, base, done, lost>>

Registered == {x \in People : name[x] # None}

TypeOK ==
  /\ name \in [People -> Names \cup {None}]
  /\ rev \in 0..MaxRev
  /\ base \in [People -> 0..NoBase]

Init ==
  /\ name = [x \in People |-> IF x = "a" THEN "n1" ELSE None]
  /\ rev = 0
  /\ hist = <<[x \in People |-> IF x = "a" THEN "n1" ELSE None]>>
  /\ base = [x \in People |-> NoBase]
  /\ done = FALSE
  /\ lost = FALSE

Commit(actor, next) ==
  /\ rev < MaxRev
  /\ name' = next
  /\ rev' = rev + 1
  /\ hist' = Append(hist, next)
  /\ done' = (done \/ actor \notin Admins)

Register(actor, x, n) ==
  /\ actor \in Admins
  /\ name[x] = None
  /\ Commit(actor, [name EXCEPT ![x] = n])
  /\ UNCHANGED <<base, lost>>

BeginRename(actor) ==
  /\ base[actor] = NoBase
  /\ base' = [base EXCEPT ![actor] = rev]
  /\ UNCHANGED <<name, rev, hist, done, lost>>

Rename(actor, x, n) ==
  /\ base[actor] # NoBase
  /\ base' = [base EXCEPT ![actor] = NoBase]
  /\ IF actor \in Admins /\ base[actor] = rev /\ x \in Registered
       THEN /\ Commit(actor, [name EXCEPT ![x] = n])
            /\ lost' = (lost \/ base[actor] # rev)
       ELSE UNCHANGED <<name, rev, hist, done, lost>>

Next ==
  \/ \E actor \in People, x \in People, n \in Names : Register(actor, x, n)
  \/ \E actor \in People : BeginRename(actor)
  \/ \E actor \in People, x \in People, n \in Names : Rename(actor, x, n)

Spec == Init /\ [][Next]_vars

OnlyAdminsName == ~done

NamedStayNamed == \A i \in 1..Len(hist) : \A j \in i..Len(hist) :
  \A x \in People : hist[i][x] # None => hist[j][x] # None

NoLostEdit == ~lost
=============================================================================
