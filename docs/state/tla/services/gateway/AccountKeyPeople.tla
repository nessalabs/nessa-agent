---- MODULE AccountKeyPeople ----
\* Whose key an artifact key is locked for, when the service that tells keys
\* is dishonest. One friend, two devices of the owner, and one artifact key.
\* The friend has the real key. The service can tell a fake one instead, and
\* can show a device any list that was ever signed.
\* The first time a person shares on a device, that device has only the
\* service's word. From then on it keeps the key it was told, until the person
\* compares codes. The signed list says which key the friend's entry was locked
\* for, so another device takes it from there and never asks the service.
\* The friend can move on to a next key, signed with the real one. After that
\* somebody else may have the real one.
\* A list that failed to be stored can still be shown later. So taking the
\* friend off is always written, and a device takes no second list with a
\* revision it has seen.
\* A computer that was removed still has the owner's old account key. Until
\* the owner's device has replaced every artifact key, lists signed with the old
\* one count. They never count again for a list already signed with the new one.
\* Each run looks at one part: whose key a device takes, with the lists in
\* order, or which list counts, on one device that has the right key.
EXTENDS Naturals

CONSTANTS Devices, MaxRevision

TakeTheKeyFromTheList == TRUE
CompareBeforeWriting == TRUE
WriteEveryShare == TRUE
RefuseAnOlderList == TRUE
RefuseAnotherInItsPlace == TRUE
AlwaysWriteTheStop == TRUE
StartFromTheNewerKey == TRUE
NeverBackToTheOldSigner == TRUE
OneChangeAtATime == TRUE

VARIABLES
  known,     \* the key each device keeps for the friend
  compared,  \* the person compared the code on that device
  waiting,   \* what a device kept when it asked, and what it is told
  signed,    \* every list that was signed: its revision and the friend's key
  newest,    \* the newest list each device has seen
  stopped,   \* the revision at which a device took the friend off
  invented,  \* a device put a key on the list by itself that nobody chose
  returned,  \* a device put the friend back on by itself
  missed,    \* a device said "shared", and the list has another key
  wentBack,  \* a device replaced the friend's next key with the one before
  working,   \* the list a device is replacing by itself
  part       \* what this run looks at, "keys" or "lists"
vars == <<known, compared, waiting, signed, newest, stopped, invented, returned, missed, wentBack, working, part>>

Keys == {"none", "real", "next", "fake"}
Signers == {"old", "new"}
NoList == [revision |-> 0, to |-> "none", signer |-> "old"]
Nothing == [had |-> "none", told |-> "none"]
List == [revision : 1..MaxRevision, to : Keys, signer : Signers]

TypeOK ==
  /\ known \in [Devices -> Keys]
  /\ compared \in [Devices -> BOOLEAN]
  /\ waiting \in [Devices -> [had : Keys, told : Keys]]
  /\ signed \subseteq List
  /\ newest \in [Devices -> List \cup {NoList}]
  /\ stopped \in [Devices -> 0..MaxRevision]
  /\ invented \in BOOLEAN
  /\ returned \in BOOLEAN
  /\ missed \in BOOLEAN
  /\ wentBack \in BOOLEAN
  /\ working \in [Devices -> List \cup {NoList}]
  /\ part \in {"keys", "lists"}

Init ==
  /\ part \in {"keys", "lists"}
  /\ known = [d \in Devices |-> IF part = "keys" THEN "none" ELSE "real"]
  /\ compared = [d \in Devices |-> FALSE]
  /\ waiting = [d \in Devices |-> Nothing]
  /\ signed = {[revision |-> 1, to |-> "none", signer |-> "old"]}
  /\ newest = [d \in Devices |-> NoList]
  /\ stopped = [d \in Devices |-> 0]
  /\ invented = FALSE
  /\ returned = FALSE
  /\ missed = FALSE
  /\ wentBack = FALSE
  /\ working = [d \in Devices |-> NoList]

