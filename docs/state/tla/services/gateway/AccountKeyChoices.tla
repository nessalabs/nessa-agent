---- MODULE AccountKeyChoices ----
\* What the person chose about the account key stays chosen, and the artifact
\* keys follow it. This device, another device of the person whose changes only
\* ever fail, and a service that keeps every change it was sent and shows it
\* whenever it likes, stored or not.
\* A choice is a change to the record, decided on the newest record this device
\* accepted. It can fail for the device and still be stored later. A device
\* can't know that about a change another device sent, so a choice is always
\* written, also when the record already says it. "on" stands for letting
\* Nessa's servers open things. Turning it off makes a new account key version.
\* The same holds for a device that was let in and then turned away: the second
\* choice makes a new version.
\* A run locks the artifact keys again for the record it started with. A key
\* can be made while a run is under way, for a record that is no longer the
\* newest. Whoever made it raises a doubt, so that a run that missed it does
\* not count as finished. A key is given to the servers in one step with asking
\* whether they may have it: no choice made here falls between the two.
\* Each run looks at one part: how a choice reaches the record, or how the
\* artifact keys follow the record.
EXTENDS Naturals

CONSTANTS MaxRevision, MaxDoubts

RefuseAnotherInItsPlace == TRUE
AlwaysWrite == TRUE
WriteUntilStored == TRUE
AskWhenSending == TRUE
CountDoubts == TRUE
NewVersionWhenOff == TRUE
FinishOnlyWhatIsWanted == TRUE

VARIABLES
  sent,      \* every change this device sent, and the first record
  accepted,  \* the record this device accepted last
  chosen,    \* what the person was last told is done, "none" while it is open
  asking,    \* the change the device waits for, or none
  key,       \* the artifact key: which version it is for, and with servers or not
  sawKey,    \* the versions of the artifact key the servers were given
  late,      \* a key made for an older record, not locked again yet
  making,    \* the record a key is being made for, revision 0 for none
  gave,      \* the key being made was given to the servers
  telling,   \* a late key was made and its doubt is not raised yet
  doubts,    \* how many doubts were raised
  run,       \* the run that is locking keys again, revision 0 for none
  settled,   \* what the last finished run was for
  tooLate,   \* something went to the servers after "off" was done
  part       \* what this run looks at, "choices" or "keys"
vars == <<sent, accepted, chosen, asking, key, sawKey, late,
          making, gave, telling, doubts, run, settled, tooLate, part>>

First == [revision |-> 1, version |-> 1, on |-> FALSE]
None == [revision |-> 0, version |-> 0, on |-> FALSE]
NoRun == [for |-> None, doubts |-> 0, listedLate |-> FALSE]
Wants(record) == [version |-> record.version, on |-> record.on]

Records == [revision : 0..MaxRevision, version : 0..MaxRevision, on : BOOLEAN]
Wanted == [version : 0..MaxRevision, on : BOOLEAN]

TypeOK ==
  /\ sent \subseteq Records
  /\ accepted \in Records
  /\ chosen \in {"none", "on", "off"}
  /\ asking \in Records
  /\ key \in Wanted
  /\ sawKey \subseteq 0..MaxRevision
  /\ late \in BOOLEAN
  /\ making \in Records
  /\ gave \in BOOLEAN
  /\ telling \in BOOLEAN
  /\ doubts \in 0..MaxDoubts
  /\ run \in [for : Records, doubts : 0..MaxDoubts, listedLate : BOOLEAN]
  /\ settled \in [version : 0..MaxRevision, on : BOOLEAN, doubts : 0..MaxDoubts]
  /\ tooLate \in BOOLEAN
  /\ part \in {"choices", "keys"}

Init ==
  /\ sent = {First}
  /\ accepted = First
  /\ chosen = "off"
  /\ asking = None
  /\ key = Wants(First)
  /\ sawKey = {}
  /\ late = FALSE
  /\ making = None
  /\ gave = FALSE
  /\ telling = FALSE
  /\ doubts = 0
  /\ run = NoRun
  /\ settled = [version |-> 1, on |-> FALSE, doubts |-> 0]
  /\ tooLate = FALSE
  /\ part \in {"choices", "keys"}

keep_record == <<sent, accepted, chosen, asking>>
keep_keys == <<key, sawKey, late, making, gave, telling, doubts, run, settled, tooLate>>

Change(on) ==
  [revision |-> accepted.revision + 1,
   version |-> IF ~on /\ NewVersionWhenOff
               THEN accepted.version + 1 ELSE accepted.version,
   on |-> on]

\* The person presses "on" or "off". Pressing again means the change before it
\* failed, or its answer never came.
Choose(on) ==
  /\ accepted.revision < MaxRevision
  /\ IF accepted.on = on /\ ~AlwaysWrite
     THEN /\ chosen' = IF on THEN "on" ELSE "off"
          /\ asking' = None
          /\ UNCHANGED sent
     ELSE /\ chosen' = "none"
          /\ sent' = sent \cup {Change(on)}
          /\ asking' = Change(on)
  /\ UNCHANGED <<accepted, keep_keys>>

\* The service says that another change came first, and the record it shows says
\* what the person wants already. That is not this device's change.
IsOvertaken ==
  /\ asking # None
  /\ ~WriteUntilStored
  /\ accepted.on = asking.on
  /\ asking' = None
  /\ chosen' = IF asking.on THEN "on" ELSE "off"
  /\ UNCHANGED <<sent, accepted, keep_keys>>

\* The person chose on another device, and it failed there.
FailsElsewhere(on) ==
  /\ asking = None
  /\ accepted.revision < MaxRevision
  /\ chosen' = "none"
  /\ sent' = sent \cup {Change(on)}
  /\ UNCHANGED <<accepted, asking, keep_keys>>

