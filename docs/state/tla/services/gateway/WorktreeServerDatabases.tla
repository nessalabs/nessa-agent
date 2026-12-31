--------------------- MODULE WorktreeServerDatabases ---------------------
EXTENDS Naturals

CONSTANT MostTimes

VARIABLES chat, folder, address, times, listed, isNew, base, aside, word, told,
          theirs, strangers, server
vars == <<chat, folder, address, times, listed, isNew, base, aside, word, told,
          theirs, strangers, server>>

Init ==
  /\ chat = "waits" /\ folder = "none" /\ address = "none" /\ times = 0
  /\ listed = FALSE /\ isNew = FALSE /\ aside = FALSE
  /\ strangers \in {"none", "whole"}
  /\ base = IF strangers = "whole" THEN "a stranger's" ELSE "none"
  /\ word = "none" /\ told = "none" /\ theirs = "whole" /\ server = "on"

Gone(what) == IF base = "a stranger's" THEN "gone" ELSE what

FolderIsMade ==
  /\ folder = "none" /\ chat # "gone" /\ times < MostTimes
  /\ times' = times + 1 /\ folder' = "being made"
  /\ address' \in {"own", "left out"} /\ word' = "none"
  /\ UNCHANGED <<chat, listed, isNew, base, aside, told, theirs, strangers, server>>
NameIsListed ==
  /\ folder = "being made" /\ word = "none" /\ address = "own" /\ ~listed
  /\ listed' = TRUE /\ isNew' = TRUE
  /\ UNCHANGED <<chat, folder, address, times, base, aside, word, told, theirs, strangers, server>>
CopyBegins ==
  /\ folder = "being made" /\ word = "none" /\ address = "own" /\ listed
  /\ server = "on" /\ ~aside /\ (base = "none" \/ ~isNew)
  /\ aside' = TRUE
  /\ UNCHANGED <<chat, folder, address, times, listed, isNew, base, word, told, theirs, strangers, server>>
NameIsTaken ==
  /\ folder = "being made" /\ word = "none" /\ listed /\ isNew /\ ~aside
  /\ server = "on" /\ base # "none"
  /\ listed' = FALSE /\ isNew' = FALSE /\ word' = "missing"
  /\ UNCHANGED <<chat, folder, address, times, base, aside, told, theirs, strangers, server>>
CopyIsWhole ==
  /\ folder = "being made" /\ word = "none" /\ aside /\ server = "on"
  /\ aside' = FALSE /\ base' = "own"
  /\ strangers' = Gone(strangers)
  /\ word' \in {"copied", "missing"} /\ isNew' = FALSE
  /\ UNCHANGED <<chat, folder, address, times, listed, told, theirs, server>>
CopyFails ==
  /\ folder = "being made" /\ word = "none" /\ (listed => base # "a stranger's")
  /\ word' = "missing" /\ isNew' = FALSE
  /\ UNCHANGED <<chat, folder, address, times, listed, base, aside, told, theirs, strangers, server>>
FolderIsReady ==
  /\ folder = "being made" /\ word # "none" /\ folder' = "ready"
  /\ UNCHANGED <<chat, address, times, listed, isNew, base, aside, word, told, theirs, strangers, server>>
TurnBegins ==
  /\ folder = "ready" /\ chat \in {"waits", "rests"}
  /\ chat' = "works" /\ told' = word
  /\ UNCHANGED <<folder, address, times, listed, isNew, base, aside, word, theirs, strangers, server>>
AgentMakesItself ==
  /\ chat = "works" /\ server = "on" /\ listed /\ base = "none"
  /\ base' = "own"
  /\ UNCHANGED <<chat, folder, address, times, listed, isNew, aside, word, told, theirs, strangers, server>>
TurnEnds ==
  /\ chat = "works" /\ chat' = "rests"
  /\ UNCHANGED <<folder, address, times, listed, isNew, base, aside, word, told, theirs, strangers, server>>
FolderGoes ==
  /\ \/ folder = "being made" /\ ~isNew /\ UNCHANGED chat
     \/ folder = "ready" /\ chat = "rests" /\ chat' \in {"rests", "gone"}
  /\ folder' = "none" /\ address' = "none" /\ word' = "none"
  /\ UNCHANGED <<times, listed, isNew, base, aside, told, theirs, strangers, server>>
IsDropped ==
  /\ server = "on" /\ listed /\ folder = "none" /\ (base # "none" \/ aside)
  /\ base' = "none" /\ aside' = FALSE /\ strangers' = Gone(strangers)
  /\ UNCHANGED <<chat, folder, address, times, listed, isNew, word, told, theirs, server>>
IsForgotten ==
  /\ server = "on" /\ listed /\ folder = "none" /\ base = "none" /\ ~aside
  /\ listed' = FALSE
  /\ UNCHANGED <<chat, folder, address, times, isNew, base, aside, word, told, theirs, strangers, server>>
ServerSwitches ==
  /\ server' \in {"on", "off"} \ {server}
  /\ UNCHANGED <<chat, folder, address, times, listed, isNew, base, aside, word, told, theirs, strangers>>

Next ==
  \/ FolderIsMade \/ NameIsListed \/ CopyBegins \/ NameIsTaken \/ CopyIsWhole
  \/ CopyFails \/ FolderIsReady \/ TurnBegins \/ AgentMakesItself \/ TurnEnds
  \/ FolderGoes \/ IsDropped \/ IsForgotten \/ ServerSwitches
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ chat \in {"waits", "works", "rests", "gone"}
  /\ folder \in {"none", "being made", "ready"}
  /\ address \in {"none", "own", "left out", "theirs"}
  /\ times \in 0..MostTimes /\ listed \in BOOLEAN /\ isNew \in BOOLEAN
  /\ base \in {"none", "own", "a stranger's", "half"} /\ aside \in BOOLEAN
  /\ word \in {"none", "copied", "missing"} /\ told \in {"none", "copied", "missing"}
  /\ theirs \in {"whole", "gone"} /\ strangers \in {"none", "whole", "gone"}
  /\ server \in {"on", "off"}
NeverTheirDatabase == chat = "works" => address \in {"own", "left out"}
TheirsStays == theirs = "whole" /\ strangers # "gone"
NoHalfCopy == base # "half"
NothingIsLeftUnlisted == base = "own" \/ aside => listed
SaidWhatIsMissing == chat = "works" => told = word /\ word # "none"
CopiedIsThere == folder # "none" /\ word = "copied" => base = "own"
=============================================================================
