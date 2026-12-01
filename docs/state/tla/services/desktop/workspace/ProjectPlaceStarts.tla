---- MODULE ProjectPlaceStarts ----
\* Where the things a project has not started yet start, while its home moves
\* between the Mac and its box (ProjectPlace.tla moves it). Two of them:
\* a draft, which is not a session until its first message, and the
\* project's coordinator chat, which is one conversation id on every place
\* (the twin is made with the root's) and begins on its first message.
\* The home changes only at the root's gateway; each surface knows it, and
\* which places the coordinator chat has begun in, only from its last read.
\* The window is modeled; another surface (a second window, the phone) is
\* the environment, which begins the coordinator chat at most once.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxMoves
Places == {"mac", "box"}

VARIABLES home, moves, view, draft, started, coords
vars == <<home, moves, view, draft, started, coords>>

\* view: what the window last read: the home and the places the coordinator
\* chat has begun in.
\* draft: the place the window keeps its open draft on, or "none".
\* started: the places sessions started in from the window's drafts.
\* coords: the places the project's coordinator chat has begun in.
Init ==
  /\ home = "mac" /\ moves = 0
  /\ view = [home |-> "mac", coords |-> {}]
  /\ draft = "none" /\ started = {} /\ coords = {}

\* The project's home moves (a commit, from any surface).
Move(t) ==
  /\ moves < MaxMoves /\ home # t
  /\ home' = t /\ moves' = moves + 1
  /\ UNCHANGED <<view, draft, started, coords>>

\* The window reads the root again, and lists the chats. A draft it keeps
\* moves to the home the read shows: nothing of it is on any gateway yet.
Read ==
  /\ view # [home |-> home, coords |-> coords]
  /\ view' = [home |-> home, coords |-> coords]
  /\ draft' = IF draft = "none" THEN "none" ELSE home
  /\ UNCHANGED <<home, moves, started, coords>>

\* The person opens a new chat in the project: a draft on the home last read.
Open ==
  /\ draft = "none"
  /\ draft' = view.home
  /\ UNCHANGED <<home, moves, view, started, coords>>

\* The draft's first message starts it where it is kept. The window reads
\* the root before it sends only through Read; a send never waits for one.
Send ==
  /\ draft # "none"
  /\ started' = started \cup {<<draft, view.home>>}
  /\ draft' = "none"
  /\ UNCHANGED <<home, moves, view, coords>>

\* Where the window shows the project's coordinator chat: where it began,
\* the Mac's first; until it has begun, the home.
Shown ==
  IF "mac" \in view.coords THEN "mac"
  ELSE IF "box" \in view.coords THEN "box"
  ELSE view.home

\* The person sends to the coordinator chat on the window: it begins where
\* the window shows it, unless it has begun there already.
Coordinate ==
  /\ Shown \notin coords
  /\ coords' = coords \cup {Shown}
  /\ UNCHANGED <<home, moves, view, draft, started>>

\* Another surface begins the coordinator chat at the real home, once, before
\* the window has read that.
CoordinateElsewhere ==
  /\ coords = {}
  /\ coords' = {home}
  /\ UNCHANGED <<home, moves, view, draft, started>>

Next ==
  \/ \E t \in Places: Move(t)
  \/ Read \/ Open \/ Send \/ Coordinate \/ CoordinateElsewhere

\* A draft is kept on the home the window last read.
DraftAtHome == draft # "none" => draft = view.home
\* A chat started from a draft starts on the home the window had read.
StartsAtHome == \A pair \in started: pair[1] = pair[2]
\* A window that has read the chats shows a coordinator chat that began.
ShownBegun == (view.coords = coords /\ coords # {}) => Shown \in coords
Spec == Init /\ [][Next]_vars
====
