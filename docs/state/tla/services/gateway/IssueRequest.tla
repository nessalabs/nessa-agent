---- MODULE IssueRequest ----
\* One request to open an issue with a lead chat, sent up to three times: again
\* after a lost answer, or while the first is still under way. The request names
\* the issue and the chat, so every try means the same two. What the store
\* refuses can change in between, and a save may not tell how it ended.
EXTENDS Naturals

Tries == 1..3

VARIABLES at, issue, saves, chat, starts, refuses, told, led, saw
vars == <<at, issue, saves, chat, starts, refuses, told, led, saw>>

\* at[t]: where try t is. issue: it is stored. saves: how often a row was
\* written. chat: none, open, broken (its start broke
\* off) or deleted. starts: how often a chat was made.
\* refuses: the store would refuse the issue now. told[t]: what t was answered.
\* led: the stored issue has its lead. saw[t]: whether the issue was stored, and
\* the chat deleted, when t passed there.

Init ==
  /\ at = [t \in Tries |-> "idle"] /\ issue = FALSE /\ saves = 0
  /\ chat = "none" /\ starts = 0 /\ refuses \in BOOLEAN
  /\ told = [t \in Tries |-> "nothing"] /\ led = FALSE
  /\ saw = [t \in Tries |-> "nothing"]

\* Controls replace these.
LooksFirst == TRUE
SameChat == TRUE
KeepsWhenUnsure == TRUE
KeepsWhenBusy == TRUE
SeesDeleted == TRUE
SeesBroken == TRUE

End(t, what) == at' = [at EXCEPT ![t] = "done"] /\ told' = [told EXCEPT ![t] = what]

Look(t) ==
  /\ at[t] = "idle"
  /\ IF LooksFirst /\ issue
     THEN End(t, "issue")
     ELSE at' = [at EXCEPT ![t] = "start"] /\ UNCHANGED told
  /\ saw' = [saw EXCEPT ![t] = IF issue /\ ~LooksFirst THEN "issue" ELSE @]
  /\ UNCHANGED <<issue, saves, chat, starts, refuses, led>>

\* The last way out is a start that failed, or that another try still holds.
Start(t) ==
  /\ at[t] = "start"
  /\ \/ /\ chat = "none" \/ ~SameChat
        /\ chat' = "open" /\ starts' = starts + 1
        /\ at' = [at EXCEPT ![t] = "save"] /\ UNCHANGED told
     \/ /\ chat = "open" /\ SameChat
        /\ at' = [at EXCEPT ![t] = "save"] /\ UNCHANGED <<chat, starts, told>>
     \/ /\ chat = "deleted" /\ SameChat
        /\ IF SeesDeleted
           THEN End(t, "refused")
           ELSE at' = [at EXCEPT ![t] = "save"] /\ UNCHANGED told
        /\ UNCHANGED <<chat, starts>>
     \/ /\ chat = "none" /\ SameChat
        /\ chat' = "broken" /\ starts' = starts + 1 /\ End(t, "unknown")
     \/ /\ chat = "broken"
        /\ UNCHANGED starts
        /\ IF SeesBroken
           THEN End(t, "refused") /\ chat' = "deleted"
           ELSE at' = [at EXCEPT ![t] = "save"] /\ UNCHANGED <<chat, told>>
     \/ /\ End(t, "unknown") /\ UNCHANGED starts
        /\ IF KeepsWhenBusy \/ chat = "none" THEN UNCHANGED chat ELSE chat' = "deleted"
  /\ saw' = [saw EXCEPT ![t] = IF at'[t] = "save" /\ chat = "deleted" THEN "deleted" ELSE @]
  /\ UNCHANGED <<issue, saves, refuses, led>>

Save(t) ==
  /\ at[t] = "save"
  /\ \/ /\ issue /\ End(t, "issue") /\ UNCHANGED <<issue, saves, led>>
     \/ /\ ~issue /\ ~refuses
        /\ issue' = TRUE /\ saves' = saves + 1 /\ led' = TRUE
        /\ \E what \in {"issue", "unknown"} : End(t, what)
     \/ /\ ~issue /\ refuses
        /\ at' = [at EXCEPT ![t] = "takeAway"] /\ UNCHANGED <<issue, saves, led, told>>
     \/ /\ ~issue
        /\ IF KeepsWhenUnsure
           THEN End(t, "unknown")
           ELSE /\ at' = [at EXCEPT ![t] = "takeAway"]
                /\ told' = [told EXCEPT ![t] = "unknown"]
        /\ UNCHANGED <<issue, saves, led>>
  /\ UNCHANGED <<chat, starts, refuses, saw>>

\* A chat that leads the issue by now is left alone.
TakeAway(t) ==
  /\ at[t] = "takeAway"
  /\ IF led
     THEN End(t, "unknown") /\ UNCHANGED chat
     ELSE /\ End(t, IF told[t] = "unknown" THEN "unknown" ELSE "refused")
          /\ chat' = "deleted"
  /\ UNCHANGED <<issue, saves, starts, refuses, led, saw>>

\* The relay ends a lead whose chat is gone.
EndDeadLead ==
  /\ led /\ chat = "deleted" /\ led' = FALSE
  /\ UNCHANGED <<at, issue, saves, chat, starts, refuses, told, saw>>

Change ==
  /\ \E t \in Tries : at[t] # "done"
  /\ ~issue /\ refuses' = ~refuses
  /\ UNCHANGED <<at, issue, saves, chat, starts, told, led, saw>>

Next ==
  \/ \E t \in Tries : Look(t) \/ Start(t) \/ Save(t) \/ TakeAway(t)
  \/ EndDeadLead \/ Change

Spec == Init /\ [][Next]_vars /\ WF_vars(EndDeadLead)

\* However often it is sent, the request opens one issue and starts one chat.
OneIssue == saves <= 1
OneChat == starts <= 1

\* Who is told of the issue finds it stored, and a refusal that says nothing
\* happened is told only by a try that stored nothing.
ToldWhatIs == \A t \in Tries : told[t] = "issue" => issue

\* A try that comes when the issue is stored asks for no chat.
StoredIsFound == \A t \in Tries : saw[t] # "issue"

\* A start or a save whose end isn't known leaves the chat for the next try.
\* Only a try that was refused for good takes it away.
UnsureKeepsChat ==
  chat = "deleted" => \E t \in Tries : told[t] = "refused"

\* No try goes on with a chat that was already gone.
NoDeadStart == \A t \in Tries : saw[t] # "deleted"

\* No issue is led by a chat whose start broke off.
NoBrokenLead == led => chat # "broken"

\* A lead that is gone doesn't stay on the issue.
NoDeadLead == (led /\ chat = "deleted") ~> (~led \/ chat # "deleted")
====