\* This device is shown a change that was sent, stored or not, now or much later.
Reads(shown) ==
  /\ shown # accepted
  /\ \/ shown.revision > accepted.revision
     \/ ~RefuseAnotherInItsPlace /\ shown.revision = accepted.revision
  /\ accepted' = shown
  /\ asking' = None
  /\ chosen' = IF shown = asking THEN (IF shown.on THEN "on" ELSE "off") ELSE chosen
  /\ UNCHANGED <<sent, keep_keys>>

ChoiceIsDone(on) ==
  /\ accepted.revision < MaxRevision
  /\ accepted' = Change(on)
  /\ chosen' = IF on THEN "on" ELSE "off"
  /\ UNCHANGED <<sent, asking, keep_keys>>

StartsMaking ==
  /\ making = None
  /\ ~late
  /\ ~telling
  /\ doubts < MaxDoubts
  /\ making' = accepted
  /\ UNCHANGED <<keep_record, key, sawKey, late, gave, telling, doubts, run, settled, tooLate>>

GivesToServers ==
  /\ making.on
  /\ ~gave
  /\ AskWhenSending => Wants(making) = Wants(accepted)
  /\ gave' = TRUE
  /\ sawKey' = sawKey \cup {making.version}
  /\ tooLate' = (tooLate \/ chosen = "off")
  /\ UNCHANGED <<keep_record, key, late, making, telling, doubts, run, settled>>

\* The key arrives. When the record moved on meanwhile, it is a late one.
Made ==
  /\ making # None
  /\ gave = making.on
  /\ making' = None
  /\ gave' = FALSE
  /\ late' = (Wants(making) # Wants(accepted))
  /\ telling' = late'
  /\ UNCHANGED <<keep_record, key, sawKey, doubts, run, settled, tooLate>>

NotMade ==
  /\ making # None
  /\ Wants(making) # Wants(accepted)
  /\ making' = None
  /\ gave' = FALSE
  /\ UNCHANGED <<keep_record, key, sawKey, late, telling, doubts, run, settled, tooLate>>

RaisesDoubt ==
  /\ telling
  /\ telling' = FALSE
  /\ doubts' = IF CountDoubts THEN doubts + 1 ELSE doubts
  /\ settled' = IF CountDoubts THEN settled ELSE [settled EXCEPT !.version = 0]
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, gave, run, tooLate>>

Settled(record) == [version |-> record.version, on |-> record.on, doubts |-> doubts]
KeysLeft == settled # Settled(accepted)

RunStarts ==
  /\ run = NoRun
  /\ KeysLeft
  /\ run' = [for |-> accepted, doubts |-> doubts, listedLate |-> late]
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, gave, telling, doubts, settled, tooLate>>

\* One key. A key gets a new version when it is for an older account key
\* version, or when the servers have it and should not.
RunLocksKey ==
  /\ run # NoRun
  /\ key # Wants(run.for)
  /\ AskWhenSending => Wants(run.for) = Wants(accepted)
  /\ key' = Wants(run.for)
  /\ sawKey' = IF run.for.on THEN sawKey \cup {run.for.version} ELSE sawKey
  /\ tooLate' = (tooLate \/ (run.for.on /\ chosen = "off"))
  /\ UNCHANGED <<keep_record, late, making, gave, telling, doubts, run, settled>>

RunStops ==
  /\ run # NoRun
  /\ Wants(run.for) # Wants(accepted)
  /\ run' = NoRun
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, gave, telling, doubts, settled, tooLate>>

RunFinishes ==
  /\ run # NoRun
  /\ key = Wants(run.for)
  /\ FinishOnlyWhatIsWanted => Wants(run.for) = Wants(accepted)
  /\ late' = (late /\ ~run.listedLate)
  /\ settled' = [Settled(accepted) EXCEPT !.doubts = IF CountDoubts THEN run.doubts ELSE doubts]
  /\ run' = NoRun
  /\ UNCHANGED <<keep_record, key, sawKey, making, gave, telling, doubts, tooLate>>

HowAChoiceIsStored ==
  \/ \E on \in BOOLEAN: Choose(on) \/ FailsElsewhere(on)
  \/ \E change \in sent: Reads(change)
  \/ IsOvertaken

HowTheKeysFollow ==
  \/ \E on \in BOOLEAN: ChoiceIsDone(on)
  \/ StartsMaking
  \/ GivesToServers
  \/ Made
  \/ NotMade
  \/ RaisesDoubt
  \/ RunStarts
  \/ RunLocksKey
  \/ RunStops
  \/ RunFinishes

Next ==
  /\ UNCHANGED part
  /\ IF part = "choices" THEN HowAChoiceIsStored ELSE HowTheKeysFollow

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverOffAgain == ~(chosen = "off" /\ accepted.version > 1 /\ ~KeysLeft /\ sawKey # {})
NeverLate == ~late

\* Once the person was told it is done, this device never sees it undone, and
\* no change that failed can still undo it.
ChoiceStays ==
  chosen # "none" =>
    /\ accepted.on = (chosen = "on")
    /\ part = "choices" => \A change \in sent:
         change.revision > accepted.revision => change.on = accepted.on

\* Nothing goes to the servers once "off" was done.
NothingSentAfterOff == ~tooLate

\* While access is off, a device uses no key the servers were given. A device
\* knows a key only by the account key version its owner signed it with.
ServersCannotOpenNewThings ==
  chosen = "off" /\ ~KeysLeft => key.version \notin sawKey

\* A device that says it is finished has every key locked for its record.
SettledMeansLocked ==
  ~KeysLeft /\ ~telling => key = Wants(accepted) /\ ~late
====
