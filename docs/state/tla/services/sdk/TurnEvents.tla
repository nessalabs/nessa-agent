---------------- MODULE TurnEvents ----------------
EXTENDS Naturals
\* One Turn handle reading what its turn did. The engine publishes events
\* 1..Last and then settles the turn; it never waits for a reader. The handle
\* holds at most Room unread events. `next` is the next event it would give;
\* `seen` is what the caller was given and `told` is what it was told it had
\* missed. `late` is a handle that joined a turn already running.
CONSTANTS Last, Room
VARIABLES published, settled, open, late, next, seen, told, ended, result
vars == <<published, settled, open, late, next, seen, told, ended, result>>
Events == 1..Last
Init ==
  /\ published = 0 /\ settled = FALSE /\ open = FALSE /\ late = FALSE /\ next = 1
  /\ seen = {} /\ told = {} /\ ended = FALSE /\ result = "None"

OpenBeforeAdmission == ~open /\ published = 0 /\ ~settled
  /\ open' = TRUE /\ UNCHANGED <<published, settled, late, next, seen, told, ended, result>>
Publish ==
  /\ open /\ ~settled /\ published < Last /\ published' = published + 1
  /\ UNCHANGED <<settled, open, late, next, seen, told, ended, result>>
Settle ==
  /\ open /\ ~settled /\ settled' = TRUE
  /\ UNCHANGED <<published, open, late, next, seen, told, ended, result>>
\* A send repeated with the same id: a second handle on the same turn.
JoinAgain ==
  /\ open /\ ~late /\ late' = TRUE /\ next' = published + 1 /\ seen' = {}
  /\ told' = {} /\ ended' = FALSE /\ result' = "None"
  /\ UNCHANGED <<published, settled, open>>

Oldest == IF published > Room THEN published - Room + 1 ELSE 1
Skipped == next < Oldest \/ (late /\ next > 1 /\ seen \cup told = {})
TellSkipped ==
  /\ open /\ ~ended /\ Skipped
  /\ next' = IF next < Oldest THEN Oldest ELSE next
  /\ told' = told \cup {e \in Events : e < next' /\ e \notin seen}
  /\ UNCHANGED <<published, settled, open, late, seen, ended, result>>
Give ==
  /\ open /\ ~ended /\ ~Skipped /\ next <= published
  /\ seen' = seen \cup {next} /\ next' = next + 1
  /\ UNCHANGED <<published, settled, open, late, told, ended, result>>
End ==
  /\ open /\ ~ended /\ settled /\ ~Skipped /\ next > published /\ ended' = TRUE
  /\ UNCHANGED <<published, settled, open, late, next, seen, told, result>>
ReadResult ==
  /\ open /\ settled /\ result = "None" /\ result' = "Read"
  /\ UNCHANGED <<published, settled, open, late, next, seen, told, ended>>
Next == OpenBeforeAdmission \/ Publish \/ Settle \/ JoinAgain \/ TellSkipped \/ Give \/ End \/ ReadResult
Fairness == WF_vars(Settle) /\ WF_vars(TellSkipped \/ Give \/ End) /\ WF_vars(ReadResult)
Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ published \in 0..Last /\ settled \in BOOLEAN /\ open \in BOOLEAN /\ late \in BOOLEAN
  /\ next \in 1..(Last + 1) /\ seen \subseteq Events /\ told \subseteq Events /\ ended \in BOOLEAN
  /\ result \in {"None", "Read"}
GapIsTold == ended => seen \cup told = 1..published
GivenInOrder == seen \subseteq 1..(next - 1)
EndsOnlySettled == ended => settled
LastIsGiven == ended /\ ~late /\ published > 0 => published \in seen
ResultNeedsSettlement == result = "Read" => settled
ReaderCanFinish == open /\ settled => ended \/ ENABLED (TellSkipped \/ Give \/ End)
ResultCanBeRead == open /\ settled => result = "Read" \/ ENABLED ReadResult
ReaderEnds == open ~> ended
ResultArrives == open ~> (result = "Read")
=============================================================================
