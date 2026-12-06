---- MODULE DeploymentHost ----------------------------------------------------
\* Piece 3, P3.1: how one cell process holds the runtime of one deployment
\* (`DeploymentHost` in `nessa-gateway/src/cell`). The tenancy row says
\* whether the cell serves the deployment; the control plane changes it at
\* any time. The host keeps one slot per deployment: idle, starting (one
\* factory start in flight), running, or closing (the runtime was told to
\* stop, or a start that is no longer wanted has not come back yet). A
\* request is admitted only on a row read as Serving in that step, and a
\* request that already holds a runtime checks the runtime's closing flag
\* before each piece of work.
EXTENDS Integers, FiniteSets, TLC

CONSTANTS MaxGen, MaxPuts

\* Design choices; a negative control is one edit.
AdmitReadsRow == TRUE         \* FALSE: admit hands out a running runtime without reading the row
TripOnLeave == TRUE           \* FALSE: the host sees the row leave Serving and leaves the runtime open
WaitForStop == TRUE           \* FALSE: the slot is free as soon as the runtime is told to stop
CancelWaitsForStart == TRUE   \* FALSE: the slot is free while an unwanted start is still in flight
RequestChecksClosing == TRUE  \* FALSE: a request works on a runtime that was told to stop
LostWaitsForStop == TRUE      \* FALSE: the slot is free as soon as the running runtime is found lost

VARIABLES
  row,      \* "none" | "serving" | "suspended" | "gone"     owner: the cell's tenancy store
  puts,     \* how many times the control plane wrote the row (bound)
  slot,     \* [st, gen]: st in idle | starting | running | closing   owner: the host
  known,    \* the row state the host last read
  flights,  \* generations whose factory start has not come back
  open,     \* generations whose runtime exists and was not told to stop
  closing,  \* generations whose runtime was told to stop and still holds its stores
  held,     \* generations a request was handed
  next,     \* the next generation number
  badHand,  \* ghost: a runtime was handed out in a step where the row was not Serving
  badWork,  \* ghost: a request worked on a runtime that was told to stop
  resumed,  \* ghost: a second runtime ran after the first was stopped
  cut,      \* ghost: a start came back unwanted and its runtime was stopped at once
  failed,   \* ghost: a start failed
  lost      \* ghost: a running runtime ended by itself

vars == <<row, puts, slot, known, flights, open, closing, held, next,
          badHand, badWork, resumed, cut, failed, lost>>

Idle == [st |-> "idle", gen |-> 0]

Init ==
  /\ row = "none" /\ puts = 0
  /\ slot = Idle /\ known = "none"
  /\ flights = {} /\ open = {} /\ closing = {} /\ held = {}
  /\ next = 1
  /\ badHand = FALSE /\ badWork = FALSE
  /\ resumed = FALSE /\ cut = FALSE /\ failed = FALSE /\ lost = FALSE

\* The control plane writes the row. Gone is terminal (model TenancyRow).
Put(st) ==
  /\ puts < MaxPuts /\ row # "gone" /\ st # row
  /\ row' = st /\ puts' = puts + 1
  /\ UNCHANGED <<slot, known, flights, open, closing, held, next,
                 badHand, badWork, resumed, cut, failed, lost>>

\* The host learns the row is not Serving: on a wake, on its poll, or in admit.
Leave ==
  CASE slot.st = "running" /\ TripOnLeave ->
         /\ open' = open \ {slot.gen}
         /\ closing' = closing \cup {slot.gen}
         /\ slot' = IF WaitForStop THEN [slot EXCEPT !.st = "closing"] ELSE Idle
         /\ UNCHANGED flights
    [] slot.st = "starting" ->
         /\ slot' = IF CancelWaitsForStart THEN [slot EXCEPT !.st = "closing"] ELSE Idle
         /\ UNCHANGED <<open, closing, flights>>
    [] OTHER -> UNCHANGED <<slot, open, closing, flights>>

Observe ==
  /\ known' = row
  /\ IF row # "serving" THEN Leave ELSE UNCHANGED <<slot, open, closing, flights>>
  /\ UNCHANGED <<row, puts, held, next, badHand, badWork, resumed, cut, failed, lost>>

