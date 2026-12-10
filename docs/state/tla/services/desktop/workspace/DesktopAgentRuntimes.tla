---- MODULE DesktopAgentRuntimes ----
\* Settings › Connections › Agents: what the window holds of one agent's
\* runtime status, and when its row stops saying "Checking".
\*
\* The gateway publishes a status per agent with a generation; every listing
\* frame on agents.subscribe carries it with the gateway's epoch, in order on
\* one connection. A read (agents.list) answers what is published when the
\* gateway reads it and can land after later frames. A Re-check is a command whose answer names the generation
\* to wait for; it travels apart from the frames, so either can come first.
\* A restart drops the connection with every frame and request on it and
\* starts a new epoch whose generations count again from zero.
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
  held,      \* the status the window holds
  asking,    \* a Re-check sent and not answered
  target,    \* the generation the window waits for
  pressed,   \* the epoch the window held when Re-check was pressed
  clicks,    \* Re-checks pressed so far
  waited     \* ghost: the last target the window took

vars == <<epoch, gen, pub, frames, read, requests, answers, held, asking, target,
          pressed, clicks, waited>>

Stamp == [epoch: 0..MaxEpoch, gen: 0..MaxGen]
Answer == [epoch: 0..MaxEpoch, gen: 0..MaxGen, ok: BOOLEAN]

TypeOK ==
  /\ epoch \in 1..MaxEpoch /\ gen \in 0..MaxGen /\ pub \in 0..MaxGen
  /\ frames \in Seq(Stamp) /\ read \in Stamp /\ requests \in 0..MaxClicks
  /\ answers \subseteq Answer
  /\ held \in Stamp /\ asking \in BOOLEAN /\ target \in Stamp
  /\ pressed \in 0..MaxEpoch /\ clicks \in 0..MaxClicks /\ waited \in Stamp

Checking == asking \/ target # None

Init ==
  /\ epoch = 1 /\ gen = 1 /\ pub = 0
  /\ frames = <<>> /\ read = None /\ requests = 0 /\ answers = {}
  /\ held = None /\ asking = FALSE /\ target = None
  /\ pressed = 0 /\ clicks = 0 /\ waited = None

\* The window's rules, as the reducer applies them.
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

\* An input (capture, snapshot, pin, a probe noticing a change).
Input ==
  /\ gen < MaxGen
  /\ gen' = gen + 1
  /\ UNCHANGED <<read, epoch, pub, frames, requests, answers, held, asking, target,
                 pressed, clicks, waited>>

Publish ==
  /\ pub < gen
  /\ pub' = gen
  /\ frames' = Append(frames, [epoch |-> epoch, gen |-> gen])
  /\ UNCHANGED <<read, epoch, gen, requests, answers, held, asking, target, pressed,
                 clicks, waited>>

Press ==
  /\ held # None /\ ~Checking /\ clicks < MaxClicks
  /\ clicks' = clicks + 1 /\ asking' = TRUE /\ requests' = requests + 1
  /\ pressed' = held.epoch
  /\ UNCHANGED <<read, epoch, gen, pub, frames, answers, held, target, waited>>

Accept ==
  /\ requests > 0 /\ gen < MaxGen
  /\ requests' = requests - 1 /\ gen' = gen + 1
  /\ answers' = answers \cup {[epoch |-> epoch, gen |-> gen + 1, ok |-> TRUE]}
  /\ UNCHANGED <<read, epoch, pub, frames, held, asking, target, pressed, clicks,
                 waited>>

\* Rate limited, or no generation left to start in this bounded run.
Refuse ==
  /\ requests > 0
  /\ requests' = requests - 1
  /\ answers' = answers \cup {[epoch |-> epoch, gen |-> 0, ok |-> FALSE]}
  /\ UNCHANGED <<read, epoch, gen, pub, frames, held, asking, target, pressed,
                 clicks, waited>>

Hear(a) ==
  /\ answers' = answers \ {a}
  /\ asking' = FALSE
  /\ IF a.ok
       THEN /\ target' = TakeTarget(a, held, pressed)
            /\ waited' = [epoch |-> a.epoch, gen |-> a.gen]
       ELSE UNCHANGED <<target, waited>>
  /\ UNCHANGED <<read, epoch, gen, pub, frames, requests, held, pressed, clicks>>

Receive ==
  /\ frames # <<>>
  /\ LET f == Head(frames)
         h == Newer(held, f)
     IN /\ held' = h
        /\ target' = IF Settled(target, h) THEN None ELSE target
  /\ frames' = Tail(frames)
  /\ UNCHANGED <<read, epoch, gen, pub, requests, answers, asking, pressed, clicks,
                 waited>>

Ask ==
  /\ read = None /\ pub > 0
  /\ read' = [epoch |-> epoch, gen |-> pub]
  /\ UNCHANGED <<epoch, gen, pub, frames, requests, answers, held, asking,
                 target, pressed, clicks, waited>>

Land ==
  /\ read # None
  /\ LET h == Newer(held, read)
     IN /\ held' = h
        /\ target' = IF Settled(target, h) THEN None ELSE target
  /\ read' = None
  /\ UNCHANGED <<epoch, gen, pub, frames, requests, answers, asking, pressed,
                 clicks, waited>>

\* The connection drops: requests on it fail, frames and a read answered on
\* it are dropped, and the window hears each lost request as an error.
Restart ==
  /\ epoch < MaxEpoch
  /\ epoch' = epoch + 1 /\ gen' = 1 /\ pub' = 0
  /\ frames' = <<>> /\ read' = None /\ requests' = 0
  /\ answers' = answers \cup
       IF requests > 0 THEN {[epoch |-> epoch, gen |-> 0, ok |-> FALSE]} ELSE {}
  /\ UNCHANGED <<held, asking, target, pressed, clicks, waited>>

Next ==
  \/ Input \/ Publish \/ Press \/ Accept \/ Refuse \/ Receive \/ Restart
  \/ Ask \/ Land
  \/ \E a \in answers : Hear(a)

Spec ==
  /\ Init /\ [][Next]_vars
  /\ WF_vars(Publish) /\ WF_vars(Accept) /\ WF_vars(Refuse) /\ WF_vars(Receive)
  /\ WF_vars(Land)
  /\ \A a \in Answer : WF_vars(a \in answers /\ Hear(a))

\* RUNUPD-021: a row that stopped checking shows a status at or after the
\* generation its Re-check started, unless that gateway process has gone.
DoneMeansSeen ==
  (~Checking /\ waited # None /\ waited.epoch = held.epoch) => held.gen >= waited.gen

\* RUNUPD-010: once every frame has arrived, the window holds what the
\* gateway publishes now, across a restart.
HeldCurrent == (frames = <<>> /\ read = None /\ pub > 0) => held = [epoch |-> epoch, gen |-> pub]

\* RUNUPD-021: an older status never replaces a newer one in one epoch.
NeverOlder == [][held.epoch = held'.epoch => held'.gen >= held.gen]_vars

\* Probes replace this with the negation of a reachable situation.
Witness == TRUE

\* A Re-check always ends.
CheckingEnds == Checking ~> ~Checking

====
