---- MODULE DesktopAgentRuntimes ----
\* Settings › Connections › Agents: what the window holds of one agent's
\* runtime status, and when its row stops saying "Checking".
\*
\* The gateway publishes a status per agent with a generation; every listing
\* frame on agents.subscribe carries it with the gateway's epoch, in order on
\* one connection. A read (agents.list) answers what is published when the
\* gateway reads it and can land after later frames. A Re-check is a command
\* whose answer names the generation to wait for; it travels apart from the
\* frames, so either can come first. A restart drops the connection with
\* every frame, read and request on it and starts a new epoch whose
\* generations count again from one.
\*
\* A generation here is one step of the wire's order: a wire generation's
\* resolving status and its settled status are two steps, and a Re-check's
\* answer names the settled one.
\*
\* The window keeps the newest status by (epoch, generation), replacing it
\* outright on a new epoch, and keeps one Re-check target. The row is
\* "Checking" while a Re-check is unanswered or its target is unmet.
EXTENDS Naturals, Sequences

CONSTANTS MaxGen, MaxEpoch, MaxClicks

None == [epoch |-> 0, gen |-> 0]

VARIABLES
  epoch,     \* the gateway process now
  gen,       \* the newest generation HostRuntimes started in this epoch
  pub,       \* the generation it has published in this epoch
  frames,    \* listing frames on the connection, in order
  read,      \* one read's answer on its way, or None
  requests,  \* Re-check requests the gateway has not answered
  answers,   \* Re-check answers on their way to the window
  win        \* the window: held status, asking, target, pressed epoch,
             \* presses, and two ghosts (waited: the last target taken;
             \* peak: the newest status held in the held epoch)

vars == <<epoch, gen, pub, frames, read, requests, answers, win>>

Stamp == [epoch: 0..MaxEpoch, gen: 0..MaxGen]
Answer == [epoch: 0..MaxEpoch, gen: 0..MaxGen, ok: BOOLEAN]

TypeOK ==
  /\ epoch \in 1..MaxEpoch /\ gen \in 0..MaxGen /\ pub \in 0..MaxGen
  /\ frames \in Seq(Stamp) /\ read \in Stamp /\ requests \in 0..MaxClicks
  /\ answers \subseteq Answer
  /\ win.held \in Stamp /\ win.asking \in BOOLEAN /\ win.target \in Stamp
  /\ win.pressed \in 0..MaxEpoch /\ win.clicks \in 0..MaxClicks
  /\ win.waited \in Stamp /\ win.peak \in Stamp

Checking == win.asking \/ win.target # None

Init ==
  /\ epoch = 1 /\ gen = 1 /\ pub = 0
  /\ frames = <<>> /\ read = None /\ requests = 0 /\ answers = {}
  /\ win = [held |-> None, asking |-> FALSE, target |-> None, pressed |-> 0,
            clicks |-> 0, waited |-> None, peak |-> None]

\* The window's rules, as the store and the Agents tab apply them.
Newer(h, f) == IF h.epoch # f.epoch THEN f ELSE IF f.gen > h.gen THEN f ELSE h

Settled(t, h) == t # None /\ (t.epoch # h.epoch \/ h.gen >= t.gen)

\* An answer from the epoch held now is compared at once. One from another
\* epoch while the window still holds the epoch it pressed in comes from the
\* process that replaced it, whose first frame is still on its way. Any
\* other comes from a process the window has already seen replaced.
TakeTarget(a, h, e) ==
  IF a.epoch = h.epoch
    THEN IF h.gen >= a.gen THEN None ELSE [epoch |-> a.epoch, gen |-> a.gen]
    ELSE IF h.epoch = e THEN [epoch |-> a.epoch, gen |-> a.gen] ELSE None

Peak(p, h) == IF p.epoch = h.epoch /\ p.gen >= h.gen THEN p ELSE h

Hold(f) ==
  LET h == Newer(win.held, f)
  IN win' = [win EXCEPT !.held = h, !.peak = Peak(win.peak, h),
                        !.target = IF Settled(win.target, h) THEN None ELSE @]

\* An input (capture, snapshot, pin, a probe noticing a change).
Input ==
  /\ gen < MaxGen
  /\ gen' = gen + 1
  /\ UNCHANGED <<epoch, pub, frames, read, requests, answers, win>>

