---- MODULE ConnectionWork ----
\* Work that belongs to one connection: a method starts it, the area's events
\* reach only that connection, and it ends with the connection.
\*
\* Owners, one fact each:
\*  - the socket owns the connection (`conn`), what waits to be written
\*    (`queued`) and what was written (`written`);
\*  - the area owns what it keeps for a connection (`kept`), whether it watches
\*    for it (`watching`), and the events it has not told yet (`waiting`);
\*  - a handler owns only its hold on what the area keeps (`reached`), until it
\*    ends.
\* The events are one stream, such as one view's output. News that replaces the
\* news before it, such as "the list changed", is not modelled.
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Events, AreaRoom, SocketRoom

VARIABLES case, conn, late, kept, work, reached, asked, watching, made, waiting, skipped,
          queued, written
vars == <<case, conn, late, kept, work, reached, asked, watching, made, waiting, skipped,
          queued, written>>

\* Implementation switches. Each negative control turns one off.
IdsAreNew == TRUE         \* a connection never gets an id another one had
EndLetsGo == TRUE         \* the area forgets a connection when it ends
LastHoldEnds == TRUE      \* what a handler still holds ends with that handler
EndSparesHolders == TRUE  \* the end takes nothing from a handler that still runs
FinishSparesHolders == TRUE \* nor does another handler that finishes first
TellWaits == TRUE         \* no room on the socket makes the area wait
RoomIsAsked == TRUE       \* the socket takes no more than it has room for
OneAtATime == TRUE        \* an area tells one event, then the next
EndedTakesNothing == TRUE \* a connection takes no more events once it ends
OverflowIsKept == TRUE    \* an area without room notes that it skipped one
AreaHasLimit == TRUE      \* an area keeps no more events than it has room for

Conns == {1, 2}
\* The first connection has two requests that may run together.
Handlers == {1, 2, 3}
ConnOf(h) == IF h = 3 THEN 2 ELSE 1
None == 0
IdOf(c) == IF IdsAreNew THEN c ELSE 1
Ids == {IdOf(c) : c \in Conns}

\* Two cases, since they don't touch: whose work it is and how long it stays,
\* with two connections and three handlers; and events on their way, with one.
Cases == {"holding", "telling"}

Init ==
    /\ case \in Cases
    /\ conn = [c \in Conns |-> "none"]
    /\ late = FALSE
    /\ kept = [i \in Ids |-> None]
    /\ work = [h \in Handlers |-> "none"]
    /\ reached = [h \in Handlers |-> None]
    /\ asked = {}
    /\ watching = [c \in Conns |-> {}]
    /\ made = [c \in Conns |-> 0]
    /\ waiting = [c \in Conns |-> <<>>]
    /\ skipped = [c \in Conns |-> {}]
    /\ queued = [c \in Conns |-> <<>>]
    /\ written = [c \in Conns |-> <<>>]

