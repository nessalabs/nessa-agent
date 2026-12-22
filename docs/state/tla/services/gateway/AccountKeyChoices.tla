---- MODULE AccountKeyChoices ----
\* What the person chose about the account key stays chosen, and the artifact
\* keys follow it. One device, and a service that keeps every change it was
\* sent and shows it whenever it likes, stored or not.
\* A choice is a change to the record, decided on the newest record this device
\* accepted. It can fail for the device and still be stored later. "on" stands
\* for letting Nessa's servers open things. Turning it off makes a new account
\* key version. The same holds for a device that was let in and then turned
\* away: the second choice makes a new version.
\* A run locks the artifact keys again for the record it started with. A key
\* can be made while a run is under way, for a record that is no longer the
\* newest. Whoever made it raises a doubt, so that a run that missed it does
\* not count as finished.
EXTENDS Naturals

CONSTANTS MaxRevision, MaxDoubts

RefuseAnotherInItsPlace == TRUE
WriteOverWhatFailed == TRUE
AskBeforeEachKey == TRUE
CountDoubts == TRUE
NewVersionWhenOff == TRUE
SettleForWhatRan == TRUE

VARIABLES
  sent,      \* every change this device sent, and the first record
  accepted,  \* the record this device accepted last
  unsure,    \* the revision a change was decided on that may still be stored
  chosen,    \* what the person was last told is done, "none" while unsure
  asking,    \* the change the device waits for, or none
  key,       \* the artifact key: which version it is for, and with servers or not
  sawKey,    \* the versions of the artifact key the servers were given
  late,      \* a key made for an older record, not locked again yet
  making,    \* the record a key is being made for, revision 0 for none
  telling,   \* a late key was made and its doubt is not raised yet
  doubts,    \* how many doubts were raised
  run,       \* the run that is locking keys again, revision 0 for none
  settled,   \* what the last finished run was for
  tooLate    \* something went to the servers after "off" was done
vars == <<sent, accepted, unsure, chosen, asking, key, sawKey, late,
          making, telling, doubts, run, settled, tooLate>>

First == [revision |-> 1, version |-> 1, on |-> FALSE]
None == [revision |-> 0, version |-> 0, on |-> FALSE]
NoRun == [for |-> None, doubts |-> 0, listedLate |-> FALSE]
Wants(record) == [version |-> record.version, on |-> record.on]

Records == [revision : 0..MaxRevision, version : 0..MaxRevision, on : BOOLEAN]
Wanted == [version : 0..MaxRevision, on : BOOLEAN]

TypeOK ==
  /\ sent \subseteq Records
  /\ accepted \in Records
  /\ unsure \in 0..MaxRevision
  /\ chosen \in {"none", "on", "off"}
  /\ asking \in Records
  /\ key \in Wanted
  /\ sawKey \subseteq 0..MaxRevision
  /\ late \in BOOLEAN
  /\ making \in Records
  /\ telling \in BOOLEAN
  /\ doubts \in 0..MaxDoubts
  /\ run \in [for : Records, doubts : 0..MaxDoubts, listedLate : BOOLEAN]
  /\ settled \in [version : 0..MaxRevision, on : BOOLEAN, doubts : 0..MaxDoubts]
  /\ tooLate \in BOOLEAN

Init ==
  /\ sent = {First}
  /\ accepted = First
  /\ unsure = 0
  /\ chosen = "off"
  /\ asking = None
  /\ key = Wants(First)
  /\ sawKey = {}
  /\ late = FALSE
  /\ making = None
  /\ telling = FALSE
  /\ doubts = 0
  /\ run = NoRun
  /\ settled = [version |-> 1, on |-> FALSE, doubts |-> 0]
  /\ tooLate = FALSE

keep_record == <<sent, accepted, unsure, chosen, asking>>
keep_keys == <<key, sawKey, late, making, telling, doubts, run, settled, tooLate>>

\* The person presses "on" or "off". Nothing is written only when the record
\* says so already and nothing that failed can still change it. Pressing again
\* means the change before it failed, or its answer never came.
Choose(on) ==
  /\ accepted.revision < MaxRevision
  /\ LET may_come == WriteOverWhatFailed /\ unsure = accepted.revision
         next == [revision |-> accepted.revision + 1,
                  version |-> IF ~on /\ NewVersionWhenOff
                              THEN accepted.version + 1 ELSE accepted.version,
                  on |-> on] IN
       IF accepted.on = on /\ ~may_come
       THEN /\ chosen' = IF on THEN "on" ELSE "off"
            /\ asking' = None
            /\ UNCHANGED <<sent, unsure>>
       ELSE /\ chosen' = "none"
            /\ sent' = sent \cup {next}
            /\ unsure' = accepted.revision
            /\ asking' = next
  /\ UNCHANGED <<accepted, keep_keys>>

