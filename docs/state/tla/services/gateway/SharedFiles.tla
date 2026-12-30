---------------------------- MODULE SharedFiles ----------------------------
EXTENDS Naturals

Files == {"first", "second"}
InProject == {"branch", "alike", "edited"}
VARIABLES choice, asked, canShare, copy, shared, known, step, working, late, hurt
vars == <<choice, asked, canShare, copy, shared, known, step, working, late, hurt>>

Init ==
  /\ choice \in BOOLEAN /\ asked = FALSE /\ canShare \in BOOLEAN
  /\ copy = [f \in Files |-> "none"] /\ shared = {} /\ known = {}
  /\ step = "idle" /\ working = FALSE /\ late = FALSE /\ hurt = FALSE

Start ==
  /\ step = "idle"
  /\ asked' = choice
  /\ step' = IF choice THEN "shares" ELSE "writes"
  /\ working' = choice /\ canShare' = (canShare /\ choice)
  /\ UNCHANGED <<choice, copy, shared, known, late, hurt>>
Share(f) ==
  /\ working /\ canShare /\ copy[f] = "none"
  /\ \E now \in InProject : copy' = [copy EXCEPT ![f] = now]
  /\ shared' = shared \cup {f}
  /\ UNCHANGED <<choice, asked, canShare, known, step, working, late, hurt>>
StopSharing ==
  /\ working
  /\ working' = FALSE /\ canShare' = FALSE
  /\ step' = IF late THEN "clears" ELSE "checks"
  /\ UNCHANGED <<choice, asked, copy, shared, known, late, hurt>>
Check ==
  /\ step = "checks" /\ ~late
  /\ known' = {f \in Files : copy[f] = "branch"} /\ step' = "writes"
  /\ UNCHANGED <<choice, asked, canShare, copy, shared, working, late, hurt>>
Write ==
  /\ step = "writes" /\ ~late
  /\ copy' = [f \in Files |-> IF f \in known THEN copy[f] ELSE "branch"]
  /\ shared' = shared \cap known /\ known' = {} /\ step' = "made"
  /\ UNCHANGED <<choice, asked, canShare, working, late, hurt>>
TimeRunsOut ==
  /\ step \in {"shares", "checks", "writes"} /\ ~late
  /\ late' = TRUE
  /\ step' = IF working THEN step ELSE "clears"
  /\ UNCHANGED <<choice, asked, canShare, copy, shared, known, working, hurt>>
Clear ==
  /\ step = "clears"
  /\ copy' = [f \in Files |-> "none"] /\ shared' = {} /\ known' = {} /\ step' = "gone"
  /\ UNCHANGED <<choice, asked, canShare, working, late, hurt>>

PersonChooses ==
  /\ choice' = ~choice
  /\ UNCHANGED <<asked, canShare, copy, shared, known, step, working, late, hurt>>
ChatWrites(f) ==
  /\ step = "made"
  /\ copy' = [copy EXCEPT ![f] = "chat"] /\ shared' = shared \ {f}
  /\ hurt' = hurt
  /\ UNCHANGED <<choice, asked, canShare, known, step, working, late>>

Next ==
  \/ Start \/ StopSharing \/ Check \/ Write \/ TimeRunsOut \/ Clear \/ PersonChooses
  \/ \E f \in Files : Share(f) \/ ChatWrites(f)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ choice \in BOOLEAN /\ asked \in BOOLEAN /\ canShare \in BOOLEAN
  /\ copy \in [Files -> {"none", "branch", "alike", "edited", "chat"}]
  /\ shared \subseteq Files /\ known \subseteq Files
  /\ step \in {"idle", "shares", "checks", "writes", "made", "clears", "gone"}
  /\ working \in BOOLEAN /\ late \in BOOLEAN /\ hurt \in BOOLEAN
HoldsTheBranch == step = "made" => \A f \in Files : copy[f] \in {"branch", "chat"}
ProjectIsLeftAlone == ~hurt
NothingComesBack == step = "gone" => \A f \in Files : copy[f] = "none"
SharesOnlyWhenAsked == shared # {} => asked
EndsOnlyWhenLate == step \in {"clears", "gone"} => late
AlwaysGoesOn ==
  step \in {"shares", "checks", "writes", "clears"} =>
    ENABLED (StopSharing \/ Check \/ Write \/ Clear)
=============================================================================