\* A device looks the friend up for the person: to share, or to show the code.
Asks(d, told) ==
  /\ waiting[d] = Nothing
  /\ known[d] = "none"
  /\ waiting' = [waiting EXCEPT ![d] = [had |-> known[d], told |-> told]]
  /\ UNCHANGED <<known, compared, signed, newest, stopped, invented, returned, missed, wentBack, working>>

Hears(d) ==
  /\ waiting[d] # Nothing
  /\ waiting' = [waiting EXCEPT ![d] = Nothing]
  /\ known' = IF CompareBeforeWriting /\ known[d] # waiting[d].had
              THEN known ELSE [known EXCEPT ![d] = waiting[d].told]
  /\ UNCHANGED <<compared, signed, newest, stopped, invented, returned, missed, wentBack, working>>

\* The person enters the code the friend read out. It fits only the real key.
Compares(d, key) ==
  /\ ~compared[d]
  /\ known[d] # "next" \/ key = "next"
  /\ known' = [known EXCEPT ![d] = key]
  /\ compared' = [compared EXCEPT ![d] = TRUE]
  /\ UNCHANGED <<waiting, signed, newest, stopped, invented, returned, missed, wentBack, working>>

IsNotBefore(d, list) ==
  \/ list.revision > newest[d].revision
  \/ list = newest[d]
  \/ list.revision = newest[d].revision /\ ~RefuseAnotherInItsPlace
  \/ list.revision < newest[d].revision /\ ~RefuseAnOlderList

NotBusy(d) == working[d] = NoList \/ ~OneChangeAtATime

MayUse(d, list) ==
  /\ list.signer = "old" => newest[d].signer = "old" \/ ~NeverBackToTheOldSigner
  /\ IsNotBefore(d, list)

\* A new list. It can fail and still be shown later. Then the device hasn't
\* seen it, and the person is told that it failed.
Signs(d, list, to, is_stored) ==
  LET next == [revision |-> list.revision + 1, to |-> to, signer |-> "new"] IN
    /\ list.revision < MaxRevision
    /\ signed' = signed \cup {next}
    /\ newest' = [newest EXCEPT ![d] =
                    IF is_stored /\ next.revision >= @.revision THEN next ELSE @]

IsOnePerson(one, other) ==
  one = other \/ {one, other} = {"real", "next"}

Newer(one, other) == IF "next" \in {one, other} THEN "next" ELSE one

\* The person shares on this device. When the list names the same friend with a
\* newer key, that one stays.
Shares(d, list, is_stored) ==
  /\ known[d] # "none"
  /\ NotBusy(d)
  /\ MayUse(d, list)
  /\ LET to == IF StartFromTheNewerKey /\ IsOnePerson(known[d], list.to)
               THEN Newer(known[d], list.to) ELSE known[d] IN
       /\ known' = [known EXCEPT ![d] = to]
       /\ IF list.to # "none" /\ ~WriteEveryShare
          THEN /\ missed' = (missed \/ list.to # to)
               /\ newest' = [newest EXCEPT ![d] = list]
               /\ UNCHANGED <<signed, wentBack>>
          ELSE /\ Signs(d, list, to, is_stored)
               /\ wentBack' = (wentBack \/ (to = "real" /\ list.to = "next"))
               /\ UNCHANGED missed
  /\ stopped' = [stopped EXCEPT ![d] = 0]
  /\ UNCHANGED <<compared, waiting, invented, returned, working>>

StopsSharing(d, list) ==
  /\ NotBusy(d)
  /\ MayUse(d, list)
  /\ list.revision < MaxRevision
  /\ IF list.to = "none" /\ ~AlwaysWriteTheStop
     THEN /\ stopped' = [stopped EXCEPT ![d] = list.revision + 1]
          /\ newest' = [newest EXCEPT ![d] = list]
          /\ UNCHANGED signed
     ELSE /\ Signs(d, list, "none", TRUE)
          /\ stopped' = [stopped EXCEPT ![d] = list.revision + 1]
  /\ UNCHANGED <<known, compared, waiting, invented, returned, missed, wentBack, working>>