\* A request asks for the deployment's runtime.
Admit ==
  LET read == IF AdmitReadsRow THEN row ELSE known IN
  /\ IF AdmitReadsRow THEN known' = row ELSE UNCHANGED known
  /\ IF read # "serving" /\ AdmitReadsRow
       THEN /\ Leave
            /\ UNCHANGED <<held, next, badHand>>
       ELSE CASE slot.st = "idle" /\ read = "serving" /\ next <= MaxGen ->
                   /\ slot' = [st |-> "starting", gen |-> next]
                   /\ flights' = flights \cup {next}
                   /\ next' = next + 1
                   /\ UNCHANGED <<open, closing, held, badHand>>
              [] slot.st = "running" ->
                   /\ held' = held \cup {slot.gen}
                   /\ badHand' = (badHand \/ row # "serving")
                   /\ UNCHANGED <<slot, flights, open, closing, next>>
              [] OTHER ->
                   UNCHANGED <<slot, flights, open, closing, held, next, badHand>>
  /\ UNCHANGED <<row, puts, badWork, resumed, cut, failed, lost>>

\* A factory start comes back with a runtime. It runs only if the slot still
\* waits for that generation; otherwise it is told to stop at once. The row is
\* not read here: the host reads it in the next admit or observe.
Started(g) ==
  /\ g \in flights
  /\ flights' = flights \ {g}
  /\ IF slot.st = "starting" /\ slot.gen = g
       THEN /\ slot' = [slot EXCEPT !.st = "running"]
            /\ open' = open \cup {g}
            /\ resumed' = (resumed \/ g > 1)
            /\ UNCHANGED <<closing, cut>>
       ELSE /\ closing' = closing \cup {g}
            /\ cut' = TRUE
            /\ UNCHANGED <<slot, open, resumed>>
  /\ UNCHANGED <<row, puts, known, held, next, badHand, badWork, failed, lost>>

\* A factory start fails: nothing was made.
StartFailed(g) ==
  /\ g \in flights
  /\ flights' = flights \ {g}
  /\ slot' = IF slot.gen = g /\ slot.st \in {"starting", "closing"} THEN Idle ELSE slot
  /\ failed' = TRUE
  /\ UNCHANGED <<row, puts, known, open, closing, held, next, badHand, badWork, resumed, cut, lost>>

\* A runtime that was told to stop has let go of its stores.
Stopped(g) ==
  /\ g \in closing
  /\ closing' = closing \ {g}
  /\ slot' = IF slot.st = "closing" /\ slot.gen = g /\ g \notin flights THEN Idle ELSE slot
  /\ UNCHANGED <<row, puts, known, flights, open, held, next,
                 badHand, badWork, resumed, cut, failed, lost>>

\* The running runtime ended by itself (its process exited). The host treats
\* it as told to stop, whatever the row says, and waits for it like any other.
Lost ==
  /\ slot.st = "running"
  /\ open' = open \ {slot.gen}
  /\ closing' = closing \cup {slot.gen}
  /\ slot' = IF LostWaitsForStop THEN [slot EXCEPT !.st = "closing"] ELSE Idle
  /\ lost' = TRUE
  /\ UNCHANGED <<row, puts, known, flights, held, next,
                 badHand, badWork, resumed, cut, failed>>

\* A request that holds a runtime does a piece of work on it.
Work(g) ==
  /\ g \in held
  /\ IF RequestChecksClosing THEN g \in open ELSE g \in open \cup closing
  /\ badWork' = (badWork \/ g \in closing)
  /\ UNCHANGED <<row, puts, slot, known, flights, open, closing, held, next,
                 badHand, resumed, cut, failed, lost>>

Next ==
  \/ \E st \in {"serving", "suspended", "gone"} : Put(st)
  \/ Observe \/ Admit \/ Lost
  \/ \E g \in 1..MaxGen : Started(g) \/ StartFailed(g) \/ Stopped(g) \/ Work(g)

Spec == Init /\ [][Next]_vars

\* ---- rules ----

\* One deployment has at most one start in flight or runtime holding its stores.
OneRuntime == Cardinality(flights \cup open \cup closing) <= 1

\* A runtime is handed to a request only in a step that read the row as Serving.
HandedOnlyWhenServing == ~badHand

\* Once the host has read a row that is not Serving, no runtime of it is open.
ClosedOnceKnown == known # "serving" => open = {}

\* No request works on a runtime that was told to stop.
NoWorkOnClosing == ~badWork

\* The slot names what exists: running has its open runtime, idle has nothing.
SlotMatches ==
  /\ slot.st = "running" => open = {slot.gen}
  /\ slot.st = "idle" => flights \cup open \cup closing = {}
  /\ slot.st = "starting" => flights = {slot.gen}

TypeOK ==
  /\ row \in {"none", "serving", "suspended", "gone"}
  /\ slot.st \in {"idle", "starting", "running", "closing"}
  /\ slot.gen \in 0..MaxGen
  /\ next \in 1..(MaxGen + 1)

\* Witnesses (each must be breakable).
NoResume == ~resumed
NoCutStart == ~cut
NoFailedStart == ~failed
NoLost == ~lost
NoHandout == held = {}

Witness == TRUE
=============================================================================
