--------------------------- MODULE TypeWhereAsked ---------------------------
EXTENDS Naturals

CONSTANT Last

Commands == 1..Last

VARIABLES
  field,
  knows,
  basis,
  typing,
  step,
  pastes,
  wrong,
  answer,
  clip,
  back,
  stuck

vars == <<field, knows, basis, typing, step, pastes, wrong, answer, clip, back, stuck>>

None == "none"

Nobody == 0

Changes == {"elsewhere", "edited", "keys", "over"}

Init ==
  /\ field = "unread"
  /\ knows = FALSE
  /\ basis = [c \in Commands |-> None]
  /\ typing = Nobody
  /\ step = "idle"
  /\ pastes = [c \in Commands |-> 0]
  /\ wrong = {}
  /\ answer = [c \in Commands |-> None]
  /\ clip = "old"
  /\ back = "old"
  /\ stuck = FALSE

Outdated == [c \in Commands |-> IF basis[c] = "latest" THEN "older" ELSE basis[c]]

AgentReads ==
  /\ step = "idle"
  /\ field \in {"unread", "edited", "asRead"}
  /\ field = "asRead" => ~knows
  /\ field' = "asRead"
  /\ knows' = TRUE
  /\ basis' = Outdated
  /\ UNCHANGED <<typing, step, pastes, wrong, answer, clip, back, stuck>>

AgentAsks(c) ==
  /\ basis[c] = None
  /\ \A earlier \in 1..(c - 1) : answer[earlier] # None
  /\ basis' = [basis EXCEPT ![c] = IF knows THEN "latest" ELSE "older"]
  /\ UNCHANGED <<field, knows, typing, step, pastes, wrong, answer, clip, back, stuck>>

GatewayGivesUp(c) ==
  /\ basis[c] # None
  /\ answer[c] = None
  /\ answer' = [answer EXCEPT ![c] = "unsure"]
  /\ UNCHANGED <<field, knows, basis, typing, step, pastes, wrong, clip, back, stuck>>

Waits(c) ==
  /\ typing = Nobody
  /\ basis[c] # None
  /\ pastes[c] = 0
  /\ answer[c] \in {None, "unsure"}

MayType(c) ==
  /\ ~stuck
  /\ field = "asRead"
  /\ basis[c] = "latest"

Answered(c, said) == [answer EXCEPT ![c] = IF @ = None THEN said ELSE @]

Begin(c) ==
  /\ Waits(c)
  /\ MayType(c)
  /\ typing' = c
  /\ step' \in {"selected", "missed"}
  /\ back' = clip
  /\ clip' = "nessa"
  /\ UNCHANGED <<field, knows, basis, pastes, wrong, answer, stuck>>

Refuse(c) ==
  /\ Waits(c)
  /\ answer[c] = None
  /\ ~MayType(c)
  /\ answer' = Answered(c, "refused")
  /\ UNCHANGED <<field, knows, basis, typing, step, pastes, wrong, clip, back, stuck>>

PressPaste ==
  /\ step = "selected"
  /\ MayType(typing)
  /\ clip = "nessa"
  /\ step' = "pressed"
  /\ pastes' = [pastes EXCEPT ![typing] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ wrong' = IF wrong # {} THEN wrong
               ELSE ({field} \cap Changes)
                    \cup (IF basis[typing] = "latest" THEN {} ELSE {"unseen"})
                    \cup (IF stuck THEN {"stuck"} ELSE {})
                    \cup (IF step = "missed" THEN {"missed"} ELSE {})
  /\ UNCHANGED <<field, knows, basis, typing, answer, clip, back, stuck>>

AppPastes ==
  /\ step = "pressed"
  /\ step' = "shown"
  /\ wrong' = IF wrong = {} /\ clip # "nessa" THEN {"clip"} ELSE wrong
  /\ UNCHANGED <<field, knows, basis, typing, pastes, answer, clip, back, stuck>>

PutBack == IF clip = "nessa" THEN back ELSE clip

Settled(left) == IF left = "nessa" THEN left ELSE "old"

LostCopy ==
  IF wrong = {} /\ "new" \in {clip, back} /\ PutBack # "new" THEN {"copy"} ELSE wrong

GiveUp ==
  /\ step \in {"selected", "missed"}
  /\ step = "missed" \/ ~(MayType(typing) /\ clip = "nessa")
  /\ answer' = Answered(typing, IF field = "edited" THEN "unsure" ELSE "refused")
  /\ clip' = Settled(PutBack)
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ wrong' = IF wrong = {} /\ field = "edited" /\ answer'[typing] = "refused"
               THEN {"lost"}
               ELSE LostCopy
  /\ back' = "old"
  /\ UNCHANGED <<field, knows, basis, pastes, stuck>>

