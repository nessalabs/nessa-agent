---- MODULE SharedDocSwitch ----
\* A shared document's or app's page goes public or private. Each mode has a room of its
\* own, so the cloud closes the old room and opens an empty one that waits for
\* its content. The owner's gateway fills it. The gateway keeps no note of its
\* own: after a stop it goes on from what the page says.
\* The gateway keeps a document, so what it read stays. It keeps nothing of an
\* app, so what it read is only in memory until the new room has it.
\* Carrying a document's edits while the mode stays the same is
\* SharedDocCarry.tla.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxChanges, MaxStops

Rooms == 1..(MaxChanges + 1)
Edits == Rooms

VARIABLES isApp, doc, now, mode, holds, sealed, typed, waits, from, roomKey, keyOf,
          keys, read, stops
vars == <<isApp, doc, now, mode, holds, sealed, typed, waits, from, roomKey, keyOf,
          keys, read, stops>>

\* isApp: the page holds an app. doc: the edits the gateway has. Edit r is one an outside person
\*   types in room r.
\* now: the page's room. mode[r]: what room r is for. holds[r]: the edits in
\*   it. sealed[r]: the key its content is locked with, 0 for open content.
\* typed: every edit a person was told is kept.
\* waits, from: the new room waits for the content that room `from` holds.
\* roomKey[r]: the key room r takes. keyOf[r]: the key the owner's account
\*   keeps for room r. keys: how many keys were made.
\* read: the old room was read to its end, which is only remembered in memory.

Init ==
  /\ isApp \in BOOLEAN /\ doc = {} /\ now = 1 /\ mode = [r \in Rooms |-> "private"]
  /\ holds = [r \in Rooms |-> {}] /\ sealed = [r \in Rooms |-> 0]
  /\ typed = {} /\ waits = FALSE /\ from = 1
  /\ roomKey = [r \in Rooms |-> 0] /\ keyOf = [r \in Rooms |-> 0] /\ keys = 0
  /\ read = FALSE /\ stops = 0

IsPrivate == mode[now] = "private"
Remembered == IF isApp THEN {} ELSE doc

\* Nobody but the owner gets in before the room has its content, and a private
\* room takes nothing before it has a key.
TypeOutside ==
  /\ ~waits /\ now \notin typed
  /\ IsPrivate => roomKey[now] # 0
  /\ typed' = typed \cup {now}
  /\ holds' = [holds EXCEPT ![now] = @ \cup {now}]
  /\ sealed' = [sealed EXCEPT ![now] = roomKey[now]]
  /\ UNCHANGED <<isApp, doc, now, mode, waits, from, roomKey, keyOf, keys, read, stops>>

\* The owner changes the mode. While a room still waits, the one before it
\* still names the content.
ChangeMode ==
  /\ now \in 1..MaxChanges
  /\ now' = now + 1
  /\ mode' = [mode EXCEPT ![now + 1] = IF IsPrivate THEN "public" ELSE "private"]
  /\ from' = IF waits THEN from ELSE now
  /\ waits' = (waits \/ holds[now] # {})
  /\ read' = FALSE /\ doc' = Remembered
  /\ UNCHANGED <<isApp, holds, sealed, typed, roomKey, keyOf, keys, stops>>

\* ---- The gateway ----

ReadOld ==
  /\ waits /\ ~read /\ read' = TRUE
  /\ doc' = doc \cup holds[from]
  /\ UNCHANGED <<isApp, now, mode, holds, sealed, typed, waits, from, roomKey, keyOf, keys, stops>>

\* A key is made for one room and found again by that room.
MakeKey ==
  /\ IsPrivate /\ keyOf[now] = 0
  /\ keys' = keys + 1 /\ keyOf' = [keyOf EXCEPT ![now] = keys + 1]
  /\ UNCHANGED <<isApp, doc, now, mode, holds, sealed, typed, waits, from, roomKey, read, stops>>

SetKey ==
  /\ IsPrivate /\ keyOf[now] # 0 /\ roomKey[now] = 0
  /\ roomKey' = [roomKey EXCEPT ![now] = keyOf[now]]
  /\ UNCHANGED <<isApp, doc, now, mode, holds, sealed, typed, waits, from, keyOf, keys, read, stops>>

Fill ==
  /\ waits /\ read /\ (IsPrivate => roomKey[now] # 0)
  /\ holds' = [holds EXCEPT ![now] = doc]
  /\ sealed' = [sealed EXCEPT ![now] = roomKey[now]]
  /\ waits' = FALSE /\ doc' = Remembered
  /\ UNCHANGED <<isApp, now, mode, typed, from, roomKey, keyOf, keys, read, stops>>

\* Ordinary carrying brings an edit from the open room into the document.
Carry ==
  /\ ~isApp /\ ~waits /\ ~(holds[now] \subseteq doc)
  /\ doc' = doc \cup holds[now]
  /\ UNCHANGED <<isApp, now, mode, holds, sealed, typed, waits, from, roomKey, keyOf, keys, read, stops>>

Stop ==
  /\ stops < MaxStops /\ stops' = stops + 1 /\ read' = FALSE
  /\ doc' = Remembered
  /\ UNCHANGED <<isApp, now, mode, holds, sealed, typed, waits, from, roomKey, keyOf, keys>>

Gateway == ReadOld \/ MakeKey \/ SetKey \/ Fill \/ Carry
Next == TypeOutside \/ ChangeMode \/ Gateway \/ Stop
Spec == Init /\ [][Next]_vars /\ WF_vars(Gateway)

\* ---- Rules ----

\* Everything a person was told is kept is in the document or in a room the
\* gateway will still read.
NothingLeftBehind ==
  typed \subseteq doc \cup holds[now] \cup (IF waits THEN holds[from] ELSE {})

\* A private room only ever holds locked content, and a public one open content.
PrivateStaysLocked ==
  \A r \in Rooms : holds[r] # {} => (mode[r] = "private" <=> sealed[r] # 0)

\* No key opens two rooms, so who could read an earlier private room can't read
\* a later one.
EachRoomItsOwnKey ==
  \A r, s \in Rooms : r # s /\ sealed[r] # 0 => sealed[r] # sealed[s]

\* The room and the published files get the key by the room, so they agree.
OneKeyForRoom == \A r \in Rooms : roomKey[r] \in {0, keyOf[r]}

\* Nobody finds an empty document where there was one.
FilledBeforeOpen == ~waits /\ now > 1 /\ holds[from] # {} => holds[now] # {}

\* A switch that has not ended always has a next step, and it ends.
NeverStuck == waits => ENABLED (ReadOld \/ MakeKey \/ SetKey \/ Fill)
SwitchFinishes == waits ~> ~waits
====
