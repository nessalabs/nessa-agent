---- MODULE SharedDocSwitch ----
\* Who may open a shared document's or app's page changes. Each choice has a room of its
\* own, so the cloud closes the old room and opens an empty one that waits for
\* its content. The owner's gateway fills it. The gateway keeps no note of its
\* own: after a stop it goes on from what the page says.
\* The gateway keeps a document, so what it read stays. It keeps nothing of an
\* app, so what it read is only in memory until the new room has it.
\* Carrying a document's edits while the page stays as it is is
\* SharedDocCarry.tla.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS MaxChanges, MaxStops

Rooms == 1..(MaxChanges + 1)
Edits == Rooms

VARIABLES isApp, doc, now, holds, typed, waits, from, read, stops
vars == <<isApp, doc, now, holds, typed, waits, from, read, stops>>

\* isApp: the page holds an app. doc: the edits the gateway has. Edit r is one an outside person
\*   types in room r.
\* now: the page's room. holds[r]: the edits in room r.
\* typed: every edit a person was told is kept.
\* waits, from: the new room waits for the content that room `from` holds.
\* read: the old room was read to its end, which is only remembered in memory.

Init ==
  /\ isApp \in BOOLEAN /\ doc = {} /\ now = 1
  /\ holds = [r \in Rooms |-> {}]
  /\ typed = {} /\ waits = FALSE /\ from = 1
  /\ read = FALSE /\ stops = 0

Remembered == IF isApp THEN {} ELSE doc

\* Nobody but the owner gets in before the room has its content.
TypeOutside ==
  /\ ~waits /\ now \notin typed
  /\ typed' = typed \cup {now}
  /\ holds' = [holds EXCEPT ![now] = @ \cup {now}]
  /\ UNCHANGED <<isApp, doc, now, waits, from, read, stops>>

\* The owner changes who may open the page. While a room still waits, the one before it
\* still names the content.
ChangeReach ==
  /\ now \in 1..MaxChanges
  /\ now' = now + 1
  /\ from' = IF waits THEN from ELSE now
  /\ waits' = (waits \/ holds[now] # {})
  /\ read' = FALSE /\ doc' = Remembered
  /\ UNCHANGED <<isApp, holds, typed, stops>>

\* ---- The gateway ----

ReadOld ==
  /\ waits /\ ~read /\ read' = TRUE
  /\ doc' = doc \cup holds[from]
  /\ UNCHANGED <<isApp, now, holds, typed, waits, from, stops>>

Fill ==
  /\ waits /\ read
  /\ holds' = [holds EXCEPT ![now] = doc]
  /\ waits' = FALSE /\ doc' = Remembered
  /\ UNCHANGED <<isApp, now, typed, from, read, stops>>

\* Ordinary carrying brings an edit from the open room into the document.
Carry ==
  /\ ~isApp /\ ~waits /\ ~(holds[now] \subseteq doc)
  /\ doc' = doc \cup holds[now]
  /\ UNCHANGED <<isApp, now, holds, typed, waits, from, read, stops>>

Stop ==
  /\ stops < MaxStops /\ stops' = stops + 1 /\ read' = FALSE
  /\ doc' = Remembered
  /\ UNCHANGED <<isApp, now, holds, typed, waits, from>>

Gateway == ReadOld \/ Fill \/ Carry
Next == TypeOutside \/ ChangeReach \/ Gateway \/ Stop
Spec == Init /\ [][Next]_vars /\ WF_vars(Gateway)

\* ---- Rules ----

\* Everything a person was told is kept is in the document or in a room the
\* gateway will still read.
NothingLeftBehind ==
  typed \subseteq doc \cup holds[now] \cup (IF waits THEN holds[from] ELSE {})

\* Nobody finds an empty document where there was one.
FilledBeforeOpen == ~waits /\ now > 1 /\ holds[from] # {} => holds[now] # {}

\* A switch that has not ended always has a next step, and it ends.
NeverStuck == waits => ENABLED (ReadOld \/ Fill)
SwitchFinishes == waits ~> ~waits
====
