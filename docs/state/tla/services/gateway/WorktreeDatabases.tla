------------------------ MODULE WorktreeDatabases ------------------------
EXTENDS Naturals

Databases == {"one", "two"}

VARIABLES chat, folder, address, file, copying, kept, told, late
vars == <<chat, folder, address, file, copying, kept, told, late>>

Init ==
  /\ chat = "waits" /\ folder = "none" /\ address = "none"
  /\ file = [d \in Databases |-> "none"]
  /\ copying = [d \in Databases |-> FALSE]
  /\ kept = [d \in Databases |-> "none"]
  /\ told = kept /\ late = FALSE

FolderIsMade ==
  /\ folder = "none" /\ chat = "waits"
  /\ folder' = "being made" /\ address' = "own"
  /\ UNCHANGED <<chat, file, copying, kept, told, late>>
CopyBegins(d) ==
  /\ folder = "being made" /\ kept[d] = "none" /\ ~copying[d] /\ ~late
  /\ copying' = [copying EXCEPT ![d] = TRUE]
  /\ UNCHANGED <<chat, folder, address, file, kept, told, late>>
CopyIsWhole(d) ==
  /\ copying[d]
  /\ copying' = [copying EXCEPT ![d] = FALSE]
  /\ file' = [file EXCEPT ![d] = "whole"]
  /\ kept' = [kept EXCEPT ![d] = "copied"]
  /\ UNCHANGED <<chat, folder, address, told, late>>
CopyFails(d) ==
  /\ copying[d]
  /\ copying' = [copying EXCEPT ![d] = FALSE]
  /\ kept' = [kept EXCEPT ![d] = "missing"]
  /\ UNCHANGED <<chat, folder, address, file, told, late>>
TimeIsUp ==
  /\ folder = "being made" /\ ~late /\ late' = TRUE
  /\ copying' = [d \in Databases |-> FALSE]
  /\ kept' = [d \in Databases |-> IF kept[d] = "none" THEN "missing" ELSE kept[d]]
  /\ UNCHANGED <<chat, folder, address, file, told>>
FolderIsReady ==
  /\ folder = "being made"
  /\ \A d \in Databases : kept[d] # "none"
  /\ folder' = "ready"
  /\ UNCHANGED <<chat, address, file, copying, kept, told, late>>

FolderGoes ==
  /\ folder' = "none" /\ address' = "none" /\ late' = FALSE
  /\ file' = [d \in Databases |-> "none"]
  /\ copying' = [d \in Databases |-> FALSE]
  /\ kept' = [d \in Databases |-> "none"]
WordIsNotKept ==
  /\ folder = "being made" /\ FolderGoes
  /\ UNCHANGED <<chat, told>>
NessaStops ==
  /\ folder = "being made" /\ FolderGoes
  /\ UNCHANGED <<chat, told>>

TurnBegins ==
  /\ folder = "ready" /\ chat \in {"waits", "rests"}
  /\ chat' = "works" /\ told' = kept
  /\ UNCHANGED <<folder, address, file, copying, kept, late>>
TurnEnds ==
  /\ chat = "works" /\ chat' = "rests"
  /\ UNCHANGED <<folder, address, file, copying, kept, told, late>>
ChatIsDeleted ==
  /\ chat = "rests" /\ chat' = "gone" /\ FolderGoes
  /\ UNCHANGED told

Next ==
  \/ FolderIsMade \/ TimeIsUp \/ FolderIsReady \/ WordIsNotKept \/ NessaStops
  \/ \E d \in Databases : CopyBegins(d) \/ CopyIsWhole(d) \/ CopyFails(d)
  \/ TurnBegins \/ TurnEnds \/ ChatIsDeleted
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"waits", "works", "rests", "gone"}
  /\ folder \in {"none", "being made", "ready"}
  /\ address \in {"none", "theirs", "own"}
  /\ file \in [Databases -> {"none", "half", "whole"}]
  /\ copying \in [Databases -> BOOLEAN]
  /\ kept \in [Databases -> {"none", "copied", "missing"}]
  /\ told \in [Databases -> {"none", "copied", "missing"}]
  /\ late \in BOOLEAN
NeverTheirDatabase == chat = "works" => address = "own"
NoHalfCopy ==
  /\ \A d \in Databases : file[d] # "half"
  /\ chat = "works" => \A d \in Databases : ~copying[d]
SaidWhatIsMissing ==
  chat = "works" => told = kept /\ \A d \in Databases : kept[d] # "none"
NoFileWithoutAWord == \A d \in Databases : (file[d] = "whole") <=> (kept[d] = "copied")
=============================================================================
