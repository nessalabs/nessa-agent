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
  /\ field = "asRead"
  /\ basis[c] = "latest"

Answered(c, said) == [answer EXCEPT ![c] = IF @ = None THEN said ELSE @]

Begin(c) ==
  /\ Waits(c)
  /\ MayType(c)
  /\ typing' = c
  /\ step' = "ready"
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
  /\ step = "ready"
  /\ MayType(typing)
  /\ clip = "nessa"
  /\ step' = "pressed"
  /\ pastes' = [pastes EXCEPT ![typing] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ wrong' = IF wrong # {} THEN wrong
               ELSE ({field} \cap Changes)
                    \cup (IF basis[typing] = "latest" THEN {} ELSE {"unseen"})
                    \cup (IF stuck THEN {"stuck"} ELSE {})
  /\ UNCHANGED <<field, knows, basis, typing, answer, clip, back, stuck>>

AppPastes ==
  /\ step = "pressed"
  /\ step' = "shown"
  /\ wrong' = IF wrong = {} /\ clip # "nessa" THEN {"clip"} ELSE wrong
  /\ UNCHANGED <<field, knows, basis, typing, pastes, answer, clip, back, stuck>>

PutBack == IF clip = "nessa" THEN back ELSE clip

LostCopy ==
  IF wrong = {} /\ "new" \in {clip, back} /\ clip' # "new" THEN {"copy"} ELSE wrong

GiveUp ==
  /\ step = "ready"
  /\ ~(MayType(typing) /\ clip = "nessa")
  /\ answer' = Answered(typing, "refused")
  /\ clip' = PutBack
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ wrong' = LostCopy
  /\ UNCHANGED <<field, knows, basis, pastes, back, stuck>>

Finish ==
  /\ step = "shown"
  /\ answer' = Answered(typing, IF field = "edited" THEN "unsure" ELSE "typed")
  /\ field' = IF field \in {"asRead", "edited"} THEN "asRead" ELSE field
  /\ knows' = (answer[typing] = None /\ field # "edited")
  /\ basis' = Outdated
  /\ clip' = PutBack
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ wrong' = LostCopy
  /\ UNCHANGED <<pastes, back, stuck>>

StopWaiting ==
  /\ step = "pressed"
  /\ answer' = Answered(typing, "unsure")
  /\ stuck' = TRUE
  /\ field' = "over"
  /\ knows' = FALSE
  /\ clip' = PutBack
  /\ wrong' = LostCopy
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ UNCHANGED <<basis, pastes, back>>

SomethingChanges ==
  /\ field = "asRead"
  /\ step # "pressed"
  /\ field' \in Changes
  /\ UNCHANGED <<knows, basis, typing, step, pastes, wrong, answer, clip, back, stuck>>

PersonComesBack ==
  /\ field \in {"elsewhere", "keys"}
  /\ field' = "asRead"
  /\ UNCHANGED <<knows, basis, typing, step, pastes, wrong, answer, clip, back, stuck>>

PersonCopies ==
  /\ step \in {"ready", "shown"}
  /\ clip' = "new"
  /\ clip = "nessa"
  /\ UNCHANGED <<field, knows, basis, typing, step, pastes, wrong, answer, back, stuck>>

Types == PressPaste \/ AppPastes \/ StopWaiting \/ GiveUp \/ Finish

StillRight ==
  /\ wrong = {}
  /\ \A c \in Commands : pastes[c] <= 1
  /\ step = "idle" => clip # "nessa"

Step ==
  \/ Types
  \/ AgentReads
  \/ SomethingChanges
  \/ PersonComesBack
  \/ PersonCopies
  \/ \E c \in Commands :
       AgentAsks(c) \/ GatewayGivesUp(c) \/ Begin(c) \/ Refuse(c)

Next == StillRight /\ Step

Fairness ==
  /\ WF_vars(Types)
  /\ \A c \in Commands : WF_vars(GatewayGivesUp(c))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ field \in {"unread", "asRead"} \cup Changes
  /\ knows \in BOOLEAN
  /\ basis \in [Commands -> {None, "latest", "older"}]
  /\ typing \in 0..Last
  /\ step \in {"idle", "ready", "pressed", "shown"}
  /\ pastes \in [Commands -> 0..2]
  /\ wrong \subseteq Changes \cup {"unseen", "clip", "copy", "stuck"}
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

RefusedTypedNothing == \A c \in Commands : answer[c] = "refused" => pastes[c] = 0

TypedIsTrue == \A c \in Commands : answer[c] = "typed" => pastes[c] >= 1

ClipboardComesBack == step = "idle" => clip # "nessa"

WhatWasCopiedIsKept == "copy" \notin wrong

TypingCanFinish == step # "idle" => ENABLED Types

EveryCommandIsAnswered ==
  \A c \in Commands : basis[c] # None ~> answer[c] # None

=============================================================================