\* The socket opens and every area hears of it before the first request.
Open(c) ==
    /\ conn[c] = "none"
    /\ c = 2 => (conn[1] # "none" /\ case = "holding")
    /\ conn' = [conn EXCEPT ![c] = "open"]
    /\ kept' = [kept EXCEPT ![IdOf(c)] = c]
    /\ UNCHANGED <<late, work, reached, asked, watching, made, waiting, skipped, queued, written>>

\* A handler of this connection starts and asks the area for what it keeps. Its
\* request was read while the connection was open, which may have ended since.
Start(h) ==
    /\ conn[ConnOf(h)] # "none" /\ work[h] = "none"
    /\ h = 2 => (work[1] # "none" /\ case = "holding")
    /\ work' = [work EXCEPT ![h] = "running"]
    /\ reached' = [reached EXCEPT ![h] = kept[IdOf(ConnOf(h))]]
    /\ UNCHANGED <<late, conn, kept, asked, watching, made, waiting, skipped, queued, written>>

\* The handler asks to be told: it opens a view.
Watch(h) ==
    /\ work[h] = "running" /\ reached[h] # None
    /\ watching' = [watching EXCEPT ![reached[h]] = @ \cup {h}]
    /\ asked' = asked \cup {h}
    /\ UNCHANGED <<late, conn, kept, work, reached, made, waiting, skipped, queued, written>>

\* Something happens that a watched connection should hear of.
Happens(c) ==
    /\ watching[c] # {} /\ case = "telling" /\ made[c] < Events
    /\ made' = [made EXCEPT ![c] = @ + 1]
    /\ IF Len(waiting[c]) < AreaRoom \/ ~AreaHasLimit
       THEN /\ waiting' = [waiting EXCEPT ![c] = Append(@, made[c] + 1)]
            /\ UNCHANGED skipped
       ELSE /\ skipped' = IF OverflowIsKept
                          THEN [skipped EXCEPT ![c] = @ \cup {made[c] + 1}]
                          ELSE skipped
            /\ UNCHANGED waiting
    /\ UNCHANGED <<late, conn, kept, work, reached, asked, watching, queued, written>>

Without(s, n) == SubSeq(s, 1, n - 1) \o SubSeq(s, n + 1, Len(s))

\* The area tells its next event. No room: it waits, and the event with it.
Tell(c) ==
    /\ conn[c] = "open" \/ (conn[c] = "closing" /\ ~EndedTakesNothing)
    /\ \E n \in 1..Len(waiting[c]) :
        /\ OneAtATime => n = 1
        /\ (TellWaits /\ RoomIsAsked) => Len(queued[c]) < SocketRoom
        /\ waiting' = [waiting EXCEPT ![c] = Without(@, n)]
        /\ queued' = IF Len(queued[c]) < SocketRoom \/ ~RoomIsAsked
                     THEN [queued EXCEPT ![c] = Append(@, waiting[c][n])]
                     ELSE queued
    /\ late' = (late \/ conn[c] # "open")
    /\ UNCHANGED <<conn, kept, work, reached, asked, watching, made, skipped, written>>

\* The socket writes its oldest. Closing, it may still write what it had taken.
Write(c) ==
    /\ conn[c] \in {"open", "closing"} /\ queued[c] # <<>>
    /\ written' = [written EXCEPT ![c] = Append(@, Head(queued[c]))]
    /\ queued' = [queued EXCEPT ![c] = Tail(@)]
    /\ UNCHANGED <<late, conn, kept, work, reached, asked, watching, made, waiting, skipped>>

Held(c, by) == \E h \in Handlers \ {by} : work[h] = "running" /\ reached[h] = c

\* What the area kept for `c` goes: it watches no more and drops its events.
LetGo(c) ==
    /\ watching' = [watching EXCEPT ![c] = {}]
    /\ waiting' = [waiting EXCEPT ![c] = <<>>]

\* The connection ends, for whatever reason the socket has: the person left,
\* their sign-in ended, or it reads too slowly. A handler may still run.
End(c) ==
    /\ conn[c] = "open"
    /\ conn' = [conn EXCEPT ![c] = "closing"]
    /\ kept' = IF EndLetsGo
               THEN [kept EXCEPT ![IdOf(c)] = IF @ = c THEN None ELSE @]
               ELSE kept
    /\ IF EndLetsGo /\ (~Held(c, None) \/ ~EndSparesHolders)
       THEN LetGo(c)
       ELSE UNCHANGED <<watching, waiting>>
    /\ UNCHANGED <<late, work, reached, asked, made, skipped, queued, written>>

\* The socket stops writing. What it had not written by then never is.
Closed(c) ==
    /\ conn[c] = "closing" /\ case = "telling"
    /\ conn' = [conn EXCEPT ![c] = "ended"]
    /\ queued' = [queued EXCEPT ![c] = <<>>]
    /\ UNCHANGED <<late, kept, work, reached, asked, watching, made, waiting, skipped, written>>

Over(c) == conn[c] \in {"closing", "ended"}

\* A handler ends, whatever it answered, also when it broke.
Finish(h) ==
    /\ work[h] = "running"
    /\ work' = [work EXCEPT ![h] = "over"]
    /\ reached' = [reached EXCEPT ![h] = None]
    /\ asked' = asked \ {h}
    /\ LET r == reached[h]
       IN IF r # None /\ Over(r) /\ LastHoldEnds
             /\ (~Held(r, h) \/ ~FinishSparesHolders)
          THEN LetGo(r)
          ELSE UNCHANGED <<watching, waiting>>
    /\ UNCHANGED <<late, conn, kept, made, skipped, queued, written>>

Step ==
    \/ \E c \in Conns :
        Open(c) \/ Happens(c) \/ Tell(c) \/ Write(c) \/ End(c) \/ Closed(c)
    \/ \E h \in Handlers : Start(h) \/ Watch(h) \/ Finish(h)

Next == Step /\ UNCHANGED case

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ case \in Cases
    /\ late \in BOOLEAN
    /\ conn \in [Conns -> {"none", "open", "closing", "ended"}]
    /\ kept \in [Ids -> Conns \cup {None}]
    /\ work \in [Handlers -> {"none", "running", "over"}]
    /\ reached \in [Handlers -> Conns \cup {None}]
    /\ asked \subseteq Handlers
    /\ watching \in [Conns -> SUBSET Handlers]
    /\ made \in [Conns -> 0..Events]
    /\ \A c \in Conns :
        /\ waiting[c] \in Seq(1..Events)
        /\ queued[c] \in Seq(1..Events)
        /\ written[c] \in Seq(1..Events)
        /\ skipped[c] \subseteq 1..Events

\* A connection hears only what its own requests asked for.
OnlyItsOwn == \A c \in Conns : \A h \in watching[c] : ConnOf(h) = c

\* What a running handler started is not taken from under it.
HoldersKeepIt ==
    \A h \in asked : work[h] = "running" => h \in watching[reached[h]]

\* Events are written in the order they happened.
InOrder ==
    \A c \in Conns : \A i, j \in 1..Len(written[c]) :
        i < j => written[c][i] < written[c][j]

InSeq(s) == {s[i] : i \in 1..Len(s)}

\* While a connection is open, an event is written, on its way, or known to the
\* area as skipped. None is lost without the area knowing.
NoneLostUnknown ==
    \A c \in Conns : conn[c] = "open" =>
        InSeq(written[c]) \cup InSeq(queued[c]) \cup InSeq(waiting[c])
            \cup skipped[c] = 1..made[c]

\* An area tells no more than fits, and what waits is bounded on both sides.
Bounded ==
    \A c \in Conns : Len(queued[c]) <= SocketRoom /\ Len(waiting[c]) <= AreaRoom

\* A connection that ended and whose handlers ended leaves nothing behind.
NothingLeftBehind ==
    \A c \in Conns : (Over(c) /\ ~Held(c, None)) =>
        /\ kept[IdOf(c)] # c
        /\ watching[c] = {}
        /\ waiting[c] = <<>>

\* Nothing is told to a connection after its end, and nothing waits for one that
\* is gone. `late` remembers that something was told too late.
NothingAfterTheEnd ==
    /\ ~late
    /\ \A c \in Conns : conn[c] = "ended" => queued[c] = <<>>
====
