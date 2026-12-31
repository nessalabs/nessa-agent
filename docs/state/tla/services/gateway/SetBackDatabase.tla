------------------------- MODULE SetBackDatabase -------------------------
EXTENDS Naturals, Sequences

CONSTANT MostTimes

VARIABLES chat, step, file, word, before, told, unsaid, answer, agreed, lost,
          sent, by, kept, landed, twice
requests == <<sent, by, kept, landed, twice>>
consent == <<agreed, lost, requests>>
vars == <<chat, step, file, word, before, told, unsaid, answer, consent>>

Kinds == {"missing", "copied", "going back", "set back"}
Words == Kinds \X (0..MostTimes)
Nothing == <<"none", 0>>

Init ==
  /\ chat = "rests" /\ step = "none"
  /\ \/ file = "chat's" /\ word = <<"copied", 0>>
     \/ file = "none" /\ word = <<"missing", 0>>
  /\ before = Nothing /\ told = word /\ unsaid = FALSE /\ answer = "none"
  /\ agreed = FALSE /\ lost = FALSE
  /\ sent = 0 /\ by = 0 /\ kept = <<>> /\ landed = {}
  /\ twice = FALSE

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

Kept == {kept[at] : at \in DOMAIN kept}
IsOver == step' = "none" /\ by' = 0 /\ agreed' = FALSE /\ before' = Nothing
Asks(request) ==
  /\ \/ /\ chat = "rests" /\ step' = "copies" /\ answer' = "none"
        /\ agreed' \in (IF file = "none" THEN {FALSE} ELSE BOOLEAN)
        /\ by' = request
     \/ /\ chat = "works" /\ answer' = "at work"
        /\ UNCHANGED <<step, agreed, by>>
  /\ UNCHANGED <<chat, file, word, before, told, unsaid, lost>>
  /\ UNCHANGED <<kept, landed, twice>>
PersonAsks ==
  /\ step = "none" /\ word[2] < MostTimes /\ sent < MostTimes
  /\ sent' = sent + 1 /\ Asks(sent + 1)
IsSentAgain ==
  /\ step = "none" /\ word[2] < MostTimes
  /\ \E request \in (1..sent) \ Kept : Asks(request)
  /\ UNCHANGED sent
IsAnsweredAgain ==
  /\ step = "none"
  /\ \E request \in Kept :
       answer' = IF word[1] = "set back" /\ request = kept[Len(kept)]
                 THEN "done" ELSE "refused"
  /\ UNCHANGED <<chat, step, file, word, before, told, unsaid, consent>>
CopyFails ==
  /\ step = "copies" /\ IsOver /\ answer' = "refused"
  /\ UNCHANGED <<chat, file, word, told, unsaid, lost>>
  /\ UNCHANGED <<sent, kept, landed, twice>>
WordIsKeptFirst ==
  /\ step = "copies" /\ step' = "lands"
  /\ before' = word /\ word' = <<"going back", word[2] + 1>>
  /\ kept' = Append(kept, by)
  /\ UNCHANGED <<chat, file, told, unsaid, answer, agreed, lost>>
  /\ UNCHANGED <<sent, by, landed, twice>>
Lands ==
  /\ step = "lands" /\ (file = "none" \/ agreed)
  /\ step' = "landed" /\ file' = "project's" /\ unsaid' = TRUE
  /\ lost' = (lost \/ (file = "chat's" /\ ~agreed))
  /\ twice' = (twice \/ by \in landed) /\ landed' = landed \cup {by}
  /\ UNCHANGED <<chat, word, before, told, answer, agreed, sent, by, kept>>
DoesNotLand ==
  /\ step = "lands" /\ IsOver /\ answer' = "refused"
  /\ \/ /\ word' = before
        /\ kept' = SubSeq(kept, 1, Len(kept) - 1)
     \/ UNCHANGED <<word, kept>>
  /\ UNCHANGED <<chat, file, told, unsaid, lost, sent, landed, twice>>
Ends ==
  /\ step = "landed" /\ IsOver
  /\ \/ word' = <<"set back", word[2]>> /\ answer' = "done"
     \/ word' = word /\ answer' = "refused"
  /\ UNCHANGED <<chat, file, told, unsaid, lost, sent, kept, landed, twice>>
NessaStops ==
  /\ chat' = "rests" /\ IsOver /\ answer' = "none"
  /\ UNCHANGED <<file, word, told, unsaid, lost, sent, kept, landed, twice>>

Next ==
  \/ TurnBegins \/ AgentWrites \/ ProgramWrites \/ TurnEnds
  \/ PersonAsks \/ IsSentAgain \/ IsAnsweredAgain \/ CopyFails
  \/ WordIsKeptFirst \/ Lands \/ DoesNotLand \/ Ends \/ NessaStops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"rests", "works"}
  /\ step \in {"none", "copies", "lands", "landed"}
  /\ file \in {"none", "half", "chat's", "project's"}
  /\ word \in Words /\ before \in Words \cup {Nothing} /\ told \in Words
  /\ unsaid \in BOOLEAN /\ agreed \in BOOLEAN /\ lost \in BOOLEAN
  /\ answer \in {"none", "at work", "refused", "done"}
  /\ sent \in 0..MostTimes /\ by \in 0..sent
  /\ kept \in Seq(1..sent)
  /\ landed \subseteq 1..sent /\ twice \in BOOLEAN
NotWhileItWorks == chat = "works" => step = "none"
TheAgentKnows == chat = "works" => ~unsaid
NeverHalf == file # "half"
NothingLostUnasked == ~lost
OnceForEachRequest == ~twice
DoneIsDone == answer = "done" => word[1] = "set back"
WordOfAFile == word[1] \in {"copied", "set back"} => file # "none"
=============================================================================