Finish ==
  /\ step = "shown"
  /\ answer' = Answered(typing, IF field = "edited" THEN "unsure" ELSE "typed")
  /\ field' = IF field \in {"asRead", "edited"} THEN "asRead" ELSE field
  /\ knows' = (answer[typing] = None /\ field # "edited")
  /\ basis' = Outdated
  /\ clip' = Settled(PutBack)
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ wrong' = LostCopy
  /\ back' = "old"
  /\ UNCHANGED <<pastes, stuck>>

StopWaiting ==
  /\ step = "pressed"
  /\ answer' = Answered(typing, "unsure")
  /\ stuck' = TRUE
  /\ knows' = FALSE
  /\ clip' = Settled(PutBack)
  /\ wrong' = LostCopy
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ back' = "old"
  /\ UNCHANGED <<field, basis, pastes>>

NextAsk ==
  /\ step = "idle"
  /\ field = "over"
  /\ field' = "unread"
  /\ knows' = FALSE
  /\ basis' = Outdated
  /\ UNCHANGED <<typing, step, pastes, wrong, answer, clip, back, stuck>>

SomethingChanges ==
  /\ field = "asRead"
  /\ field' \in IF step \in {"pressed", "shown"} THEN {"edited", "over"} ELSE Changes
  /\ UNCHANGED <<knows, basis, typing, step, pastes, wrong, answer, clip, back, stuck>>

PersonComesBack ==
  /\ field \in {"elsewhere", "keys"}
  /\ field' = "asRead"
  /\ UNCHANGED <<knows, basis, typing, step, pastes, wrong, answer, clip, back, stuck>>

PersonCopies ==
  /\ step \in {"selected", "missed", "shown"}
  /\ clip' = "new"
  /\ clip = "nessa"
  /\ UNCHANGED <<field, knows, basis, typing, step, pastes, wrong, answer, back, stuck>>

Types == PressPaste \/ AppPastes \/ StopWaiting \/ GiveUp \/ Finish

StillRight ==
  /\ wrong = {}
  /\ \A c \in Commands : pastes[c] <= 1 /\ (answer[c] = "typed" => pastes[c] = 1)
  /\ step = "idle" => clip # "nessa"

Step ==
  \/ Types
  \/ AgentReads
  \/ NextAsk
  \/ SomethingChanges
  \/ PersonComesBack
  \/ PersonCopies
  \/ \E c \in Commands :
       AgentAsks(c) \/ GatewayGivesUp(c) \/ Begin(c) \/ Refuse(c)

NothingLeftToDo ==
  /\ step = "idle"
  /\ \A c \in Commands :
       /\ answer[c] # None
       /\ basis[c] = "older" \/ answer[c] = "refused"

Next == StillRight /\ ~NothingLeftToDo /\ Step

Fairness ==
  /\ WF_vars(Types)
  /\ \A c \in Commands : WF_vars(GatewayGivesUp(c))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ field \in {"unread", "asRead"} \cup Changes
  /\ knows \in BOOLEAN
  /\ basis \in [Commands -> {None, "latest", "older"}]
  /\ typing \in 0..Last
  /\ step \in {"idle", "selected", "missed", "pressed", "shown"}
  /\ pastes \in [Commands -> 0..2]
  /\ wrong \subseteq Changes \cup {"unseen", "clip", "copy", "stuck", "missed", "lost"}
  /\ answer \in [Commands -> {None, "typed", "unsure", "refused"}]
  /\ clip \in {"old", "nessa", "new"}
  /\ back \in {"old", "nessa", "new"}
  /\ stuck \in BOOLEAN
  /\ (step = "idle") <=> (typing = Nobody)

OnlyTheAskedField == "elsewhere" \notin wrong

NotOverWhatThePersonWrote == "edited" \notin wrong

NotWhileKeysAreHeld == "keys" \notin wrong

NotOnceTheTurnIsKnownOver == "over" \notin wrong

OnlyFromWhatTheAgentSaw == "unseen" \notin wrong

NothingBehindAStuckPaste == "stuck" \notin wrong

OnlyNessasWords == "clip" \notin wrong

TypedOnce == \A c \in Commands : pastes[c] <= 1

OnlyOverTheWantedText == "missed" \notin wrong

RefusedTypedNothing ==
  /\ "lost" \notin wrong
  /\ \A c \in Commands : answer[c] = "refused" => pastes[c] = 0

TypedIsTrue == \A c \in Commands : answer[c] = "typed" => pastes[c] >= 1

ClipboardComesBack == step = "idle" => clip # "nessa"

WhatWasCopiedIsKept == "copy" \notin wrong

TypingCanFinish == step # "idle" => ENABLED Types

EveryCommandIsAnswered ==
  \A c \in Commands : basis[c] # None ~> answer[c] # None

=============================================================================
