------------------------- MODULE SetBackDatabase -------------------------
EXTENDS Naturals

CONSTANT MostTimes

VARIABLES chat, step, file, word, before, told, unsaid, answer, agreed, lost
vars == <<chat, step, file, word, before, told, unsaid, answer, agreed, lost>>
consent == <<agreed, lost>>

Kinds == {"missing", "copied", "going back", "set back"}
Words == Kinds \X (0..MostTimes)

Init ==
  /\ chat = "rests" /\ step = "none"
  /\ \/ file = "chat's" /\ word = <<"copied", 0>>
     \/ file = "none" /\ word = <<"missing", 0>>
  /\ before = word /\ told = word /\ unsaid = FALSE /\ answer = "none"
  /\ agreed = FALSE /\ lost = FALSE

TurnBegins ==
  /\ chat = "rests" /\ step = "none"
  /\ chat' = "works" /\ told' = word /\ unsaid' = (unsaid /\ told = word)
  /\ UNCHANGED <<step, file, word, before, answer, consent>>
AgentWrites ==
  /\ chat = "works" /\ file' = "chat's"
  /\ UNCHANGED <<chat, step, word, before, told, unsaid, answer, consent>>
ProgramWrites ==
  /\ file = "none" /\ step # "landed" /\ file' = "chat's"
  /\ UNCHANGED <<chat, step, word, before, told, unsaid, answer, consent>>
TurnEnds ==
  /\ chat = "works" /\ chat' = "rests"
  /\ UNCHANGED <<step, file, word, before, told, unsaid, answer, consent>>

PersonAsks ==
  /\ step = "none" /\ word[2] < MostTimes
  /\ \/ chat = "rests" /\ step' = "copies" /\ answer' = "none"
     \/ chat = "works" /\ step' = "none" /\ answer' = "at work"
  /\ agreed' \in (IF file = "none" THEN {FALSE} ELSE BOOLEAN)
  /\ UNCHANGED <<chat, file, word, before, told, unsaid, lost>>
CopyFails ==
  /\ step = "copies" /\ step' = "none" /\ answer' = "refused"
  /\ UNCHANGED <<chat, file, word, before, told, unsaid, consent>>
WordIsKeptFirst ==
  /\ step = "copies" /\ step' = "lands"
  /\ before' = word /\ word' = <<"going back", word[2] + 1>>
  /\ UNCHANGED <<chat, file, told, unsaid, answer, consent>>
Lands ==
  /\ step = "lands" /\ (file = "none" \/ agreed)
  /\ step' = "landed" /\ file' = "project's" /\ unsaid' = TRUE
  /\ lost' = (lost \/ (file = "chat's" /\ ~agreed))
  /\ UNCHANGED <<chat, word, before, told, answer, agreed>>
DoesNotLand ==
  /\ step = "lands" /\ step' = "none" /\ answer' = "refused"
  /\ word' \in {before, word}
  /\ UNCHANGED <<chat, file, before, told, unsaid, consent>>
Ends ==
  /\ step = "landed" /\ step' = "none"
  /\ \/ word' = <<"set back", word[2]>> /\ answer' = "done"
     \/ word' = word /\ answer' = "refused"
  /\ UNCHANGED <<chat, file, before, told, unsaid, consent>>
NessaStops ==
  /\ chat' = "rests" /\ step' = "none" /\ answer' = "none"
  /\ UNCHANGED <<file, word, before, told, unsaid, consent>>

Next ==
  \/ TurnBegins \/ AgentWrites \/ ProgramWrites \/ TurnEnds
  \/ PersonAsks \/ CopyFails \/ WordIsKeptFirst \/ Lands \/ DoesNotLand
  \/ Ends \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"rests", "works"}
  /\ step \in {"none", "copies", "lands", "landed"}
  /\ file \in {"none", "half", "chat's", "project's"}
  /\ word \in Words /\ before \in Words /\ told \in Words
  /\ unsaid \in BOOLEAN /\ agreed \in BOOLEAN /\ lost \in BOOLEAN
  /\ answer \in {"none", "at work", "refused", "done"}
NotWhileItWorks == chat = "works" => step = "none"
TheAgentKnows == chat = "works" => ~unsaid
NeverHalf == file # "half"
NothingLostUnasked == ~lost
DoneIsDone == answer = "done" => word[1] = "set back"
WordOfAFile == word[1] \in {"copied", "set back"} => file # "none"
=============================================================================
