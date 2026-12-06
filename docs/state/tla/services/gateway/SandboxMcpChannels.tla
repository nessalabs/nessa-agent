------------------------- MODULE SandboxMcpChannels -------------------------
EXTENDS Naturals, FiniteSets

\* The MCP stand-ins of one turn that runs in a team chat's sandbox. Each
\* stand-in connects to the runner, which gives it a channel of the turn's
\* run and tells the leader. The leader's run table holds the channel, and the
\* gateway's relay serves it as it serves a local stand-in. This model checks
\* that a channel is served only for the live run it belongs to and only for
\* that run's chat, that a run holds a bounded number of them, and that a
\* stand-in the leader does not serve is told so.

\* Defences (TRUE = on). Each has a negative control that turns it off.
OpenOnlyLiveRun == TRUE
CloseWithRun == TRUE
CapChannels == TRUE
BoundToChat == TRUE
SettleUnanswered == TRUE

ControlScope == TRUE

Chans == {"a", "b"}
MaxOpen == 1

VARIABLES
  run,    \* "live" | "ended": the leader's run table entry
  lead,   \* per channel, the run table's stream and the relay session on
          \* it: "none" | "open" (held and served) | "closed"
  stand,  \* per channel, the stand-in's socket at the runner:
          \* "none" | "open" | "closed"
  tok,    \* per channel, whose grant the stand-in's hello carries:
          \* "own" (this run's chat) | "other"
  opened, \* channels whose opened frame is on its way to the leader
  bytes,  \* channels with stand-in bytes on their way to the leader
  closes, \* channels the leader told the runner to close, on their way
  link    \* the runner's connection: "up" | "down" (reconnecting: the leader
          \* reads what the runner replays but may not send yet)

vars == <<run, lead, stand, tok, opened, bytes, closes, link>>

Told(c) == IF link # "down" THEN closes \cup {c} ELSE closes

TypeOK ==
  /\ run \in {"live", "ended"}
  /\ lead \in [Chans -> {"none", "open", "closed"}]
  /\ stand \in [Chans -> {"none", "open", "closed"}]
  /\ tok \in [Chans -> {"own", "other"}]
  /\ opened \subseteq Chans
  /\ bytes \subseteq Chans
  /\ closes \subseteq Chans
  /\ link \in {"up", "down"}

Init ==
  /\ run = "live"
  /\ lead = [c \in Chans |-> "none"]
  /\ stand = [c \in Chans |-> "none"]
  /\ tok = [c \in Chans |-> "own"]
  /\ opened = {}
  /\ bytes = {}
  /\ closes = {}
  /\ link = "up"

Open == {c \in Chans : lead[c] = "open"}

\* A stand-in of the turn connects with a grant: the runner names its
\* channel to the leader, and the stand-in's hello follows as bytes.
Connect(c, t) ==
  /\ stand[c] = "none"
  /\ link # "down"
  /\ stand' = [stand EXCEPT ![c] = "open"]
  /\ tok' = [tok EXCEPT ![c] = t]
  /\ opened' = opened \cup {c}
  /\ bytes' = bytes \cup {c}
  /\ UNCHANGED <<run, lead, closes, link>>

Admitted(c) ==
  /\ OpenOnlyLiveRun => run = "live"
  /\ lead[c] = "none"
  /\ CapChannels => Cardinality(Open) < MaxOpen

\* The opened frame reaches the leader. An admitted channel is held by the
\* run table and its hello is read by the relay, which serves it only under
\* a grant of the run's own chat. Anything else is told to close. Only
\* channel b ever carries another chat's grant: one is enough to show it.
Opened(c) ==
  /\ c \in opened
  /\ opened' = opened \ {c}
  /\ IF Admitted(c)
       THEN IF BoundToChat => tok[c] = "own"
              THEN /\ lead' = [lead EXCEPT ![c] = "open"]
                   /\ closes' = closes
              ELSE /\ lead' = [lead EXCEPT ![c] = "closed"]
                   /\ closes' = Told(c)
       ELSE /\ lead' = [lead EXCEPT ![c] = IF @ = "none" THEN "closed" ELSE @]
            /\ closes' = Told(c)
  /\ UNCHANGED <<run, stand, tok, bytes, link>>

