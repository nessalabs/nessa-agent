--------------------------- MODULE TypeWhereAsked ---------------------------
EXTENDS Naturals

CONSTANT Last

Commands == 1..Last

VARIABLES
  turn,
  at,
  edited,
  keys,
  typing,
  step,
  pastes,
  wrong,
  answer,
  clip,
  back,
  copied

vars == <<turn, at, edited, keys, typing, step, pastes, wrong, answer, clip,
          back, copied>>

None == "none"

Nobody == 0

Init ==
  /\ turn = "live"
  /\ at = "field"
  /\ edited = FALSE
  /\ keys = FALSE
  /\ typing = Nobody
  /\ step = "idle"
  /\ pastes = [c \in Commands |-> 0]
  /\ wrong = {}
  /\ answer = [c \in Commands |-> None]
  /\ clip = "old"
  /\ back = "old"
  /\ copied = FALSE

IsNext(c) ==
  /\ typing = Nobody
  /\ answer[c] = None
  /\ \A earlier \in 1..(c - 1) : answer[earlier] # None

MayType ==
  /\ turn = "live"
  /\ at = "field"
  /\ ~edited
  /\ ~keys

Begin(c) ==
  /\ IsNext(c)
  /\ MayType
  /\ typing' = c
  /\ step' = "ready"
  /\ back' = clip
  /\ clip' = "nessa"
  /\ UNCHANGED <<turn, at, edited, keys, pastes, wrong, answer, copied>>

Refuse(c) ==
  /\ IsNext(c)
  /\ ~MayType
  /\ answer' = [answer EXCEPT ![c] = "refused"]
  /\ UNCHANGED <<turn, at, edited, keys, typing, step, pastes, wrong, clip,
                 back, copied>>

Paste ==
  /\ step = "ready"
  /\ MayType
  /\ clip = "nessa"
  /\ step' = "pasted"
  /\ pastes' = [pastes EXCEPT ![typing] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ wrong' = IF wrong # {} THEN wrong
               ELSE (IF at # "field" THEN {"elsewhere"} ELSE {})
                    \cup (IF edited THEN {"edited"} ELSE {})
                    \cup (IF keys THEN {"keys"} ELSE {})
                    \cup (IF turn = "over" THEN {"over"} ELSE {})
                    \cup (IF clip # "nessa" THEN {"clip"} ELSE {})
  /\ UNCHANGED <<turn, at, edited, keys, typing, answer, clip, back, copied>>

PutBack == IF clip = "nessa" THEN back ELSE clip

GiveUp ==
  /\ step = "ready"
  /\ ~(MayType /\ clip = "nessa")
  /\ answer' = [answer EXCEPT ![typing] = "refused"]
  /\ clip' = PutBack
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ UNCHANGED <<turn, at, edited, keys, pastes, wrong, back, copied>>

Finish ==
  /\ step = "pasted"
  /\ answer' = [answer EXCEPT ![typing] = IF edited THEN "unsure" ELSE "typed"]
  /\ clip' = PutBack
  /\ typing' = Nobody
  /\ step' = "idle"
  /\ UNCHANGED <<turn, at, edited, keys, pastes, wrong, back, copied>>

AgentReads ==
  /\ step = "idle"
  /\ turn = "live"
  /\ edited
  /\ edited' = FALSE
  /\ UNCHANGED <<turn, at, keys, typing, step, pastes, wrong, answer, clip,
                 back, copied>>

PersonEdits ==
  /\ at = "field"
  /\ ~edited
  /\ edited' = TRUE
  /\ UNCHANGED <<turn, at, keys, typing, step, pastes, wrong, answer, clip,
                 back, copied>>

PersonMoves ==
  /\ at' = IF at = "field" THEN "elsewhere" ELSE "field"
  /\ UNCHANGED <<turn, edited, keys, typing, step, pastes, wrong, answer, clip,
                 back, copied>>

PersonCopies ==
  /\ step # "idle"
  /\ ~copied
  /\ copied' = TRUE
  /\ clip' = "new"
  /\ UNCHANGED <<turn, at, edited, keys, typing, step, pastes, wrong, answer,
                 back>>

PersonHoldsOrLetsGo ==
  /\ keys' = ~keys
  /\ UNCHANGED <<turn, at, edited, typing, step, pastes, wrong, answer, clip,
                 back, copied>>

TurnEnds ==
  /\ turn = "live"
  /\ turn' = "over"
  /\ UNCHANGED <<at, edited, keys, typing, step, pastes, wrong, answer, clip,
                 back, copied>>

Host == Paste \/ GiveUp \/ Finish

Next ==
  \/ Host
  \/ AgentReads
  \/ PersonEdits
  \/ PersonMoves
  \/ PersonCopies
  \/ PersonHoldsOrLetsGo
  \/ TurnEnds
  \/ \E c \in Commands : Begin(c) \/ Refuse(c)

Fairness ==
  /\ WF_vars(Host)
  /\ \A c \in Commands : SF_vars(Begin(c) \/ Refuse(c))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ turn \in {"live", "over"}
  /\ at \in {"field", "elsewhere"}
  /\ edited \in BOOLEAN
  /\ keys \in BOOLEAN
  /\ typing \in 0..Last
  /\ step \in {"idle", "ready", "pasted"}
  /\ pastes \in [Commands -> 0..2]
  /\ wrong \subseteq {"elsewhere", "edited", "keys", "over", "clip"}
  /\ answer \in [Commands -> {None, "typed", "unsure", "refused"}]
  /\ clip \in {"old", "nessa", "new"}
  /\ back \in {"old", "nessa", "new"}
  /\ copied \in BOOLEAN
  /\ (step = "idle") <=> (typing = Nobody)

OnlyTheAskedField == "elsewhere" \notin wrong

NotOverWhatThePersonWrote == "edited" \notin wrong

NotWhileKeysAreHeld == "keys" \notin wrong

NotAfterTheTurn == "over" \notin wrong

OnlyNessasWords == "clip" \notin wrong

TypedOnce == \A c \in Commands : pastes[c] <= 1

RefusedTypedNothing == \A c \in Commands : answer[c] = "refused" => pastes[c] = 0

TypedIsTrue == \A c \in Commands : answer[c] \in {"typed", "unsure"} => pastes[c] >= 1

ClipboardComesBack == step = "idle" => clip # "nessa"

WhatWasCopiedIsKept == copied /\ step = "idle" => clip = "new"

TypingCanFinish == step # "idle" => ENABLED Host

EveryCommandIsAnswered == \A c \in Commands : answer[c] = None ~> answer[c] # None

=============================================================================
