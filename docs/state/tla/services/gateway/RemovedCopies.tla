--------------------------- MODULE RemovedCopies ---------------------------
EXTENDS Naturals

None == 9
VARIABLES home, aside, work, saved, kept, gone, step, canSave
vars == <<home, aside, work, saved, kept, gone, step, canSave>>

Init ==
  /\ home = "whole" /\ aside = "none" /\ work = 0 /\ saved = None /\ kept = TRUE
  /\ gone = "none" /\ step = "idle" /\ canSave \in BOOLEAN

MoveAside ==
  /\ step = "idle" /\ kept /\ gone = "none" /\ home = "whole" /\ aside = "none"
  /\ home' = "none" /\ aside' = "whole" /\ step' = "aside"
  /\ UNCHANGED <<work, saved, kept, gone, canSave>>
Refuse ==
  /\ step = "aside" /\ ~canSave
  /\ step' = "home"
  /\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>
Save ==
  /\ step = "aside" /\ canSave
  /\ saved' = work /\ step' = "saved"
  /\ UNCHANGED <<home, aside, work, kept, gone, canSave>>
WriteDown ==
  /\ step = "saved"
  /\ gone' = "clears" /\ step' = "written"
  /\ UNCHANGED <<home, aside, work, saved, kept, canSave>>
LetGo ==
  /\ step = "written"
  /\ kept' = FALSE /\ step' = "clears"
  /\ UNCHANGED <<home, aside, work, saved, gone, canSave>>
ClearPart ==
  /\ step = "clears" /\ aside = "whole"
  /\ aside' = "part"
  /\ UNCHANGED <<home, work, saved, kept, gone, step, canSave>>
ClearWhole ==
  /\ step = "clears" /\ aside = "part"
  /\ aside' = "none" /\ step' = "cleared"
  /\ UNCHANGED <<home, work, saved, kept, gone, canSave>>
IsClear ==
  /\ step = "cleared"
  /\ gone' = "clear" /\ step' = "idle"
  /\ UNCHANGED <<home, aside, work, saved, kept, canSave>>

BringBack ==
  /\ step = "idle" /\ ~kept /\ gone = "clear" /\ home = "none"
  /\ gone' = "clears" /\ step' = "makes"
  /\ UNCHANGED <<home, aside, work, saved, kept, canSave>>
MakePart ==
  /\ step = "makes" /\ aside = "none"
  /\ aside' = "part"
  /\ UNCHANGED <<home, work, saved, kept, gone, step, canSave>>
MakeWhole ==
  /\ step = "makes" /\ aside = "part"
  /\ aside' = "whole" /\ step' = "made"
  /\ UNCHANGED <<home, work, saved, kept, gone, canSave>>
KeepAgain ==
  /\ step = "made"
  /\ kept' = TRUE /\ step' = "home"
  /\ UNCHANGED <<home, aside, work, saved, gone, canSave>>
GoHome ==
  /\ step = "home" /\ home = "none"
  /\ home' = "whole" /\ aside' = "none" /\ step' = "there"
  /\ UNCHANGED <<work, saved, kept, gone, canSave>>
TakenMeanwhile ==
  /\ step = "home" /\ home = "other" /\ gone = "clears"
  /\ kept' = FALSE /\ step' = "clears"
  /\ UNCHANGED <<home, aside, work, saved, gone, canSave>>
DropGone ==
  /\ step = "there"
  /\ gone' = "none" /\ step' = "idle"
  /\ UNCHANGED <<home, aside, work, saved, kept, canSave>>

SomeoneWrites ==
  /\ home = "whole" /\ work < 1
  /\ work' = work + 1
  /\ UNCHANGED <<home, aside, saved, kept, gone, step, canSave>>
SomeoneTakesThePlace ==
  /\ home = "none" /\ home' = "other"
  /\ UNCHANGED <<aside, work, saved, kept, gone, step, canSave>>
SomeoneLeavesThePlace ==
  /\ home = "other" /\ home' = "none"
  /\ UNCHANGED <<aside, work, saved, kept, gone, step, canSave>>
Stops ==
  /\ step # "idle"
  /\ step' = "idle"
  /\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>

SettleHome ==
  /\ step = "idle" /\ kept /\ aside = "whole" /\ home = "none"
  /\ home' = "whole" /\ aside' = "none"
  /\ UNCHANGED <<work, saved, kept, gone, step, canSave>>
SettleThere ==
  /\ step = "idle" /\ kept /\ home = "whole" /\ gone # "none"
  /\ gone' = "none"
  /\ UNCHANGED <<home, aside, work, saved, kept, step, canSave>>
SettleClears ==
  /\ step = "idle" /\ ~kept /\ gone = "clears"
  /\ aside' = "none" /\ gone' = "clear"
  /\ UNCHANGED <<home, work, saved, kept, step, canSave>>

Goes ==
  \/ Refuse \/ Save \/ WriteDown \/ LetGo \/ ClearPart \/ ClearWhole \/ IsClear
  \/ MakePart \/ MakeWhole \/ KeepAgain \/ GoHome \/ TakenMeanwhile \/ DropGone
Settles == SettleHome \/ SettleThere \/ SettleClears
Next ==
  \/ MoveAside \/ BringBack \/ Goes \/ Settles \/ Stops
  \/ SomeoneWrites \/ SomeoneTakesThePlace \/ SomeoneLeavesThePlace
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ home \in {"none", "whole", "other"} /\ aside \in {"none", "part", "whole"}
  /\ work \in 0..1 /\ saved \in {0, 1, None}
  /\ kept \in BOOLEAN /\ canSave \in BOOLEAN
  /\ gone \in {"none", "clears", "clear"}
  /\ step \in {"idle", "aside", "saved", "written", "clears", "cleared", "makes", "made", "home", "there"}
NothingLost == IF kept THEN home = "whole" \/ aside = "whole" ELSE saved = work
OnlyOneIsWhole == ~(home = "whole" /\ aside # "none")
NeverForgotten == kept \/ gone # "none"
OnlyWhatCanBeSavedGoes == ~canSave => kept
NothingIsLeftBehind == gone = "clear" => aside = "none"
NeverStuck ==
  (home # "other" /\ (step # "idle" \/ aside # "none" \/ gone = "clears"))
    => ENABLED (Goes \/ Settles)
=============================================================================
