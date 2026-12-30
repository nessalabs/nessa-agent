--------------------------- MODULE PlaceByItself ---------------------------
EXTENDS Naturals

VARIABLES open, copy, chat, step, seen, tries, leftOut, moved
vars == <<open, copy, chat, step, seen, tries, leftOut, moved>>

Init ==
  /\ open \in BOOLEAN
  /\ copy = "none" /\ chat = "none" /\ step = "idle" /\ seen = "none"
  /\ tries = 0 /\ leftOut = FALSE /\ moved = FALSE

Ask ==
  /\ step \in {"idle", "refused"} /\ tries < 3
  /\ tries' = tries + 1
  /\ step' = IF chat = "none" THEN "looks" ELSE "idle"
  /\ UNCHANGED <<open, copy, chat, seen, leftOut, moved>>
Look ==
  /\ step = "looks" /\ seen = "none" /\ copy # "half"
  /\ seen' = IF copy = "made" THEN "has one" ELSE IF open THEN "open" ELSE "clean"
  /\ UNCHANGED <<open, copy, chat, step, tries, leftOut, moved>>
CannotLook ==
  /\ step = "looks" /\ seen = "none" /\ copy = "none"
  /\ seen' = "open"
  /\ UNCHANGED <<open, copy, chat, step, tries, leftOut, moved>>
ClearHalf ==
  /\ step = "looks" /\ copy = "half"
  /\ \/ copy' = "none" /\ step' = "looks"
     \/ copy' = "half" /\ step' = "refused"
  /\ UNCHANGED <<open, chat, seen, tries, leftOut, moved>>
Decide ==
  /\ step = "looks" /\ seen # "none"
  /\ step' = IF seen = "clean" THEN "makes" ELSE "opens"
  /\ leftOut' = (leftOut \/ (seen = "open" /\ step' = "makes"))
  /\ UNCHANGED <<open, copy, chat, seen, tries, moved>>
Make ==
  /\ step = "makes"
  /\ \/ copy' = "made" /\ step' = "opens"
     \/ copy' = "none" /\ step' = "opens"
     \/ copy' = "half" /\ step' = "refused"
  /\ seen' = "none"
  /\ UNCHANGED <<open, chat, tries, leftOut, moved>>
Opens ==
  /\ step = "opens"
  /\ chat' = IF copy = "made" THEN "in its copy" ELSE "in the folder"
  /\ moved' = (moved \/ (chat # "none" /\ chat # chat'))
  /\ step' = "idle" /\ seen' = "none"
  /\ UNCHANGED <<open, copy, tries, leftOut>>
OpeningFails ==
  /\ step = "opens"
  /\ step' = "idle" /\ seen' = "none"
  /\ UNCHANGED <<open, copy, chat, tries, leftOut, moved>>
Restart ==
  /\ step # "idle"
  /\ step' = "idle" /\ seen' = "none"
  /\ copy' \in IF step = "makes" THEN {copy, "half"} ELSE {copy}
  /\ UNCHANGED <<open, chat, tries, leftOut, moved>>

PersonEdits ==
  /\ open' = ~open
  /\ UNCHANGED <<copy, chat, step, seen, tries, leftOut, moved>>
KeeperTakesIt ==
  /\ copy # "none" /\ chat = "none" /\ step \in {"idle", "refused"}
  /\ copy' = "none" /\ step' = "idle"
  /\ UNCHANGED <<open, chat, seen, tries, leftOut, moved>>

Next ==
  \/ Ask \/ Look \/ CannotLook \/ ClearHalf \/ Decide \/ Make \/ Opens \/ OpeningFails \/ Restart
  \/ PersonEdits \/ KeeperTakesIt
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ open \in BOOLEAN /\ copy \in {"none", "half", "made"}
  /\ chat \in {"none", "in its copy", "in the folder"}
  /\ step \in {"idle", "looks", "makes", "opens", "refused"}
  /\ seen \in {"none", "has one", "open", "clean"}
  /\ tries \in 0..3
  /\ leftOut \in BOOLEAN /\ moved \in BOOLEAN
NothingLeftOut == ~leftOut
WorksInItsOnlyPlace ==
  /\ chat = "in the folder" => copy = "none"
  /\ chat = "in its copy" => copy = "made"
StaysWhereItStarted == ~moved
RefusedOnlyForWhatIsLeft == step = "refused" => copy = "half"
AlwaysGoesOn ==
  step \notin {"idle", "refused"} =>
    ENABLED (Look \/ CannotLook \/ ClearHalf \/ Decide \/ Make \/ Opens)
=============================================================================
