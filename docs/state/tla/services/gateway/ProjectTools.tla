---------------------------- MODULE ProjectTools ----------------------------
EXTENDS Naturals

Tools == {"services", "database"}
Ways == {"helps", "always", "off"}
Cards == 1..2
None == 0

VARIABLES way, allowed, record, made, shown, working, added, asked, slips
vars == <<way, allowed, record, made, shown, working, added, asked, slips>>

Nothing == [stands |-> "none", card |-> None, tools |-> {}]

Init ==
  /\ way = [tool \in Tools |-> "helps"]
  /\ allowed = TRUE
  /\ record = Nothing
  /\ made = 0 /\ shown = {} /\ working = None
  /\ added = {} /\ asked = {} /\ slips = {}

Free == working = None

Chooses(tool, next) ==
  /\ Free
  /\ way' = [way EXCEPT ![tool] = next]
  /\ added' = IF next = "always" THEN added \cup {tool} ELSE added \ {tool}
  /\ UNCHANGED <<allowed, record, made, shown, working, asked, slips>>
Switches ==
  /\ Free
  /\ allowed' = ~allowed
  /\ UNCHANGED <<way, record, made, shown, working, added, asked, slips>>

MayAsk == record.stands \in {"none", "showing"}
Claims(named) ==
  /\ Free /\ made + 1 \in Cards
  /\ named # {} /\ allowed /\ MayAsk
  /\ \A tool \in named : way[tool] = "helps"
  /\ made' = made + 1 /\ working' = made + 1
  /\ record' = [stands |-> "showing", card |-> made + 1, tools |-> named]
  /\ slips' = slips
       \cup (IF \E tool \in named : way[tool] = "off" THEN {"off"} ELSE {})
       \cup (IF ~allowed THEN {"turned off"} ELSE {})
  /\ UNCHANGED <<way, allowed, shown, added, asked>>
Shows ==
  /\ ~Free /\ working \notin shown
  /\ shown' = shown \cup {working}
  /\ UNCHANGED <<way, allowed, record, made, working, added, asked, slips>>
CannotShow ==
  /\ ~Free /\ working \notin shown
  /\ record' = Nothing
  /\ working' = None
  /\ UNCHANGED <<way, allowed, made, shown, added, asked, slips>>
Opens ==
  /\ ~Free /\ working \in shown
  /\ record' = [record EXCEPT !.stands = "open"]
  /\ working' = None
  /\ asked' = asked \cup {working}
  /\ UNCHANGED <<way, allowed, made, shown, added, slips>>
Stops ==
  /\ ~Free
  /\ working' = None
  /\ UNCHANGED <<way, allowed, record, made, shown, added, asked, slips>>
Loses(card) ==
  /\ Free /\ card \in shown /\ record.card = card /\ record.stands = "showing"
  /\ shown' = shown \ {card}
  /\ UNCHANGED <<way, allowed, record, made, working, added, asked, slips>>

CanAnswer(card) ==
  /\ card \in shown /\ record.card = card /\ record.stands \in {"showing", "open"}
Adds(card, picked) ==
  /\ Free /\ CanAnswer(card) /\ picked # {} /\ picked \subseteq record.tools
  /\ record' = [record EXCEPT !.stands = "added"]
  /\ way' = [tool \in Tools |-> IF tool \in picked THEN "always" ELSE way[tool]]
  /\ added' = added \cup picked
  /\ asked' = asked \cup {card}
  /\ slips' = slips \cup (IF \E tool \in picked : way'[tool] # "always" THEN {"half"} ELSE {})
  /\ UNCHANGED <<allowed, made, shown, working>>
NotNow(card) ==
  /\ Free /\ CanAnswer(card)
  /\ record' = [record EXCEPT !.stands = "not_now"]
  /\ asked' = asked \cup {card}
  /\ UNCHANGED <<way, allowed, made, shown, working, added, slips>>

Next ==
  \/ Switches \/ Shows \/ CannotShow \/ Opens \/ Stops
  \/ \E tool \in Tools, next \in Ways : Chooses(tool, next)
  \/ \E named \in SUBSET Tools : Claims(named)
  \/ \E card \in Cards : Loses(card) \/ NotNow(card) \/ \E picked \in SUBSET Tools : Adds(card, picked)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ way \in [Tools -> Ways] /\ allowed \in BOOLEAN
  /\ record.stands \in {"none", "showing", "open", "added", "not_now"}
  /\ record.card \in Cards \cup {None} /\ record.tools \subseteq Tools
  /\ made \in Cards \cup {None} /\ working \in Cards \cup {None} /\ shown \subseteq Cards
AskedOnce == \A one, other \in asked : one = other
OneCardToAnswer == \A one, other \in Cards : CanAnswer(one) /\ CanAnswer(other) => one = other
NeverNamesWhatIsOff == "off" \notin slips
NotWhenTurnedOff == "turned off" \notin slips
AnswerIsWhole == "half" \notin slips
OnlyThePersonChooses == \A tool \in Tools : way[tool] = "always" => tool \in added
CanStillAsk == Free /\ record.card \notin shown => MayAsk
=============================================================================