\* Stand-in bytes reach the leader: they go to the server of a served
\* channel; on a channel the run table does not hold open, answered with a close.
Bytes(c) ==
  /\ c \in bytes
  /\ c \notin opened
  /\ bytes' = bytes \ {c}
  /\ IF lead[c] # "open" /\ run = "live"
       THEN closes' = Told(c)
       ELSE closes' = closes
  /\ UNCHANGED <<run, lead, stand, tok, opened, link>>

\* The relay's session ends: refused later, or its server ended.
RelayEnds(c) ==
  /\ lead[c] = "open"
  /\ lead' = [lead EXCEPT ![c] = "closed"]
  /\ closes' = Told(c)
  /\ UNCHANGED <<run, stand, tok, opened, bytes, link>>

\* The close reaches the runner, which closes the stand-in's socket; the
\* stand-in leaves.
Close(c) ==
  /\ c \in closes
  /\ closes' = closes \ {c}
  /\ stand' = [stand EXCEPT ![c] = IF @ = "open" THEN "closed" ELSE @]
  /\ UNCHANGED <<run, lead, tok, opened, bytes, link>>

\* The stand-in leaves by itself and the runner says its channel closed.
Leave(c) ==
  /\ stand[c] = "open"
  /\ c \notin opened
  /\ stand' = [stand EXCEPT ![c] = "closed"]
  /\ lead' = [lead EXCEPT ![c] = IF @ = "open" THEN "closed" ELSE @]
  /\ UNCHANGED <<run, tok, opened, bytes, closes, link>>

\* The run ends in the leader's table: its channels end with it.
RunEnds ==
  /\ run = "live"
  /\ run' = "ended"
  /\ IF CloseWithRun
       THEN lead' = [c \in Chans |-> IF lead[c] = "open" THEN "closed" ELSE lead[c]]
       ELSE UNCHANGED lead
  /\ UNCHANGED <<stand, tok, opened, bytes, closes, link>>

\* The runner's connection drops. What was on its way either way is lost.
\* The runner dials again and replays the bytes nobody acknowledged: those of
\* every stand-in the leader does not serve. It does not say "opened" again.
Drop ==
  /\ link = "up"
  /\ link' = "down"
  /\ opened' = {}
  /\ closes' = {}
  /\ bytes' = {c \in Chans : stand[c] = "open" /\ lead[c] # "open"}
  /\ UNCHANGED <<run, lead, stand, tok>>

\* The runner is adopted again. It closes every stand-in the leader never
\* answered: its opened frame may be lost and is not said again. A channel
\* the leader closed while it could not send is closed by the leader now.
Adopt ==
  /\ link = "down"
  /\ link' = "up"
  /\ stand' = [c \in Chans |->
       IF stand[c] = "open" /\ lead[c] = "none" /\ SettleUnanswered
         THEN "closed" ELSE stand[c]]
  /\ closes' = closes \cup {c \in Chans : stand[c] = "open" /\ lead[c] = "closed"}
  /\ UNCHANGED <<run, lead, tok, opened, bytes>>

Next ==
  \/ RunEnds
  \/ Drop
  \/ Adopt
  \/ \E c \in Chans :
       \/ Connect(c, "own")
       \/ (c = "b" /\ Connect(c, "other"))
       \/ Opened(c) \/ Bytes(c)
       \/ RelayEnds(c) \/ Close(c) \/ Leave(c)

Spec == Init /\ [][Next]_vars

Witness == TRUE

\* A server is reached only through a channel of a run that is live.
ServedOnlyInLiveRun ==
  \A c \in Chans : lead[c] = "open" => run = "live"

\* A server is reached only under a grant of the run's own chat.
OnlyOwnChatServed ==
  \A c \in Chans : lead[c] = "open" => tok[c] = "own"

\* A run holds at most MaxOpen channels.
ChannelsBounded == Cardinality(Open) <= MaxOpen

\* While the run is live, a connected stand-in the leader does not serve has
\* a frame on its way that will end it: it never waits for ever.
NoStrandedStandIn ==
  \A c \in Chans :
    (run = "live" /\ stand[c] = "open" /\ lead[c] # "open")
      => (c \in opened \/ c \in bytes \/ c \in closes \/ link = "down")

=============================================================================
