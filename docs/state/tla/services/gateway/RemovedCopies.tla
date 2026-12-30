--------------------------- MODULE RemovedCopies ---------------------------
EXTENDS Naturals

None == 9
VARIABLES folder, work, saved, kept, gone, step, canSave
vars == <<folder, work, saved, kept, gone, step, canSave>>

Init ==
  /\ folder = "whole" /\ work = 0 /\ saved = None /\ kept = TRUE
  /\ gone = "none" /\ step = "idle" /\ canSave \in BOOLEAN

Save ==
  /\ step = "idle" /\ kept /\ folder = "whole" /\ gone = "none" /\ canSave
  /\ saved' = work /\ step' = "saved"
  /\ UNCHANGED <<folder, work, kept, gone, canSave>>
WriteDown ==
  /\ step = "saved"
  /\ gone' = "clears" /\ step' = "written"
  /\ UNCHANGED <<folder, work, saved, kept, canSave>>
LetGo ==
  /\ step = "written" /\ saved = work
  /\ kept' = FALSE /\ step' = "clears"
  /\ UNCHANGED <<folder, work, saved, gone, canSave>>
Changed ==
  /\ step = "written" /\ saved # work
  /\ gone' = "none" /\ step' = "idle"
  /\ UNCHANGED <<folder, work, saved, kept, canSave>>
ClearPart ==
  /\ step = "clears" /\ folder = "whole"
  /\ folder' = "part"
  /\ UNCHANGED <<work, saved, kept, gone, step, canSave>>
ClearWhole ==
  /\ step = "clears" /\ folder = "part"
  /\ folder' = "none" /\ step' = "cleared"
  /\ UNCHANGED <<work, saved, kept, gone, canSave>>
IsClear ==
  /\ step = "cleared"
  /\ gone' = "clear" /\ step' = "idle"
  /\ UNCHANGED <<folder, work, saved, kept, canSave>>

BringBack ==
  /\ step = "idle" /\ ~kept /\ gone = "clear"
  /\ gone' = "clears" /\ step' = "makes"
  /\ UNCHANGED <<folder, work, saved, kept, canSave>>
MakePart ==
  /\ step = "makes" /\ folder = "none"
  /\ folder' = "part"
  /\ UNCHANGED <<work, saved, kept, gone, step, canSave>>
MakeWhole ==
  /\ step = "makes" /\ folder = "part"
  /\ folder' = "whole" /\ step' = "made"
  /\ UNCHANGED <<work, saved, kept, gone, canSave>>
KeepAgain ==
  /\ step = "made"
  /\ kept' = TRUE /\ step' = "kept"
  /\ UNCHANGED <<folder, work, saved, gone, canSave>>
DropGone ==
  /\ step = "kept"
  /\ gone' = "none" /\ step' = "idle"
  /\ UNCHANGED <<folder, work, saved, kept, canSave>>

SomeoneWrites ==
  /\ folder = "whole" /\ kept /\ work < 1
  /\ work' = work + 1
  /\ UNCHANGED <<folder, saved, kept, gone, step, canSave>>
Stops ==
  /\ step # "idle"
  /\ step' = "idle"
  /\ UNCHANGED <<folder, work, saved, kept, gone, canSave>>

SettleKept ==
  /\ step = "idle" /\ kept /\ gone # "none"
  /\ gone' = "none"
  /\ UNCHANGED <<folder, work, saved, kept, step, canSave>>
SettleClears ==
  /\ step = "idle" /\ ~kept /\ gone = "clears"
  /\ folder' = "none" /\ gone' = "clear"
  /\ UNCHANGED <<work, saved, kept, step, canSave>>

Goes ==
  \/ WriteDown \/ LetGo \/ Changed \/ ClearPart \/ ClearWhole \/ IsClear
  \/ MakePart \/ MakeWhole \/ KeepAgain \/ DropGone
Settles == SettleKept \/ SettleClears
Next == Save \/ BringBack \/ Goes \/ Settles \/ SomeoneWrites \/ Stops
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ folder \in {"none", "part", "whole"} /\ work \in 0..1
  /\ saved \in {0, 1, None} /\ kept \in BOOLEAN /\ canSave \in BOOLEAN
  /\ gone \in {"none", "clears", "clear"}
  /\ step \in {"idle", "saved", "written", "clears", "cleared", "makes", "made", "kept"}
NothingLost == IF kept THEN folder = "whole" ELSE saved = work
NeverForgotten == kept \/ gone # "none"
OnlyWhatCanBeSavedGoes == ~canSave => folder = "whole"
NothingIsLeftBehind == gone = "clear" => folder = "none"
NeverStuck ==
  (step # "idle" \/ (kept /\ gone # "none") \/ gone = "clears") => ENABLED (Goes \/ Settles)
=============================================================================
