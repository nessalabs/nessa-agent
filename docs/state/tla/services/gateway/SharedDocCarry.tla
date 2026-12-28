---- MODULE SharedDocCarry ----
\* One shared document while its page keeps one mode. The gateway holds the
\* document itself (LiveDoc.tla). A room in Nessa Cloud holds what people
\* outside see and type. The gateway's carrier joins the room as the owner and
\* carries changes both ways. Going public or private is SharedDocSwitch.tla.
\*
\* The text is the set of changes merged so far: a CRDT gives every holder of
\* the same set the same text. Here are the ones typed at the gateway, Outside
\* the ones typed outside. "bad" is one from outside the document cannot take.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Here, Outside, MaxLost, MaxGen

None == [id |-> 0, adds |-> {}]

VARIABLES doc, room, gen, copy, linked, seen, held, mirror, unfit, sent, ids,
          lost, dropped, taken
vars == <<doc, room, gen, copy, linked, seen, held, mirror, unfit, sent, ids,
          lost, dropped, taken>>
roomVars == <<room, gen, copy, dropped>>

\* doc: the gateway's saved document. room: the room's changes in order, each
\*   [id, adds]. gen: the room's generation. copy: the room's last saved copy,
\*   [through, adds]. dropped: changes that a replacement lost.
\* linked: the carrier is connected. seen: the generation it joined. held: the
\*   last change it has dealt with. mirror: what it knows the room holds.
\*   unfit: the room holds something the document cannot take. sent: the change
\*   that has no answer yet. These are memory, lost when the gateway stops.
\* taken: a copy on its way to the room, or NoCopy. It is lost with the
\*   connection.

AddsOf(s) == UNION {s[i].adds : i \in 1..Len(s)}
InRoom == AddsOf(room)
UpTo(n) == UNION {room[i].adds : i \in {j \in 1..Len(room) : j <= n}}
Fits(change) == change.adds \cap {"bad"} = {}
NoCopy == [through |-> 0, adds |-> {}]

Init ==
  /\ doc = {} /\ room = <<>> /\ gen = 1 /\ copy = NoCopy
  /\ linked = FALSE /\ seen = 1 /\ held = 0 /\ mirror = {} /\ unfit = FALSE
  /\ sent = None /\ ids = 0 /\ lost = 0 /\ dropped = {} /\ taken = NoCopy

\* ---- People ----

TypeHere(a) ==
  /\ a \notin doc /\ doc' = doc \cup {a}
  /\ UNCHANGED <<roomVars, linked, seen, held, mirror, unfit, sent, ids, lost, taken>>

\* The room never reads a change, so it takes a bad one too.
TypeOutside(x) ==
  /\ x \notin InRoom /\ x \notin doc
  /\ room' = Append(room, [id |-> 0, adds |-> {x}])
  /\ UNCHANGED <<doc, gen, copy, dropped, linked, seen, held, mirror, unfit, sent, ids, lost, taken>>

\* ---- The carrier ----

\* A generation the carrier did not hold starts it over. What waits for an
\* answer belonged to the old one.
Join ==
  /\ ~linked /\ linked' = TRUE /\ seen' = gen
  /\ IF seen = gen
     THEN UNCHANGED <<held, mirror, unfit, sent>>
     ELSE held' = 0 /\ mirror' = {} /\ unfit' = FALSE /\ sent' = None
  /\ UNCHANGED <<doc, roomVars, ids, lost, taken>>

CaughtUp == linked /\ held = Len(room)

\* The next change in order. It counts as held only once the document has it.
Take ==
  /\ linked /\ held < Len(room)
  /\ LET next == room[held + 1]
     IN /\ held' = held + 1
        /\ IF Fits(next)
           THEN /\ doc' = doc \cup next.adds
                /\ mirror' = mirror \cup next.adds
                /\ UNCHANGED unfit
           ELSE unfit' = TRUE /\ UNCHANGED <<doc, mirror>>
        /\ sent' = IF sent # None /\ next.id = sent.id THEN None ELSE sent
  /\ UNCHANGED <<roomVars, linked, seen, ids, lost, taken>>

