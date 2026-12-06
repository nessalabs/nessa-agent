---------------------------- MODULE DeploymentSecrets ----------------------------
EXTENDS Naturals

CONSTANTS Old, New, None

Cas == TRUE          \* FALSE: a write lands whatever revision the row is at
Fencing == TRUE      \* FALSE: a write below the fence lands
Fresh == TRUE        \* FALSE: a row made again starts at revision 1 again
AdoptStored == TRUE  \* FALSE: a caller that lost the create signs with the key it made

Callers == Old \cup New
Epoch(c) == IF c \in New THEN 2 ELSE 1

VARIABLES fence, row, rev, last, pc, seenRev, seenRow, signs, changes, lost, zombie, staleCreate, staleReplace

vars == <<fence, row, rev, last, pc, seenRev, seenRow, signs, changes, lost, zombie, staleCreate, staleReplace>>

ControlScope == last <= 3 /\ changes <= 1

TypeOK ==
  /\ fence \in 1..2
  /\ row \in Callers \cup {None}
  /\ rev \in Nat
  /\ last \in Nat
  /\ pc \in [Callers -> {"idle", "loaded", "out"}]
  /\ seenRev \in [Callers -> Nat]
  /\ seenRow \in [Callers -> Callers \cup {None}]
  /\ signs \in [Callers -> Callers \cup {None}]
  /\ changes \in Nat
  /\ lost \in BOOLEAN
  /\ zombie \in BOOLEAN
  /\ staleCreate \in BOOLEAN
  /\ staleReplace \in BOOLEAN

Init ==
  /\ fence = 1
  /\ row = None
  /\ rev = 0
  /\ last = 0
  /\ pc = [c \in Callers |-> "idle"]
  /\ seenRev = [c \in Callers |-> 0]
  /\ seenRow = [c \in Callers |-> None]
  /\ signs = [c \in Callers |-> None]
  /\ changes = 0
  /\ lost = FALSE
  /\ zombie = FALSE
  /\ staleCreate = FALSE
  /\ staleReplace = FALSE

Raise ==
  /\ fence = 1
  /\ fence' = 2
  /\ UNCHANGED <<row, rev, last, pc, seenRev, seenRow, signs, changes, lost, zombie, staleCreate, staleReplace>>

Opened(c) == Epoch(c) <= fence
Forget(c) ==
  /\ seenRev' = [seenRev EXCEPT ![c] = 0]
  /\ seenRow' = [seenRow EXCEPT ![c] = None]

Load(c) ==
  /\ pc[c] = "idle" /\ Opened(c)
  /\ pc' = [pc EXCEPT ![c] = "loaded"]
  /\ seenRev' = [seenRev EXCEPT ![c] = rev]
  /\ seenRow' = [seenRow EXCEPT ![c] = row]
  /\ UNCHANGED <<fence, row, rev, last, signs, changes, lost, zombie, staleCreate, staleReplace>>

Adopt(c) ==
  /\ pc[c] = "loaded" /\ seenRow[c] # None
  /\ pc' = [pc EXCEPT ![c] = "idle"]
  /\ signs' = IF changes = 0 THEN [signs EXCEPT ![c] = seenRow[c]] ELSE signs
  /\ Forget(c)
  /\ UNCHANGED <<fence, row, rev, last, changes, lost, zombie, staleCreate, staleReplace>>

Deposed(c) == Fencing /\ Epoch(c) < fence
Matches(c) == ~Cas \/ rev = seenRev[c]
NextRev == IF Fresh THEN last + 1 ELSE IF row = None THEN 1 ELSE rev + 1

Refuse(c) ==
  /\ pc[c] = "loaded"
  /\ IF Deposed(c)
       THEN /\ pc' = [pc EXCEPT ![c] = "out"]
            /\ UNCHANGED <<staleCreate, staleReplace>>
            /\ signs' = [signs EXCEPT ![c] = None]
       ELSE /\ ~Matches(c)
            /\ pc' = [pc EXCEPT ![c] = "idle"]
            /\ staleCreate' = (staleCreate \/ seenRow[c] = None)
            /\ staleReplace' = (staleReplace \/ seenRow[c] # None)
            /\ signs' = IF AdoptStored \/ seenRow[c] # None \/ changes > 0 THEN signs ELSE [signs EXCEPT ![c] = c]
  /\ Forget(c)
  /\ UNCHANGED <<fence, row, rev, last, changes, lost, zombie>>

Land(c, value) ==
  /\ pc[c] = "loaded" /\ ~Deposed(c) /\ Matches(c)
  /\ row' = value
  /\ rev' = IF value = None THEN 0 ELSE NextRev
  /\ last' = last + 1
  /\ lost' = (lost \/ seenRow[c] # row)
  /\ zombie' = (zombie \/ Epoch(c) < fence)
  /\ pc' = [pc EXCEPT ![c] = "idle"]
  /\ Forget(c)
  /\ UNCHANGED <<fence, staleCreate, staleReplace>>

Create(c) ==
  /\ seenRow[c] = None
  /\ Land(c, c)
  /\ signs' = IF changes = 0 THEN [signs EXCEPT ![c] = c] ELSE signs
  /\ UNCHANGED changes

Replace(c) ==
  /\ c \in New /\ seenRow[c] # None
  /\ Land(c, c)
  /\ changes' = changes + 1
  /\ signs' = [k \in Callers |-> None]

Remove(c) ==
  /\ c \in New /\ seenRow[c] # None
  /\ Land(c, None)
  /\ changes' = changes + 1
  /\ signs' = [k \in Callers |-> None]

Next ==
  \/ Raise
  \/ \E c \in Callers : Load(c) \/ Adopt(c) \/ Refuse(c) \/ Create(c) \/ Replace(c) \/ Remove(c)

Spec == Init /\ [][Next]_vars

NoLostUpdate == ~lost

DeposedNeverWrites == ~zombie

OneSigner == changes = 0 => \A c \in Callers : signs[c] # None => signs[c] = row

Witness == TRUE
=============================================================================
