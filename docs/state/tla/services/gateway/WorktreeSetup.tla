--------------------------- MODULE WorktreeSetup ---------------------------
EXTENDS Naturals

Commands == {"first", "other"}
VARIABLES answer, lists, said, repeated, needs, card, folder, stands, programs, unasked, overturned
vars == <<answer, lists, said, repeated, needs, card, folder, stands, programs, unasked, overturned>>

Allowed(c) == answer = "yes" /\ c \in lists
Asks == answer # "no" /\ needs \notin lists

Init ==
  /\ answer = "none" /\ lists = {} /\ said = {} /\ repeated = FALSE
  /\ needs = "first" /\ card = "none" /\ folder = "none"
  /\ stands = "none" /\ programs = 0 /\ unasked = FALSE /\ overturned = FALSE

CardIsShown ==
  /\ Asks /\ card # needs /\ card' = needs
  /\ repeated' = (needs \in said)
  /\ UNCHANGED <<answer, lists, said, needs, folder, stands, programs, unasked, overturned>>
CardIsAnswered ==
  /\ card # "none" /\ card = needs /\ Asks
  /\ \/ /\ answer' = "yes" /\ lists' = lists \cup {card} /\ said' = said \cup {card}
     \/ /\ answer' = "no" /\ UNCHANGED <<lists, said>>
  /\ card' = "none"
  /\ overturned' = (answer = "no")
  /\ UNCHANGED <<repeated, needs, folder, stands, programs, unasked>>
SettingsAreChanged ==
  /\ answer # "none" /\ answer' \in {"no", "yes"}
  /\ UNCHANGED <<lists, said, repeated, needs, card, folder, stands, programs, unasked, overturned>>
ProjectNeedsOthers ==
  /\ needs' \in Commands \ {needs}
  /\ UNCHANGED <<answer, lists, said, repeated, card, folder, stands, programs, unasked, overturned>>
WorktreeIsMade ==
  /\ folder = "none" /\ folder' = "there"
  /\ IF Allowed(needs)
     THEN stands' = "running" /\ programs' = programs + 1 /\ unasked' = (answer # "yes" \/ needs \notin lists)
     ELSE UNCHANGED <<stands, programs, unasked>>
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, overturned>>
GoesWell ==
  /\ stands = "running" /\ programs > 0
  /\ stands' = "done" /\ programs' = programs - 1
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, unasked, overturned>>
Fails ==
  /\ stands = "running" /\ programs > 0
  /\ stands' = "failed" /\ programs' \in {programs - 1, programs}
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, unasked, overturned>>
LeftoversAreEnded ==
  /\ stands # "running" /\ programs > 0 /\ programs' = 0
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, stands, unasked, overturned>>
TryAgain ==
  /\ stands = "failed" /\ folder = "there" /\ Allowed(needs)
  /\ programs = 0
  /\ stands' = "running" /\ programs' = programs + 1
  /\ unasked' = (answer # "yes" \/ needs \notin lists)
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, overturned>>
Close ==
  /\ folder = "there" /\ stands = "failed" /\ programs = 0 /\ stands' = "none"
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, programs, unasked, overturned>>
NessaStops ==
  /\ folder # "gone" /\ programs' \in {0, programs}
  /\ stands' = IF stands = "running" THEN "failed" ELSE stands
  /\ folder' = IF folder = "going" THEN "there" ELSE folder
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, unasked, overturned>>
ChatIsDeleted ==
  /\ folder = "there" /\ folder' = "going"
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, stands, programs, unasked, overturned>>
SetupIsEnded ==
  /\ folder = "going" /\ stands = "running"
  /\ stands' = "failed" /\ programs' \in {0, programs}
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, folder, unasked, overturned>>
FolderGoes ==
  /\ folder = "going" /\ stands # "running" /\ programs = 0
  /\ folder' = "gone"
  /\ UNCHANGED <<answer, lists, said, repeated, needs, card, stands, programs, unasked, overturned>>

Next == CardIsShown \/ CardIsAnswered \/ SettingsAreChanged \/ ProjectNeedsOthers
  \/ WorktreeIsMade \/ GoesWell \/ Fails \/ LeftoversAreEnded \/ TryAgain \/ Close
  \/ NessaStops \/ ChatIsDeleted \/ SetupIsEnded \/ FolderGoes
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ answer \in {"none", "no", "yes"} /\ lists \subseteq Commands
  /\ said \subseteq Commands /\ repeated \in BOOLEAN /\ needs \in Commands
  /\ card \in {"none"} \cup Commands
  /\ folder \in {"none", "there", "going", "gone"}
  /\ stands \in {"none", "running", "failed", "done"}
  /\ programs \in 0..2 /\ unasked \in BOOLEAN /\ overturned \in BOOLEAN
RunsOnlyWhatIsAllowed == ~unasked
ANoHolds == ~overturned
AYesIsAskedOnce == ~repeated
OneAtATime == programs <= 1
NeverStuck == stands = "running" => programs > 0
NothingInAFolderThatWent == folder = "gone" => programs = 0
=============================================================================
