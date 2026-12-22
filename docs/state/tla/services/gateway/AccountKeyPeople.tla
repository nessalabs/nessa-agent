---- MODULE AccountKeyPeople ----
\* Whose key an artifact key is locked for, when the service that tells keys
\* is dishonest. One friend, two devices of the owner, and one artifact key.
\* The friend has the real key. The service can tell a fake one instead, and
\* can show a device any list that was ever signed.
\* The first time a person shares on a device, that device has only the
\* service's word. From then on it keeps the key it was told, until the person
\* compares codes. The signed list says which key the friend's entry was locked
\* for, so another device takes it from there and never asks the service.
EXTENDS Naturals

CONSTANTS Devices, MaxRevision

TakeTheKeyFromTheList == TRUE
CompareBeforeWriting == TRUE
WriteEveryShare == TRUE
RefuseAnOlderList == TRUE

VARIABLES
  known,     \* the key each device keeps for the friend
  compared,  \* the person compared the code on that device
  waiting,   \* what a device kept when it asked, and what it is told
  signed,    \* every list that was signed: its revision and the friend's key
  newest,    \* the newest revision each device has seen
  stopped,   \* the revision at which a device took the friend off
  invented,  \* a device put a key on the list by itself that nobody chose
  returned,  \* a device put the friend back on by itself
  missed     \* a device said "shared", and the list has another key
vars == <<known, compared, waiting, signed, newest, stopped, invented, returned, missed>>

Keys == {"none", "real", "fake"}
Nothing == [had |-> "none", told |-> "none"]
List == [revision : 1..MaxRevision, to : Keys]

TypeOK ==
  /\ known \in [Devices -> Keys]
  /\ compared \in [Devices -> BOOLEAN]
  /\ waiting \in [Devices -> [had : Keys, told : Keys]]
  /\ signed \subseteq List
  /\ newest \in [Devices -> 0..MaxRevision]
  /\ stopped \in [Devices -> 0..MaxRevision]
  /\ invented \in BOOLEAN
  /\ returned \in BOOLEAN
  /\ missed \in BOOLEAN

Init ==
  /\ known = [d \in Devices |-> "none"]
  /\ compared = [d \in Devices |-> FALSE]
  /\ waiting = [d \in Devices |-> Nothing]
  /\ signed = {[revision |-> 1, to |-> "none"]}
  /\ newest = [d \in Devices |-> 0]
  /\ stopped = [d \in Devices |-> 0]
  /\ invented = FALSE
  /\ returned = FALSE
  /\ missed = FALSE

\* A device looks the friend up for the person: to share, or to show the code.
Asks(d, told) ==
  /\ waiting[d] = Nothing
  /\ known[d] = "none"
  /\ waiting' = [waiting EXCEPT ![d] = [had |-> known[d], told |-> told]]
  /\ UNCHANGED <<known, compared, signed, newest, stopped, invented, returned, missed>>

Hears(d) ==
  /\ waiting[d] # Nothing
  /\ waiting' = [waiting EXCEPT ![d] = Nothing]
  /\ known' = IF CompareBeforeWriting /\ known[d] # waiting[d].had
              THEN known ELSE [known EXCEPT ![d] = waiting[d].told]
  /\ UNCHANGED <<compared, signed, newest, stopped, invented, returned, missed>>

\* The person enters the code the friend read out. It fits only the real key.
Compares(d) ==
  /\ ~compared[d]
  /\ known' = [known EXCEPT ![d] = "real"]
  /\ compared' = [compared EXCEPT ![d] = TRUE]
  /\ UNCHANGED <<waiting, signed, newest, stopped, invented, returned, missed>>

MayUse(d, list) == RefuseAnOlderList => list.revision >= newest[d]

Signs(d, list, to) ==
  /\ list.revision < MaxRevision
  /\ signed' = signed \cup {[revision |-> list.revision + 1, to |-> to]}
  /\ newest' = [newest EXCEPT ![d] = list.revision + 1]

Shares(d, list) ==
  /\ known[d] # "none"
  /\ MayUse(d, list)
  /\ IF list.to # "none" /\ ~WriteEveryShare
     THEN /\ missed' = (missed \/ list.to # known[d])
          /\ newest' = [newest EXCEPT ![d] = list.revision]
          /\ UNCHANGED signed
     ELSE /\ Signs(d, list, known[d])
          /\ UNCHANGED missed
  /\ stopped' = [stopped EXCEPT ![d] = 0]
  /\ UNCHANGED <<known, compared, waiting, invented, returned>>

StopsSharing(d, list) ==
  /\ MayUse(d, list)
  /\ list.to # "none"
  /\ Signs(d, list, "none")
  /\ stopped' = [stopped EXCEPT ![d] = list.revision + 1]
  /\ UNCHANGED <<known, compared, waiting, invented, returned, missed>>

\* The device makes a new key version by itself, or shares with somebody else.
\* The friend's entry goes on. When this device keeps another key for the
\* friend than the list names, it leaves the friend out.
GoesOn(d, list, told) ==
  /\ MayUse(d, list)
  /\ list.to # "none"
  /\ LET to == IF known[d] \notin {"none", list.to} THEN "none"
               ELSE IF TakeTheKeyFromTheList \/ known[d] = list.to THEN list.to
               ELSE told IN
       /\ Signs(d, list, to)
       /\ invented' = (invented \/ (to = "fake" /\ list.to # "fake"))
       /\ returned' = (returned \/ (to # "none" /\ list.revision < stopped[d]))
  /\ UNCHANGED <<known, compared, waiting, stopped, missed>>

Next ==
  \E d \in Devices:
    \/ Hears(d)
    \/ Compares(d)
    \/ \E told \in {"real", "fake"}:
         \/ Asks(d, told)
         \/ \E list \in signed: GoesOn(d, list, told)
    \/ \E list \in signed: Shares(d, list) \/ StopsSharing(d, list)

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverFooledAtFirst == \A list \in signed: list.to # "fake"
NeverComparedLater == ~(\E d \in Devices: compared[d] /\ stopped[d] > 0)

\* Once the person compared codes on a device, it keeps the real key.
ComparedStays == \A d \in Devices: compared[d] => known[d] = "real"

\* No device locks a key for somebody nobody chose.
NothingInvented == ~invented

\* A device never puts back a person it was told to take off.
TakenOffStaysOff == ~returned

\* "Shared" means locked for the key this device keeps.
SharedMeansLocked == ~missed
====
