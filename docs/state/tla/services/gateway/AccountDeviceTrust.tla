---- MODULE AccountDeviceTrust ----
\* Which of the person's devices keep the account key when one is removed.
\* The account key alone says little about a device: whoever holds the account
\* secret can write any lock into the record. So each device has a signing key
\* of its own, and introduces the devices whose number the person compared on
\* it. A device goes on from those it compared itself to those they introduced.
\* One device, the phone, is stolen. The thief then holds the account secret
\* and the phone's signing key, and writes locks of their own: a new device,
\* or their key under the name of another one.
\* A device that is removed takes along whatever only it introduced.
EXTENDS Naturals, FiniteSets

CheckSignatures == TRUE
LeaveOutWhatOnlyTheLostOneKnew == TRUE
IntroduceOnlyCompared == TRUE
CheckTheWholeCard == TRUE
IntroduceItself == TRUE
RememberWhoWasIn == TRUE

Mine == {"laptop", "server", "tablet", "phone"}
Names == Mine \cup {"extra"}

VARIABLES
  key,       \* whose key the lock under each name has: "none", "own" or "thief"
  by,        \* for each name, the devices whose introduction fits that lock
  claimed,   \* for each name, introductions that only pretend to be signed
  compared,  \* the pairs of devices the person compared numbers on
  stolen,    \* the phone is in the thief's hands
  tampered,  \* the thief wrote into the record
  removed,   \* the phone was removed
  strayed,   \* a device the remover could still reach lost its lock
  hidden,    \* the thief took the phone's lock out of the record
  refused    \* the person asked to remove the phone and nothing happened
vars == <<key, by, claimed, compared, stolen, tampered, removed, strayed,
          hidden, refused>>

TypeOK ==
  /\ key \in [Names -> {"none", "own", "thief"}]
  /\ by \in [Names -> SUBSET Mine]
  /\ claimed \in [Names -> SUBSET Mine]
  /\ compared \subseteq (Mine \X Mine)
  /\ {stolen, tampered, removed, strayed, hidden, refused} \subseteq BOOLEAN

Init ==
  /\ key = [name \in Names |-> IF name = "laptop" THEN "own" ELSE "none"]
  /\ by = [name \in Names |-> IF name = "laptop" /\ IntroduceItself THEN {"laptop"} ELSE {}]
  /\ claimed = [name \in Names |-> {}]
  /\ compared = {}
  /\ stolen = FALSE
  /\ tampered = FALSE
  /\ removed = FALSE
  /\ strayed = FALSE
  /\ hidden = FALSE
  /\ refused = FALSE

ComparedOn(device) == {other \in Mine: <<device, other>> \in compared}

\* What counts as an introduction of the lock under a name.
Introduced(name) == IF CheckSignatures THEN by[name] ELSE by[name] \cup claimed[name]

\* A device it compared counts as long as its lock is in the record under that
\* key. From there on, one introduction after the other.
Roots(device, without) ==
  {other \in ComparedOn(device) \ without: key[other] = "own" \/ ~CheckTheWholeCard}

