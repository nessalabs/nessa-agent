--------------------------- MODULE ClickWhenAsked ---------------------------
EXTENDS Naturals

CONSTANT Last

Clicks == 1..Last

VARIABLES
  said,
  risky,
  now,
  phase,
  yes,
  world,
  shut,
  keys,
  presses,
  wrong,
  answer

vars == <<said, risky, now, phase, yes, world, shut, keys, presses, wrong, answer>>

None == "none"

Nobody == 0

Kinds == {"asked", "unsure", "changes"}

Off == {"moved", "busy", "over"}

Init ==
  /\ said = [c \in Clicks |-> None]
  /\ risky \in BOOLEAN
  /\ now = Nobody
  /\ phase = "idle"
  /\ yes = [c \in Clicks |-> None]
  /\ world = "same"
  /\ shut = FALSE
  /\ keys = FALSE
  /\ presses = [c \in Clicks |-> 0]
  /\ wrong = {}
  /\ answer = [c \in Clicks |-> None]

Heard(c) == {said[each] : each \in 1..c}

Kind(c) ==
  IF risky \/ "changes" \in Heard(c) THEN "changes"
  ELSE IF "unsure" \in Heard(c) THEN "unsure"
  ELSE "asked"

AgentAsks(c) ==
  /\ said[c] = None
  /\ \A earlier \in 1..(c - 1) : answer[earlier] # None
  /\ \E kind \in Kinds : said' = [said EXCEPT ![c] = kind]
  /\ UNCHANGED <<risky, now, phase, yes, world, shut, keys, presses, wrong, answer>>

Fresh(c) == said[c] # None /\ answer[c] = None /\ now # c

Refuse(c) ==
  /\ Fresh(c)
  /\ shut \/ now # Nobody \/ world # "same"
  /\ answer' = [answer EXCEPT ![c] = "refused"]
  /\ UNCHANGED <<said, risky, now, phase, yes, world, shut, keys, presses, wrong>>

Take(c) ==
  /\ Fresh(c)
  /\ ~shut
  /\ now = Nobody
  /\ world = "same"
  /\ now' = c
  /\ phase' = IF Kind(c) = "asked" THEN "agreed" ELSE "shown"
  /\ yes' = [yes EXCEPT ![c] = IF Kind(c) = "asked" THEN "free" ELSE None]
  /\ UNCHANGED <<said, risky, world, shut, keys, presses, wrong, answer>>

Arm ==
  /\ phase = "shown"
  /\ world = "same"
  /\ phase' = "armed"
  /\ keys' = TRUE
  /\ UNCHANGED <<said, risky, now, yes, world, shut, presses, wrong, answer>>

Agree(by) ==
  /\ phase' = "agreed"
  /\ yes' = [yes EXCEPT ![now] = by]
  /\ UNCHANGED <<said, risky, now, world, shut, keys, presses, wrong, answer>>

PersonSaysYes ==
  /\ phase = "armed"
  /\ Agree("person")

TimeIsUp ==
  /\ phase = "armed"
  /\ Kind(now) = "unsure"
  /\ Agree("time")

End(told) ==
  /\ answer' = [answer EXCEPT ![now] = told]
  /\ now' = Nobody
  /\ phase' = "idle"
  /\ keys' = FALSE

Stop ==
  /\ phase # "idle"
  /\ yes[now] # "free"
  /\ End("stopped")
  /\ shut' = TRUE
  /\ yes' = [yes EXCEPT ![now] = None]
  /\ UNCHANGED <<said, risky, world, presses, wrong>>

NobodyAnswers ==
  /\ phase \in {"shown", "armed"}
  /\ End("refused")
  /\ UNCHANGED <<said, risky, yes, world, shut, presses, wrong>>

CallOff ==
  /\ phase # "idle"
  /\ world # "same"
  /\ End("refused")
  /\ UNCHANGED <<said, risky, yes, world, shut, presses, wrong>>

