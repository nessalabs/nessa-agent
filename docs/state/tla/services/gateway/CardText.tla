------------------------------ MODULE CardText ------------------------------
EXTENDS Naturals

CONSTANT MaxVersion

VARIABLES version, card, text, told, twice, misheard, crossed

vars == <<version, card, text, told, twice, misheard, crossed>>

None == "none"

Init ==
  /\ version = 1
  /\ card = "open"
  /\ text = None
  /\ told = None
  /\ twice = FALSE
  /\ misheard = FALSE
  /\ crossed = FALSE

TextBegins ==
  /\ card = "open"
  /\ told = None
  /\ text = None
  /\ text' = "going"
  /\ twice' = (twice \/ text \in {"out", "unknown"})
  /\ UNCHANGED <<version, card, told, misheard, crossed>>

TextEnds ==
  /\ text = "going"
  /\ text' \in {"out", None, "unknown"}
  /\ UNCHANGED <<version, card, told, twice, misheard, crossed>>

GatewayRestarts ==
  /\ text' = IF text = "going" THEN "unknown" ELSE text
  /\ UNCHANGED <<version, card, told, twice, misheard, crossed>>

AgentIsToldSent ==
  /\ card = "open"
  /\ told = None
  /\ text = "out"
  /\ told' = "sent"
  /\ misheard' = (misheard \/ text # "out")
  /\ UNCHANGED <<version, card, text, twice, crossed>>

AgentIsToldAnotherButton ==
  /\ card = "open"
  /\ told = None
  /\ text \in {None, "unknown"}
  /\ told' = "other"
  /\ misheard' = (misheard \/ text \in {"going", "out"})
  /\ UNCHANGED <<version, card, text, twice, crossed>>

OtherTurnEnds ==
  /\ card = "open"
  /\ told = "other"
  /\ told' = None
  /\ UNCHANGED <<version, card, text, twice, misheard, crossed>>

MayBeWritten == told = "sent" \/ text \in {None, "unknown"}

AgentChanges ==
  /\ card = "open"
  /\ version < MaxVersion
  /\ MayBeWritten
  /\ version' = version + 1
  /\ text' = None
  /\ told' = None
  /\ crossed' = (crossed \/ (told # "sent" /\ text \in {"going", "out"}))
  /\ UNCHANGED <<card, twice, misheard>>

AgentEnds ==
  /\ card = "open"
  /\ MayBeWritten
  /\ card' = "ended"
  /\ crossed' = (crossed \/ (told # "sent" /\ text \in {"going", "out"}))
  /\ UNCHANGED <<version, text, told, twice, misheard>>

Next ==
  \/ TextBegins
  \/ TextEnds
  \/ GatewayRestarts
  \/ AgentIsToldSent
  \/ AgentIsToldAnotherButton
  \/ OtherTurnEnds
  \/ AgentChanges
  \/ AgentEnds

Spec == Init /\ [][Next]_vars /\ WF_vars(TextEnds)

TypeOK ==
  /\ version \in 1..MaxVersion
  /\ card \in {"open", "ended"}
  /\ text \in {None, "going", "out", "unknown"}
  /\ told \in {None, "sent", "other"}
  /\ twice \in BOOLEAN
  /\ misheard \in BOOLEAN
  /\ crossed \in BOOLEAN

TextGoesOutOnce == ~twice

AgentHearsWhatHappened == ~misheard

NoWriteOverASentText == ~crossed

ASentTextCanBeTold ==
  text = "out" /\ told = None => ENABLED AgentIsToldSent

GoingNeverSticks == text = "going" ~> text # "going"

=============================================================================