RECURSIVE Reach(_, _)
Reach(found, without) ==
  LET more == {name \in Names \ (without \cup found):
                 key[name] # "none" /\ Introduced(name) \cap found # {}}
  IN IF more = {} THEN found ELSE Reach(found \cup more, without)

Known(device, without) == Reach(Roots(device, without), without \cup {device})

\* A known lock is used only when somebody known stands for its whole card.
Fits(device, without) ==
  {name \in Known(device, without):
     ~CheckTheWholeCard \/ Introduced(name) \cap (Known(device, without) \cup {device}) # {}}

Introduces(device, name) ==
  \/ name = device /\ IntroduceItself
  \/ IF IntroduceOnlyCompared
     THEN name \in ComparedOn(device) /\ key[name] = "own"
     ELSE name \in Fits(device, {})

\* The person compares the numbers on both. The one that is in writes the lock
\* and its introductions.
LetsIn(host, guest) ==
  /\ key[host] = "own"
  /\ key[guest] = "none"
  /\ ~(hidden /\ guest = "phone")
  /\ ~(stolen /\ "phone" \in {host, guest})
  /\ key' = [key EXCEPT ![guest] = "own"]
  /\ by' = [name \in Names |->
       IF name = guest THEN {host}
       ELSE IF key[name] # "none" /\ Introduces(host, name) THEN by[name] \cup {host} ELSE by[name]]
  /\ claimed' = [claimed EXCEPT ![guest] = {}]
  /\ compared' = compared \cup {<<host, guest>>, <<guest, host>>}
  /\ UNCHANGED <<stolen, tampered, removed, strayed, hidden, refused>>

\* With only the recovery code, nobody introduces the device.
Recovers ==
  /\ key["tablet"] = "none"
  /\ key' = [key EXCEPT !["tablet"] = "own"]
  /\ by' = [by EXCEPT !["tablet"] = IF IntroduceItself THEN {"tablet"} ELSE {}]
  /\ UNCHANGED <<claimed, compared, stolen, tampered, removed, strayed, hidden, refused>>

IsStolen ==
  /\ ~stolen
  /\ ~removed
  /\ key["phone"] = "own"
  /\ stolen' = TRUE
  /\ UNCHANGED <<key, by, claimed, compared, tampered, removed, strayed, hidden, refused>>

\* The thief can sign as the phone, and can write what looks like anyone's
\* introduction.
ThiefWrites(name) ==
  /\ stolen
  /\ ~removed
  /\ name # "phone"
  /\ key[name] # "thief"
  /\ name \in Mine => key[name] = "own"
  /\ key' = [key EXCEPT ![name] = "thief"]
  /\ by' = [by EXCEPT ![name] = {"phone"}]
  /\ claimed' = [claimed EXCEPT ![name] = Mine]
  /\ tampered' = TRUE
  /\ UNCHANGED <<compared, stolen, removed, strayed, hidden, refused>>

\* Devices the person's comparisons lead to, one after the other, without the
\* phone.
RECURSIVE Together(_)
Together(found) ==
  LET more == UNION {ComparedOn(device): device \in found} \ (found \cup {"phone"})
  IN IF more = {} THEN found ELSE Together(found \cup more)

\* The thief keeps the account secret and takes the phone off the list.
ThiefHides ==
  /\ stolen
  /\ key["phone"] = "own"
  /\ key' = [key EXCEPT !["phone"] = "none"]
  /\ by' = [by EXCEPT !["phone"] = {}]
  /\ hidden' = TRUE
  /\ tampered' = TRUE
  /\ UNCHANGED <<claimed, compared, stolen, removed, strayed, refused>>

\* Without a new version nobody can leave, so a device still counts as in when
\* its lock is gone.
IsRefused(host) ==
  /\ host # "phone"
  /\ key[host] = "own"
  /\ hidden
  /\ ~RememberWhoWasIn
  /\ refused' = TRUE
  /\ UNCHANGED <<key, by, claimed, compared, stolen, tampered, removed, strayed, hidden>>

Removes(host) ==
  /\ host # "phone"
  /\ key[host] = "own"
  /\ key["phone"] # "none" \/ (hidden /\ RememberWhoWasIn)
  /\ LET without == IF LeaveOutWhatOnlyTheLostOneKnew THEN {"phone"} ELSE {}
         stay == (Fits(host, without) \cup {host}) \ {"phone"}
     IN /\ key' = [name \in Names |-> IF name \in stay THEN key[name] ELSE "none"]
        /\ by' = [name \in Names |->
             IF name \notin stay THEN {}
             ELSE (by[name] \cap stay) \cup (IF Introduces(host, name) THEN {host} ELSE {})]
        /\ claimed' = [name \in Names |-> {}]
        /\ strayed' = (~tampered /\ ~(Together({host}) \subseteq stay))
  /\ removed' = TRUE
  /\ UNCHANGED <<compared, stolen, tampered, hidden, refused>>

Next ==
  /\ ~removed
  /\ \/ \E host, guest \in Mine: LetsIn(host, guest)
     \/ Recovers
     \/ IsStolen
     \/ \E name \in {"extra", "server"}: ThiefWrites(name)
     \/ ThiefHides
     \/ \E host \in Mine: Removes(host) \/ IsRefused(host)

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects it to break.
NeverRemovedAfterTampering == ~(removed /\ tampered /\ key["server"] = "own")

\* The new account key is locked for none of the thief's keys.
ThiefIsOut == removed => \A name \in Names: key[name] # "thief"

\* Devices the person compared, one after the other, all stay when nobody
\* tampered with the record.
TheirOwnStay == ~strayed

\* A stolen device can be removed also when it is no longer on the list.
NobodyHides == ~refused
====