Press ==
  /\ phase = "agreed"
  /\ world = "same"
  /\ presses' = [presses EXCEPT ![now] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ wrong' = wrong \cup ({world} \cap Off)
  /\ shut' = TRUE
  /\ \E told \in {"clicked", "unsure"} : End(told)
  /\ UNCHANGED <<said, risky, yes, world>>

SomethingChanges ==
  /\ world = "same"
  /\ ~shut
  /\ now # Nobody \/ answer[Last] = None
  /\ world' \in Off
  /\ UNCHANGED <<said, risky, now, phase, yes, shut, keys, presses, wrong, answer>>

ComesBack ==
  /\ world \in {"moved", "busy"}
  /\ phase = "idle"
  /\ world' = "same"
  /\ UNCHANGED <<said, risky, now, phase, yes, shut, keys, presses, wrong, answer>>

Host == Arm \/ Stop \/ NobodyAnswers \/ CallOff \/ Press \/ \E c \in Clicks : Refuse(c) \/ Take(c)

StillRight ==
  /\ wrong = {}
  /\ \A c \in Clicks :
       /\ presses[c] <= 1
       /\ presses[c] > 0 /\ Kind(c) = "changes" => yes[c] = "person"
  /\ \A c, d \in Clicks : presses[c] > 0 /\ presses[d] > 0 => c = d

Next ==
  /\ StillRight
  /\ \/ Host
     \/ PersonSaysYes
     \/ TimeIsUp
     \/ SomethingChanges
     \/ ComesBack
     \/ \E c \in Clicks : AgentAsks(c)

Fairness ==
  /\ WF_vars(NobodyAnswers \/ CallOff \/ Press)
  /\ WF_vars(\E c \in Clicks : Refuse(c) \/ Take(c))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ said \in [Clicks -> Kinds \cup {None}]
  /\ risky \in BOOLEAN
  /\ now \in 0..Last
  /\ phase \in {"idle", "shown", "armed", "agreed"}
  /\ yes \in [Clicks -> {None, "free", "time", "person"}]
  /\ world \in {"same"} \cup Off
  /\ shut \in BOOLEAN
  /\ keys \in BOOLEAN
  /\ presses \in [Clicks -> 0..2]
  /\ wrong \subseteq Off
  /\ answer \in [Clicks -> {None, "clicked", "refused", "stopped", "unsure"}]
  /\ (phase = "idle") <=> (now = Nobody)

Pressed(c) == presses[c] > 0

OneClickAnAsk ==
  /\ \A c \in Clicks : presses[c] <= 1
  /\ \A c, d \in Clicks : Pressed(c) /\ Pressed(d) => c = d

ChangesNeedAYes ==
  \A c \in Clicks : Pressed(c) /\ (risky \/ said[c] = "changes") => yes[c] = "person"

UnsureIsSeenFirst ==
  \A c \in Clicks : Pressed(c) /\ said[c] = "unsure" => yes[c] \in {"time", "person"}

NeverLooserThanBefore ==
  \A c, d \in Clicks :
    /\ c < d
    /\ Pressed(d)
    => /\ said[c] = "changes" => yes[d] = "person"
       /\ said[c] = "unsure" => yes[d] # "free"

NothingAfterAStop ==
  \A c, d \in Clicks : c < d /\ answer[c] = "stopped" => ~Pressed(d)

OnlyWhatWasShown == "moved" \notin wrong

NotWhileThePersonIsBusy == "busy" \notin wrong

NotOnceItIsOver == "over" \notin wrong

KeysGoBack == phase \notin {"armed", "agreed"} => ~keys

EscapeWorksUntilTheClick ==
  phase = "agreed" /\ yes[now] # "free" => keys

AnswerIsTrue ==
  \A c \in Clicks :
    /\ answer[c] = "clicked" => presses[c] = 1
    /\ answer[c] \in {"refused", "stopped"} => presses[c] = 0

EveryClickEnds ==
  \A c \in Clicks : said[c] # None ~> answer[c] # None

=============================================================================