\* What the room lacks, as one change.
Send ==
  /\ CaughtUp /\ ~unfit /\ sent = None /\ doc \ mirror # {}
  /\ ids' = ids + 1
  /\ sent' = [id |-> ids + 1, adds |-> doc \ mirror]
  /\ UNCHANGED <<doc, roomVars, linked, seen, held, mirror, unfit, lost, taken>>

\* The room keeps a change once for each id, whenever it arrives.
Arrive ==
  /\ linked /\ sent # None /\ \A i \in 1..Len(room) : room[i].id # sent.id
  /\ room' = Append(room, sent)
  /\ UNCHANGED <<doc, gen, copy, dropped, linked, seen, held, mirror, unfit, sent, ids, lost, taken>>

\* The copy is taken at one moment and arrives later. Changes go both ways
\* while it is on its way.
TakeCopy ==
  /\ linked /\ ~unfit /\ held > copy.through /\ taken = NoCopy
  /\ taken' = [through |-> held, adds |-> mirror]
  /\ UNCHANGED <<doc, roomVars, linked, seen, held, mirror, unfit, sent, ids, lost>>

Save ==
  /\ linked /\ taken.through > copy.through
  /\ copy' = taken /\ taken' = NoCopy
  /\ UNCHANGED <<doc, room, gen, dropped, linked, seen, held, mirror, unfit, sent, ids, lost>>

\* The room swaps its whole content only when the carrier has dealt with its
\* last change. Everyone joins again.
Replace ==
  /\ linked /\ unfit /\ gen < MaxGen
  /\ held = Len(room)
  /\ dropped' = (InRoom \ {"bad"}) \ doc
  /\ room' = <<[id |-> 0, adds |-> doc]>> /\ gen' = gen + 1
  /\ copy' = [through |-> 1, adds |-> doc] /\ linked' = FALSE
  /\ taken' = NoCopy
  /\ UNCHANGED <<doc, seen, held, mirror, unfit, sent, ids, lost>>

\* The connection breaks at any moment, answers included.
Lose ==
  /\ linked /\ lost < MaxLost /\ linked' = FALSE /\ lost' = lost + 1
  /\ taken' = NoCopy
  /\ UNCHANGED <<doc, roomVars, seen, held, mirror, unfit, sent, ids>>

\* The gateway stops. Only the document and the room are left.
Stop ==
  /\ lost < MaxLost /\ lost' = lost + 1
  /\ linked' = FALSE /\ held' = 0 /\ mirror' = {} /\ unfit' = FALSE
  /\ sent' = None /\ seen' = gen /\ taken' = NoCopy
  /\ UNCHANGED <<doc, roomVars, ids>>

Next ==
  \/ Join \/ Take \/ Send \/ Arrive \/ TakeCopy \/ Save \/ Replace \/ Lose \/ Stop
  \/ \E a \in Here : TypeHere(a)
  \/ \E x \in Outside \cup {"bad"} : TypeOutside(x)

Spec == Init /\ [][Next]_vars

\* ---- Rules ----

Idle == CaughtUp /\ sent = None /\ ~unfit

\* With nothing left to carry, both sides hold the same text.
BothSidesTheSame == (Idle /\ doc \subseteq mirror) => doc = InRoom

\* The carrier has nothing left to carry only when the room has everything.
NothingForgotten == Idle => InRoom \subseteq doc /\ mirror = InRoom

\* A change the room kept is in the document, or still in the room for it.
OutsideIsKept ==
  \A i \in 1..Len(room) : i <= held /\ seen = gen /\ Fits(room[i]) => room[i].adds \subseteq doc

\* A saved copy is exactly the changes it stands for.
CopyIsExact == copy.adds = UpTo(copy.through)

\* People outside never get their own changes sent back to them.
NoEcho == seen = gen => sent.adds \cap Outside \cap UpTo(held) = {}

\* Replacing the content loses no change that fits.
ReplacedKeepsAll == dropped = {}
====
