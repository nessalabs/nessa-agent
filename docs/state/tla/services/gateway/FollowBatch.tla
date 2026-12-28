----------------------------- MODULE FollowBatch -----------------------------
EXTENDS Naturals

CONSTANT MaxHead

VARIABLES
  head,    \* the newest change
  seen,    \* the newest change when access was taken away, 0 while allowed
  watched, \* the source tells this follow when something changes
  dirty,   \* it said so since the last read began
  step,    \* what the follow is doing
  read,    \* the change its last read reached
  told     \* the change the last frame that was written reached

vars == <<head, seen, watched, dirty, step, read, told>>

Allowed == seen = 0
WatchesFirst == TRUE
MayGoOut == Allowed
NoticeAfterSending == dirty
LooksAgain == ~Allowed
WhenNotWritten == "ended"

Init ==
  /\ head = 1 /\ seen = 0 /\ watched = FALSE /\ dirty = FALSE
  /\ step = "opening" /\ read = 0 /\ told = 0

Change ==
  /\ head < MaxHead /\ head' = head + 1
  /\ dirty' = (dirty \/ watched)
  /\ UNCHANGED <<seen, watched, step, read, told>>
Revoke ==
  /\ Allowed /\ seen' = head
  /\ UNCHANGED <<head, watched, dirty, step, read, told>>
Watch ==
  /\ step = "opening"
  /\ watched' = WatchesFirst /\ step' = "asking"
  /\ UNCHANGED <<head, seen, dirty, read, told>>
Wake ==
  /\ step = "idle" /\ (dirty \/ LooksAgain)
  /\ dirty' = FALSE /\ step' = "asking"
  /\ UNCHANGED <<head, seen, watched, read, told>>
Admit ==
  /\ step = "asking"
  /\ step' = IF Allowed THEN "reading" ELSE "ended"
  /\ UNCHANGED <<head, seen, watched, dirty, read, told>>
Read ==
  /\ step = "reading"
  /\ read' = head /\ step' = "checking"
  /\ UNCHANGED <<head, seen, watched, dirty, told>>
Check ==
  /\ step = "checking"
  /\ step' = IF MayGoOut THEN "sending" ELSE "ended"
  /\ UNCHANGED <<head, seen, watched, dirty, read, told>>
Sent ==
  /\ step = "sending"
  /\ told' = read /\ step' = "idle" /\ watched' = TRUE
  /\ dirty' = NoticeAfterSending
  /\ UNCHANGED <<head, seen, read>>
NotWritten ==
  /\ step = "sending"
  /\ step' = WhenNotWritten
  /\ UNCHANGED <<head, seen, watched, dirty, read, told>>

Works == Watch \/ Wake \/ Admit \/ Read \/ Check \/ Sent
Next == Works \/ NotWritten \/ Change \/ Revoke
Spec == Init /\ [][Next]_vars /\ WF_vars(Works)

NothingMissed == (step = "idle" /\ ~dirty) => told = head
NothingReadAfterRevoke == ~Allowed => told <= seen
UpToDate == step = "ended" \/ (Allowed /\ told = head)
NeverStuck == ~ENABLED Works => UpToDate
Arrives == <>[]UpToDate
=============================================================================
