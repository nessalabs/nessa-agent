------------------------ MODULE WorktreeDatabases ------------------------
EXTENDS Naturals

Databases == {"one", "two"}

VARIABLES chat, folder, address, saidOfAddress, file, copying, kept, told, late
vars == <<chat, folder, address, saidOfAddress, file, copying, kept, told, late>>

Init ==
  /\ chat = "waits" /\ folder = "none" /\ address = "none"
  /\ file = [d \in Databases |-> "none"]
  /\ copying = [d \in Databases |-> FALSE]
  /\ kept = [d \in Databases |-> "none"]
  /\ told = kept /\ late = FALSE /\ saidOfAddress = "none"

FolderIsMade ==
  /\ folder = "none" /\ chat = "waits"
  /\ folder' = "being made" /\ address' \in {"own", "left out"}
  /\ UNCHANGED <<chat, saidOfAddress, file, copying, kept, told, late>>
CopyBegins(d) ==
  /\ folder = "being made" /\ kept[d] = "none" /\ ~copying[d] /\ ~late
  /\ copying' = [copying EXCEPT ![d] = TRUE]
  /\ UNCHANGED <<chat, folder, address, saidOfAddress, file, kept, told, late>>
CopyIsWhole(d) ==
  /\ copying[d]
  /\ copying' = [copying EXCEPT ![d] = FALSE]
  /\ file' = [file EXCEPT ![d] = "whole"]
  /\ kept' = [kept EXCEPT ![d] = "copied"]
  /\ UNCHANGED <<chat, folder, address, saidOfAddress, told, late>>
CopyFails(d) ==
  /\ copying[d]
  /\ copying' = [copying EXCEPT ![d] = FALSE]
  /\ kept' = [kept EXCEPT ![d] = "missing"]
  /\ UNCHANGED <<chat, folder, address, saidOfAddress, file, told, late>>
TimeIsUp ==
  /\ folder = "being made" /\ ~late /\ late' = TRUE
  /\ copying' = [d \in Databases |-> FALSE]
  /\ kept' = [d \in Databases |-> IF kept[d] = "none" THEN "missing" ELSE kept[d]]
  /\ UNCHANGED <<chat, folder, address, saidOfAddress, file, told>>
FolderIsReady ==
  /\ folder = "being made"
  /\ \A d \in Databases : kept[d] # "none"
  /\ folder' = "ready"
  /\ UNCHANGED <<chat, address, saidOfAddress, file, copying, kept, told, late>>

FolderGoes ==
  /\ folder' = "none" /\ address' = "none" /\ late' = FALSE
  /\ file' = [d \in Databases |-> "none"]
  /\ copying' = [d \in Databases |-> FALSE]
  /\ kept' = [d \in Databases |-> "none"]
WordIsNotKept ==
  /\ folder = "being made" /\ FolderGoes
  /\ UNCHANGED <<chat, saidOfAddress, told>>
NessaStops ==
  /\ folder = "being made" /\ FolderGoes
  /\ UNCHANGED <<chat, saidOfAddress, told>>

TurnBegins ==
  /\ folder = "ready" /\ chat \in {"waits", "rests"}
  /\ chat' = "works" /\ told' = kept /\ saidOfAddress' = address
  /\ UNCHANGED <<folder, address, file, copying, kept, late>>
TurnEnds ==
  /\ chat = "works" /\ chat' = "rests"
  /\ UNCHANGED <<folder, address, saidOfAddress, file, copying, kept, told, late>>
ChatIsDeleted ==
  /\ chat = "rests" /\ chat' = "gone" /\ FolderGoes
  /\ UNCHANGED <<told, saidOfAddress>>

Next ==
  \/ FolderIsMade \/ TimeIsUp \/ FolderIsReady \/ WordIsNotKept \/ NessaStops
  \/ \E d \in Databases : CopyBegins(d) \/ CopyIsWhole(d) \/ CopyFails(d)
  \/ TurnBegins \/ TurnEnds \/ ChatIsDeleted
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"waits", "works", "rests", "gone"}
  /\ folder \in {"none", "being made", "ready"}
  /\ address \in {"none", "theirs", "left out", "own"}
  /\ saidOfAddress \in {"none", "theirs", "left out", "own"}
  /\ file \in [Databases -> {"none", "half", "whole"}]
  /\ copying \in [Databases -> BOOLEAN]
  /\ kept \in [Databases -> {"none", "copied", "missing"}]
  /\ told \in [Databases -> {"none", "copied", "missing"}]
  /\ late \in BOOLEAN
NeverTheirDatabase == chat = "works" => address \in {"own", "left out"}
NoHalfCopy ==
  /\ \A d \in Databases : file[d] # "half"
  /\ chat = "works" => \A d \in Databases : ~copying[d]
SaidWhatIsMissing ==
  chat = "works" =>
    told = kept /\ saidOfAddress = address /\ \A d \in Databases : kept[d] # "none"
NoFileWithoutAWord == \A d \in Databases : (file[d] = "whole") <=> (kept[d] = "copied")
=============================================================================