Publish ==
  /\ pub < gen
  /\ pub' = gen
  /\ frames' = Append(frames, [epoch |-> epoch, gen |-> gen])
  /\ UNCHANGED <<epoch, gen, read, requests, answers, win>>

Press ==
  /\ win.held # None /\ ~Checking /\ win.clicks < MaxClicks
  /\ requests' = requests + 1
  /\ win' = [win EXCEPT !.clicks = @ + 1, !.asking = TRUE, !.pressed = win.held.epoch]
  /\ UNCHANGED <<epoch, gen, pub, frames, read, answers>>

Accept ==
  /\ requests > 0 /\ gen < MaxGen
  /\ requests' = requests - 1 /\ gen' = gen + 1
  /\ answers' = answers \cup {[epoch |-> epoch, gen |-> gen + 1, ok |-> TRUE]}
  /\ UNCHANGED <<epoch, pub, frames, read, win>>

\* Rate limited, or no generation left to start in this bounded run.
Refuse ==
  /\ requests > 0
  /\ requests' = requests - 1
  /\ answers' = answers \cup {[epoch |-> epoch, gen |-> 0, ok |-> FALSE]}
  /\ UNCHANGED <<epoch, gen, pub, frames, read, win>>

Hear(a) ==
  /\ answers' = answers \ {a}
  /\ win' = IF a.ok
              THEN [win EXCEPT !.asking = FALSE,
                               !.target = TakeTarget(a, win.held, win.pressed),
                               !.waited = [epoch |-> a.epoch, gen |-> a.gen]]
              ELSE [win EXCEPT !.asking = FALSE]
  /\ UNCHANGED <<epoch, gen, pub, frames, read, requests>>

Receive ==
  /\ frames # <<>>
  /\ Hold(Head(frames))
  /\ frames' = Tail(frames)
  /\ UNCHANGED <<epoch, gen, pub, read, requests, answers>>

Ask ==
  /\ read = None /\ pub > 0
  /\ read' = [epoch |-> epoch, gen |-> pub]
  /\ UNCHANGED <<epoch, gen, pub, frames, requests, answers, win>>

Land ==
  /\ read # None
  /\ Hold(read)
  /\ read' = None
  /\ UNCHANGED <<epoch, gen, pub, frames, requests, answers>>

\* The connection drops: requests on it fail, frames and a read answered on
\* it are dropped, and the window hears each lost request as an error.
Restart ==
  /\ epoch < MaxEpoch
  /\ epoch' = epoch + 1 /\ gen' = 1 /\ pub' = 0
  /\ frames' = <<>> /\ read' = None /\ requests' = 0
  /\ answers' = answers \cup
       IF requests > 0 THEN {[epoch |-> epoch, gen |-> 0, ok |-> FALSE]} ELSE {}
  /\ UNCHANGED win

Next ==
  \/ Input \/ Publish \/ Press \/ Accept \/ Refuse \/ Receive \/ Restart
  \/ Ask \/ Land
  \/ \E a \in answers : Hear(a)

Spec == Init /\ [][Next]_vars

\* RUNUPD-021: a row that stopped checking shows a status at or after the
\* generation its Re-check started, unless that gateway process has gone.
DoneMeansSeen ==
  (~Checking /\ win.waited # None /\ win.waited.epoch = win.held.epoch)
    => win.held.gen >= win.waited.gen

\* RUNUPD-010: once every frame and read has arrived, the window holds what
\* the gateway publishes now, across a restart.
HeldCurrent ==
  (frames = <<>> /\ read = None /\ pub > 0) => win.held = [epoch |-> epoch, gen |-> pub]

\* RUNUPD-021: an older status never replaces a newer one in one epoch.
NeverOlder == win.held.epoch = win.peak.epoch => win.held.gen >= win.peak.gen

\* A Re-check always ends: once nothing more is on its way and the gateway
\* has published every generation it started, no row is still checking.
CheckingEnds ==
  (frames = <<>> /\ read = None /\ answers = {} /\ requests = 0 /\ pub = gen)
    => ~Checking

\* Probes replace this with the negation of a reachable situation.
Witness == TRUE

====
