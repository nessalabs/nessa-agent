---- MODULE WebhookTurn ----
\* How one webhook starts its turn. A webhook goes to the chat that works on its
\* issue, or to the chat its address was made in. Which one that is can change at
\* any time. The computer can stop between any two steps, and a stop while the
\* turn starts leaves nobody able to say whether it did.
EXTENDS Naturals

KeepTheChat == TRUE
TryOneChatOnly == TRUE
SetAsideWhatNobodyKnows == TRUE
KeepTheAttempt == TRUE
OnlyDispatchedIsStarted == TRUE

VARIABLES
  route,   \* the chat that works on the issue now
  open,    \* chats that can take a message and whose record can be read
  chat,    \* the chat the computer saved for this webhook, or 0
  record,  \* what each chat's record of commands says about it
  turns,   \* turns it started in each chat
  step,    \* what is going on in memory, "rest" after a stop
  outcome  \* what was saved in the end
vars == <<route, open, chat, record, turns, step, outcome>>

Own == 1
Chats == 1..2

TypeOK ==
  /\ route \in Chats
  /\ open \subseteq Chats
  /\ chat \in 0..2
  /\ record \in [Chats -> {"none", "attempted", "settled", "refused"}]
  /\ turns \in [Chats -> 0..2]
  /\ step \in {"rest", "starting", "started"}
  /\ outcome \in {"open", "started", "aside", "unsure"}

Init ==
  /\ route \in Chats
  /\ open = Chats
  /\ chat = 0
  /\ record = [one \in Chats |-> "none"]
  /\ turns = [one \in Chats |-> 0]
  /\ step = "rest"
  /\ outcome = "open"

RouteChanges ==
  /\ route' = 3 - route
  /\ UNCHANGED <<open, chat, record, turns, step, outcome>>

ChatCloses ==
  /\ \E one \in open : open' = open \ {one}
  /\ UNCHANGED <<route, chat, record, turns, step, outcome>>

Working == outcome = "open" /\ step = "rest"

\* A repeated round picks again only when nothing was saved.
Picks ==
  /\ Working
  /\ chat = 0 \/ ~KeepTheChat
  /\ chat' = IF route \in open THEN route ELSE Own
  /\ UNCHANGED <<route, open, record, turns, step, outcome>>

Attempts ==
  /\ Working
  /\ chat # 0
  /\ chat \in open
  /\ record[chat] = "none"
  /\ record' = IF KeepTheAttempt THEN [record EXCEPT ![chat] = "attempted"] ELSE record
  /\ step' = "starting"
  /\ UNCHANGED <<route, open, chat, turns, outcome>>

TurnStarts ==
  /\ step = "starting"
  /\ turns' = [turns EXCEPT ![chat] = IF @ = 2 THEN 2 ELSE @ + 1]
  /\ step' = "started"
  /\ UNCHANGED <<route, open, chat, record, outcome>>

Settles ==
  /\ step = "started"
  /\ record' = [record EXCEPT ![chat] = "settled"]
  /\ step' = "rest"
  /\ UNCHANGED <<route, open, chat, turns, outcome>>

\* The chat may also settle an attempt without a turn.
SettlesWithoutATurn ==
  /\ step = "starting"
  /\ record' = [record EXCEPT ![chat] = "refused"]
  /\ step' = "rest"
  /\ UNCHANGED <<route, open, chat, turns, outcome>>

\* A stop, or a start that failed: neither says whether a turn began.
Stops ==
  /\ step # "rest"
  /\ step' = "rest"
  /\ UNCHANGED <<route, open, chat, record, turns, outcome>>

FindsItStarted ==
  /\ Working
  /\ chat # 0
  /\ chat \in open
  /\ record[chat] = "settled"
  /\ outcome' = "started"
  /\ UNCHANGED <<route, open, chat, record, turns, step>>

FindsItRefused ==
  /\ Working
  /\ chat # 0
  /\ chat \in open
  /\ record[chat] = "refused"
  /\ outcome' = IF OnlyDispatchedIsStarted THEN "aside" ELSE "started"
  /\ UNCHANGED <<route, open, chat, record, turns, step>>

FindsAnAttempt ==
  /\ Working
  /\ SetAsideWhatNobodyKnows
  /\ chat # 0
  /\ chat \in open
  /\ record[chat] = "attempted"
  /\ outcome' = "unsure"
  /\ UNCHANGED <<route, open, chat, record, turns, step>>

\* A chat that is gone, or whose record can't be read, answers the same whether or
\* not the turn had started.
IsRefused ==
  /\ Working
  /\ chat # 0
  /\ chat \notin open
  /\ IF TryOneChatOnly \/ chat = Own
     THEN outcome' = "unsure" /\ UNCHANGED chat
     ELSE chat' = Own /\ UNCHANGED outcome
  /\ UNCHANGED <<route, open, record, turns, step>>

\* Must be reachable: a probe expects each to break.
NeverUnsure == outcome # "unsure"
NeverStartedAfterAMove == ~(outcome = "started" /\ route # chat)

\* One webhook starts one turn, in one chat.
OneTurnInOneChat == turns[1] + turns[2] <= 1

\* What is saved as started did start.
StartedIsTrue ==
  (outcome = "started" => turns[chat] = 1)

\* What is saved as not started didn't start.
AsideIsTrue == outcome = "aside" => turns[1] + turns[2] = 0

\* A webhook never holds back the ones after it for good.
AlwaysAWayOn ==
  Working =>
    \/ ENABLED Picks
    \/ ENABLED Attempts
    \/ ENABLED FindsItStarted
    \/ ENABLED FindsItRefused
    \/ ENABLED FindsAnAttempt
    \/ ENABLED IsRefused

Next ==
  \/ RouteChanges
  \/ ChatCloses
  \/ Picks
  \/ Attempts
  \/ TurnStarts
  \/ Settles
  \/ SettlesWithoutATurn
  \/ Stops
  \/ FindsItStarted
  \/ FindsItRefused
  \/ FindsAnAttempt
  \/ IsRefused

Spec == Init /\ [][Next]_vars
====
