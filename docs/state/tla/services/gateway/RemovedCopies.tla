--------------------------- MODULE RemovedCopies ---------------------------
EXTENDS Naturals

None == 9
VARIABLES home, aside, known, work, saved, kept, gone, step, canSave
vars == <<home, aside, known, work, saved, kept, gone, step, canSave>>

Init ==
  /\ home = "whole" /\ aside = "none" /\ known = "home" /\ work = 0 /\ saved = None /\ kept = TRUE
  /\ gone = "none" /\ step = "idle" /\ canSave \in BOOLEAN

MoveAside ==
  /\ step = "idle" /\ kept /\ gone = "none" /\ home = "whole" /\ aside = "none"
  /\ home' = "none" /\ aside' = "whole" /\ step' = "moved"
  /\ UNCHANGED <<known, work, saved, kept, gone, canSave>>
TakeAside ==
  /\ step = "idle" /\ kept /\ home = "other" /\ aside = "whole"
  /\ step' = "moved"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, gone, canSave>>
KnowAside ==
  /\ step = "moved"
  /\ known' = "aside" /\ step' = "aside"
  /\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>
Refuse ==
  /\ step = "aside" /\ ~canSave
  /\ step' = "back"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, gone, canSave>>
Save ==
  /\ step = "aside" /\ canSave
  /\ saved' = work /\ step' = "saved"
  /\ UNCHANGED <<known, home, aside, work, kept, gone, canSave>>
WriteDown ==
  /\ step = "saved"
  /\ gone' = "clears" /\ step' = "written"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, canSave>>
LetGo ==
  /\ step = "written"
  /\ kept' = FALSE /\ step' = "clears"
  /\ UNCHANGED <<known, home, aside, work, saved, gone, canSave>>
ClearPart ==
  /\ step = "clears" /\ aside = "whole"
  /\ aside' = "part"
  /\ UNCHANGED <<known, home, work, saved, kept, gone, step, canSave>>
ClearWhole ==
  /\ step = "clears" /\ aside = "part"
  /\ aside' = "none" /\ step' = "cleared"
  /\ UNCHANGED <<known, home, work, saved, kept, gone, canSave>>
IsClear ==
  /\ step = "cleared"
  /\ gone' = "clear" /\ step' = "idle"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, canSave>>

BringBack ==
  /\ step = "idle" /\ ~kept /\ gone = "clear" /\ home = "none"
  /\ gone' = "clears" /\ step' = "makes"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, canSave>>
MakePart ==
  /\ step = "makes" /\ aside = "none"
  /\ aside' = "part"
  /\ UNCHANGED <<known, home, work, saved, kept, gone, step, canSave>>
MakeWhole ==
  /\ step = "makes" /\ aside = "part"
  /\ aside' = "whole" /\ known' = "aside" /\ step' = "made"
  /\ UNCHANGED <<home, work, saved, kept, gone, canSave>>
KeepAgain ==
  /\ step = "made"
  /\ kept' = TRUE /\ step' = "home"
  /\ UNCHANGED <<known, home, aside, work, saved, gone, canSave>>
GoHome ==
  /\ step \in {"home", "back"} /\ home = "none"
  /\ home' = "whole" /\ aside' = "none" /\ step' = "there"
  /\ UNCHANGED <<known, work, saved, kept, gone, canSave>>
TakenMeanwhile ==
  /\ step = "home" /\ home = "other" /\ gone = "clears"
  /\ kept' = FALSE /\ step' = "clears"
  /\ UNCHANGED <<known, home, aside, work, saved, gone, canSave>>
KnowHome ==
  /\ step = "there"
  /\ known' = "home" /\ step' = "known"
  /\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>
DropGone ==
  /\ step = "known"
  /\ gone' = "none" /\ step' = "idle"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, canSave>>

SomeoneWrites ==
  /\ home = "whole" /\ work < 1
  /\ work' = work + 1
  /\ UNCHANGED <<known, home, aside, saved, kept, gone, step, canSave>>
SomeoneTakesThePlace ==
  /\ home = "none" /\ home' = "other"
  /\ UNCHANGED <<known, aside, work, saved, kept, gone, step, canSave>>
SomeoneLeavesThePlace ==
  /\ home = "other" /\ home' = "none"
  /\ UNCHANGED <<known, aside, work, saved, kept, gone, step, canSave>>
Stops ==
  /\ step # "idle"
  /\ step' = "idle"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, gone, canSave>>

SettleHome ==
  /\ step = "idle" /\ kept /\ aside = "whole" /\ home = "none"
  /\ home' = "whole" /\ aside' = "none"
  /\ UNCHANGED <<known, work, saved, kept, gone, step, canSave>>
SettleKnows ==
  /\ step = "idle" /\ kept /\ home = "whole" /\ known # "home"
  /\ known' = "home"
  /\ UNCHANGED <<home, aside, work, saved, kept, gone, step, canSave>>
SettleThere ==
  /\ step = "idle" /\ kept /\ home = "whole" /\ known = "home" /\ gone # "none"
  /\ gone' = "none"
  /\ UNCHANGED <<known, home, aside, work, saved, kept, step, canSave>>
SettleClears ==
  /\ step = "idle" /\ ~kept /\ gone = "clears"
  /\ aside' = "none" /\ gone' = "clear"
  /\ UNCHANGED <<known, home, work, saved, kept, step, canSave>>

Goes ==
  \/ KnowAside \/ Refuse \/ Save \/ WriteDown \/ LetGo \/ ClearPart \/ ClearWhole \/ IsClear
  \/ MakePart \/ MakeWhole \/ KeepAgain \/ GoHome \/ TakenMeanwhile \/ KnowHome \/ DropGone
Settles == SettleHome \/ SettleKnows \/ SettleThere \/ SettleClears
Next ==
  \/ MoveAside \/ TakeAside \/ BringBack \/ Goes \/ Settles \/ Stops
  \/ SomeoneWrites \/ SomeoneTakesThePlace \/ SomeoneLeavesThePlace
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ known \in {"home", "aside"}
  /\ home \in {"none", "whole", "other"} /\ aside \in {"none", "part", "whole"}
  /\ work \in 0..1 /\ saved \in {0, 1, None}
  /\ kept \in BOOLEAN /\ canSave \in BOOLEAN
  /\ gone \in {"none", "clears", "clear"}
  /\ step \in {"idle", "moved", "aside", "back", "saved", "written", "clears", "cleared", "makes", "made", "home", "there", "known"}
NothingLost == IF kept THEN home = "whole" \/ aside = "whole" ELSE saved = work
OnlyOneIsWhole == ~(home = "whole" /\ aside # "none")
NeverForgotten == kept \/ gone # "none"
OnlyWhatCanBeSavedGoes == ~canSave => kept
NothingIsLeftBehind == gone = "clear" => aside = "none"
NeverStuck ==
  (home # "other" /\ (step # "idle" \/ aside # "none" \/ gone = "clears" \/ (known = "aside" /\ home = "whole")))
    => ENABLED (Goes \/ Settles)
=============================================================================