\* This device is shown a change that was sent, stored or not, now or much later.
Reads(shown) ==
  /\ shown # accepted
  /\ \/ shown.revision > accepted.revision
     \/ ~RefuseAnotherInItsPlace /\ shown.revision = accepted.revision
  /\ accepted' = shown
  /\ asking' = None
  /\ chosen' = IF shown = asking THEN (IF shown.on THEN "on" ELSE "off") ELSE chosen
  /\ UNCHANGED <<sent, unsure, keep_keys>>

StartsMaking ==
  /\ making = None
  /\ ~late
  /\ ~telling
  /\ doubts < MaxDoubts
  /\ making' = accepted
  /\ UNCHANGED <<keep_record, key, sawKey, late, telling, doubts, run, settled, tooLate>>

\* The key arrives. When the record moved on meanwhile, it is a late one.
Made ==
  /\ making # None
  /\ making' = None
  /\ late' = (Wants(making) # Wants(accepted))
  /\ telling' = late'
  /\ UNCHANGED <<keep_record, key, sawKey, doubts, run, settled, tooLate>>

RaisesDoubt ==
  /\ telling
  /\ telling' = FALSE
  /\ doubts' = IF CountDoubts THEN doubts + 1 ELSE doubts
  /\ settled' = IF CountDoubts THEN settled ELSE [settled EXCEPT !.version = 0]
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, run, tooLate>>

Settled(record) == [version |-> record.version, on |-> record.on, doubts |-> doubts]
KeysLeft == settled # Settled(accepted)

RunStarts ==
  /\ run = NoRun
  /\ KeysLeft
  /\ run' = [for |-> accepted, doubts |-> doubts, listedLate |-> late]
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, telling, doubts, settled, tooLate>>

\* One key. A key gets a new version when it is for an older account key
\* version, or when the servers have it and should not.
RunLocksKey ==
  /\ run # NoRun
  /\ key # Wants(run.for)
  /\ AskBeforeEachKey => Wants(run.for) = Wants(accepted)
  /\ key' = Wants(run.for)
  /\ sawKey' = IF run.for.on THEN sawKey \cup {run.for.version} ELSE sawKey
  /\ tooLate' = (tooLate \/ (run.for.on /\ chosen = "off"))
  /\ UNCHANGED <<keep_record, late, making, telling, doubts, run, settled>>

RunStops ==
  /\ run # NoRun
  /\ Wants(run.for) # Wants(accepted)
  /\ run' = NoRun
  /\ UNCHANGED <<keep_record, key, sawKey, late, making, telling, doubts, settled, tooLate>>

RunFinishes ==
  /\ run # NoRun
  /\ key = Wants(run.for)
  /\ late' = (late /\ ~run.listedLate)
  /\ settled' = [version |-> IF SettleForWhatRan THEN run.for.version ELSE accepted.version,
                 on |-> IF SettleForWhatRan THEN run.for.on ELSE accepted.on,
                 doubts |-> IF CountDoubts THEN run.doubts ELSE doubts]
  /\ run' = NoRun
  /\ UNCHANGED <<keep_record, key, sawKey, making, telling, doubts, tooLate>>

Next ==
  \/ \E on \in BOOLEAN: Choose(on)
  \/ \E change \in sent: Reads(change)
  \/ StartsMaking
  \/ Made
  \/ RaisesDoubt
  \/ RunStarts
  \/ RunLocksKey
  \/ RunStops
  \/ RunFinishes

Spec == Init /\ [][Next]_vars

\* Must be reachable: a probe expects each to break.
NeverOffAgain == ~(chosen = "off" /\ accepted.version > 1 /\ ~KeysLeft /\ sawKey # {})
NeverLate == ~late

\* Once the person was told it is done, this device never sees it undone, and
\* no change that failed can still undo it.
ChoiceStays ==
  chosen # "none" =>
    /\ accepted.on = (chosen = "on")
    /\ \A change \in sent:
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
