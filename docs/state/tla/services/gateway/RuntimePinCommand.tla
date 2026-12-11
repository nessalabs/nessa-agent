------------------------- MODULE RuntimePinCommand -------------------------
\* agents.setExecutablePath for one agent, two commands at once (P1-U).
\* Each command validates its path through HostRuntimes, stores the pin in
\* launch-sources.json (requested record, file replaced, outcome record), and
\* calls HostRuntimes::after_pin_change. The file can be replaced and then
\* fail its directory sync, and the outcome record can fail: both answer an
\* error while the new pin is in place. HostRuntimes probes with the pin
\* stored when the probe starts, and publishes only answers of the current
\* generation. A path that fails validation is never stored. Every attempt
\* that reached the store calls after_pin_change, whether or not it wrote;
\* only a request id reused for another setting ends before the store.
EXTENDS Naturals, FiniteSets

BumpOnError == TRUE     \* FALSE: after_pin_change is called only when the command answers success
ProbeReadsStore == TRUE \* FALSE: after_pin_change hands the probe the command's own path, not the stored pin
ValidateFirst == TRUE   \* FALSE: an invalid path is stored and refused afterwards
GenCheck == TRUE        \* FALSE: a probe answer is published though a newer generation began

Commands == {"c1", "c2"}
Paths == [c1 |-> "P1", c2 |-> "Bad"]
PathsB == [c1 |-> "P1", c2 |-> "P2"]
Valid(p) == p # "Bad"

VARIABLES pc, path, stored, gen, dirty, handed, probes, pub, faults
vars == <<pc, path, stored, gen, dirty, handed, probes, pub, faults>>

Init ==
  /\ pc = [c \in Commands |-> "validate"]
  /\ path \in {Paths, PathsB}
  /\ stored = "none" /\ gen = 0 /\ dirty = FALSE /\ handed = "none"
  /\ probes = {} /\ pub = "none" /\ faults = 0

ControlScope == faults <= 1 /\ Cardinality(probes) <= 2

Bump(p) == gen' = gen + 1 /\ dirty' = TRUE /\ handed' = p

Validate(c) ==
  /\ pc[c] = "validate"
  /\ IF Valid(path[c]) \/ ~ValidateFirst
       THEN pc' = [pc EXCEPT ![c] = "store"]
       ELSE pc' = [pc EXCEPT ![c] = "done"]
  /\ UNCHANGED <<path, stored, gen, dirty, handed, probes, pub, faults>>

StoreFails(c) ==
  /\ pc[c] = "store" /\ pc' = [pc EXCEPT ![c] = "failedBeforeWrite"] /\ faults' = faults + 1
  /\ UNCHANGED <<path, stored, gen, dirty, handed, probes, pub>>

Store(c) ==
  /\ pc[c] = "store" /\ stored' = path[c]
  /\ pc' = [pc EXCEPT ![c] = IF Valid(path[c]) THEN "outcome" ELSE "refused"]
  /\ UNCHANGED <<path, gen, dirty, handed, probes, pub, faults>>

StoredButFails(c) ==
  /\ pc[c] = "store" /\ stored' = path[c] /\ faults' = faults + 1
  /\ pc' = [pc EXCEPT ![c] = "failedAfterWrite"]
  /\ UNCHANGED <<path, gen, dirty, handed, probes, pub>>

Outcome(c) ==
  /\ pc[c] = "outcome" /\ pc' = [pc EXCEPT ![c] = "after"]
  /\ UNCHANGED <<path, stored, gen, dirty, handed, probes, pub, faults>>

AfterPin(c) ==
  /\ \/ pc[c] = "after"
     \/ pc[c] \in {"failedBeforeWrite", "failedAfterWrite", "refused"} /\ BumpOnError
  /\ pc' = [pc EXCEPT ![c] = "done"]
  /\ Bump(path[c])
  /\ UNCHANGED <<path, stored, probes, pub, faults>>

GiveUp(c) ==
  /\ pc[c] \in {"failedBeforeWrite", "failedAfterWrite", "refused"} /\ ~BumpOnError
  /\ pc' = [pc EXCEPT ![c] = "done"]
  /\ UNCHANGED <<path, stored, gen, dirty, handed, probes, pub, faults>>

ProbeStart ==
  /\ dirty /\ dirty' = FALSE
  /\ probes' = probes \cup {<<IF ProbeReadsStore THEN stored ELSE handed, gen>>}
  /\ UNCHANGED <<pc, path, stored, gen, handed, pub, faults>>

ProbeEnd(r) ==
  /\ r \in probes /\ probes' = probes \ {r}
  /\ IF ~GenCheck \/ r[2] = gen THEN pub' = r[1] ELSE UNCHANGED pub
  /\ UNCHANGED <<pc, path, stored, gen, dirty, handed, faults>>

Next ==
  \/ \E c \in Commands :
       Validate(c) \/ StoreFails(c) \/ Store(c) \/ StoredButFails(c)
       \/ Outcome(c) \/ AfterPin(c) \/ GiveUp(c)
  \/ ProbeStart
  \/ \E r \in probes : ProbeEnd(r)
Spec == Init /\ [][Next]_vars

Settled == (\A c \in Commands : pc[c] = "done") /\ ~dirty /\ probes = {}

TypeOK == stored \in {"none", "P1", "P2", "Bad"} /\ gen \in Nat
PinSeen == Settled => pub = stored
NothingInvalidStored == stored # "Bad"
Witness == TRUE
=============================================================================