\* The friend is on a list from before the device took them off, or on one that
\* the removed computer signed.
PutsBack(d, list) ==
  /\ stopped[d] > 0
  /\ list.revision <= stopped[d] \/ list.signer = "old"

\* The device makes a new key version by itself, or shares with somebody else.
\* The friend's entry goes on, for the key the list names or a next one that
\* the service tells. When this device keeps the key of somebody else for the
\* friend, it leaves the friend out.
Continues(d, list, told) ==
  /\ list.to # "none"
  /\ LET from == IF known[d] = "none" THEN list.to
                 ELSE IF StartFromTheNewerKey /\ list.to = "next" THEN "next"
                 ELSE known[d]
         to == IF known[d] # "none" /\ ~IsOnePerson(known[d], list.to) THEN "none"
               ELSE IF ~TakeTheKeyFromTheList /\ known[d] = "none" THEN told
               ELSE IF from = "real" /\ told = "next" THEN "next"
               ELSE from IN
       /\ Signs(d, list, to, TRUE)
       /\ invented' = (invented \/ (to = "fake" /\ list.to # "fake"))
       /\ returned' = (returned \/ (to # "none" /\ PutsBack(d, list)))
       /\ wentBack' = (wentBack \/ (to = "real" /\ list.to = "next"))
  /\ UNCHANGED <<known, compared, waiting, stopped, missed>>

GoesOn(d, list, told) ==
  /\ MayUse(d, list)
  /\ Continues(d, list, told)
  /\ UNCHANGED working

\* Between reading a list and signing the next one, the device waits for the
\* service.
Begins(d, list) ==
  /\ working[d] = NoList
  /\ MayUse(d, list)
  /\ list.to # "none"
  /\ working' = [working EXCEPT ![d] = list]
  /\ returned' = (returned \/ PutsBack(d, list))
  /\ UNCHANGED <<known, compared, waiting, signed, newest, stopped, invented, missed, wentBack>>

Finishes(d) ==
  /\ working[d] # NoList
  /\ Continues(d, working[d], "real")
  /\ working' = [working EXCEPT ![d] = NoList]

\* The removed computer signs a list of its own, with the friend on it.
Forges(revision) ==
  /\ \A list \in signed: list.signer = "old" => list.revision = 1
  /\ signed' = signed \cup {[revision |-> revision, to |-> "real", signer |-> "old"]}
  /\ UNCHANGED <<known, compared, waiting, newest, stopped, invented, returned, missed, wentBack, working>>

NewestSigned ==
  CHOOSE list \in signed: \A other \in signed: other.revision <= list.revision

WhoseKey(d) ==
  \/ Hears(d)
  \/ \E key \in {"real", "next"}: Compares(d, key)
  \/ Shares(d, NewestSigned, TRUE)
  \/ \E told \in {"real", "fake"}: Asks(d, told)
  \/ \E told \in {"real", "next", "fake"}: GoesOn(d, NewestSigned, told)

WhichList(d) ==
  \/ \E revision \in 2..MaxRevision: Forges(revision)
  \/ Finishes(d)
  \/ \E list \in signed:
    \/ \E is_stored \in BOOLEAN: Shares(d, list, is_stored)
    \/ StopsSharing(d, list)
    \/ Begins(d, list)

Next ==
  /\ UNCHANGED part
  /\ IF part = "keys" THEN \E d \in Devices: WhoseKey(d)
     ELSE WhichList("laptop")

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverFooledAtFirst == \A list \in signed: list.to # "fake"
NeverTakenOff == \A d \in Devices: stopped[d] = 0

\* Once the person compared codes on a device, it keeps the real key.
ComparedStays == \A d \in Devices: compared[d] => known[d] \in {"real", "next"}

\* No device locks a key for somebody nobody chose.
NothingInvented == ~invented

\* A device never puts back a person it was told to take off.
TakenOffStaysOff == ~returned

\* "Shared" means locked for the key this device keeps.
SharedMeansLocked == ~missed

\* The friend's entry never goes back to a key the friend left behind.
NeverGoesBack == ~wentBack
====
