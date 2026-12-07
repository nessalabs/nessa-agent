------------------------- MODULE SandboxEgressRefresh -------------------------
EXTENDS Naturals, FiniteSets

\* The egress allow set of one team chat's sandbox while turns start in it.
\* What the chat reaches (its bound profile and that profile's GitHub App
\* connectors) can move at any time. The runner enforces the last policy the
\* leader sent on its connection. This model checks that a turn's input
\* reaches the runner only after a policy derived at or after that turn was
\* bound, and that a policy on a connection never goes back to an older
\* reading.

\* Defences (TRUE = on). Each has a negative control that turns it off.
HoldInput == TRUE
ForItsTurn == TRUE
DropStale == TRUE
OwnConnection == TRUE
Rearm == TRUE
CompareAll == TRUE

ControlScope == TRUE

MaxSource == 1
MaxTurns == 2
MaxRevision == 2
MaxConnection == 1

VARIABLES
  source,    \* how many times what the chat reaches has moved
  link,      \* the runner's connection: "up" | "down"
  conn,      \* which connection this is
  policy,    \* the reading of source the connection's policy was derived from
  published, \* the revision of the policy on the connection
  revision,  \* the last revision a derivation took on the connection
  flights,   \* derivations on their way: [rev, seen, turn, conn]
  turn,      \* the turn bound to the run (0: none yet)
  boundAt,   \* source when that turn was bound
  owed,      \* the turn's input waits for its derivation
  asked,     \* that derivation was started
  sent,      \* the last turn whose input was sent to the runner
  early,     \* an input reached the runner under a policy older than its turn
  back       \* a policy on a connection was replaced by an older reading

vars == <<source, link, conn, policy, published, revision, flights, turn,
          boundAt, owed, asked, sent, early, back>>

Flight == [rev : 1..MaxRevision, seen : 0..MaxSource, turn : 1..MaxTurns,
           conn : 0..MaxConnection]

TypeOK ==
  /\ source \in 0..MaxSource
  /\ link \in {"up", "down"}
  /\ conn \in 0..MaxConnection
  /\ policy \in 0..MaxSource
  /\ published \in 0..MaxRevision
  /\ revision \in 0..MaxRevision
  /\ flights \subseteq Flight
  /\ turn \in 0..MaxTurns
  /\ boundAt \in 0..MaxSource
  /\ owed \in BOOLEAN
  /\ asked \in BOOLEAN
  /\ sent \in 0..MaxTurns
  /\ early \in BOOLEAN
  /\ back \in BOOLEAN

Init ==
  /\ source = 0
  /\ link = "up"
  /\ conn = 0
  /\ policy = 0
  /\ published = 0
  /\ revision = 0
  /\ flights = {}
  /\ turn = 0
  /\ boundAt = 0
  /\ owed = FALSE
  /\ asked = FALSE
  /\ sent = 0
  /\ early = FALSE
  /\ back = FALSE

\* The chat's profile is bound or changed, a connector is attached to or
\* taken off that profile, or the policy's answer for a host changes.
Change ==
  /\ source < MaxSource
  /\ source' = source + 1
  /\ UNCHANGED <<link, conn, policy, published, revision, flights, turn,
                 boundAt, owed, asked, sent, early, back>>

\* A turn is bound to the run: the run table owes it a derivation and holds
\* its input.
Bind ==
  /\ turn < MaxTurns
  /\ turn' = turn + 1
  /\ boundAt' = source
  /\ owed' = TRUE
  /\ asked' = FALSE
  /\ UNCHANGED <<source, link, conn, policy, published, revision, flights,
                 sent, early, back>>

\* The gateway starts the owed derivation: it takes the connection's next
\* revision and reads what the chat reaches now.
Ask ==
  /\ owed /\ ~asked
  /\ link = "up"
  /\ revision < MaxRevision
  /\ revision' = revision + 1
  /\ flights' = flights \cup
       {[rev |-> revision + 1, seen |-> source, turn |-> turn, conn |-> conn]}
  /\ asked' = TRUE
  /\ UNCHANGED <<source, link, conn, policy, published, turn, boundAt, owed,
                 sent, early, back>>

\* The gateway finds the connection's policy was derived from what a
\* derivation would read now (the candidate hosts and the policy's answer
\* for each): nothing is derived or sent and the turn may send.
Skip ==
  /\ owed /\ ~asked
  /\ link = "up"
  /\ CompareAll => policy = source
  /\ owed' = FALSE
  /\ UNCHANGED <<source, link, conn, policy, published, revision, flights,
                 turn, boundAt, asked, sent, early, back>>

Reaches(f) == link = "up" /\ (OwnConnection => f.conn = conn)
Newer(f) == DropStale => f.rev > published
Settles(f) == ForItsTurn => f.turn = turn

\* A derivation lands. On its own connection, and newer than what the
\* connection holds, it becomes the policy and the turn that asked for it
\* may send. One that cannot be sent is asked again.
Land(f) ==
  /\ f \in flights
  /\ flights' = flights \ {f}
  /\ IF Reaches(f)
       THEN /\ IF Newer(f)
                 THEN /\ policy' = f.seen
                      /\ published' = f.rev
                      /\ back' = (back \/ f.seen < policy)
                 ELSE UNCHANGED <<policy, published, back>>
            /\ owed' = (owed /\ ~Settles(f))
            /\ UNCHANGED asked
       ELSE /\ asked' = (asked /\ ~(f.turn = turn /\ f.conn = conn))
            /\ UNCHANGED <<policy, published, back, owed>>
  /\ UNCHANGED <<source, link, conn, revision, turn, boundAt, sent, early>>

\* The turn's input goes to the runner, behind the policy on the same
\* connection.
SendInput ==
  /\ turn > sent
  /\ link = "up"
  /\ HoldInput => ~owed
  /\ sent' = turn
  /\ early' = (early \/ policy < boundAt)
  /\ UNCHANGED <<source, link, conn, policy, published, revision, flights,
                 turn, boundAt, owed, asked, back>>

\* The runner's connection drops.
Drop ==
  /\ link = "up"
  /\ conn < MaxConnection
  /\ link' = "down"
  /\ UNCHANGED <<source, conn, policy, published, revision, flights, turn,
                 boundAt, owed, asked, sent, early, back>>

\* The runner is adopted on a new connection and its revisions start again.
\* Admission derives the policy it starts with, or, when a newer derivation
\* overtook it, the connection starts with nothing allowed (reading 0). The
\* bound turn's input goes out again on the new connection, so the run table
\* owes the turn a derivation on that connection before it does.
Adopt ==
  /\ link = "down"
  /\ link' = "up"
  /\ conn' = conn + 1
  /\ \E start \in {0, source} : policy' = start
  /\ published' = 0
  /\ revision' = 0
  /\ sent' = IF turn > 0 THEN turn - 1 ELSE sent
  /\ owed' = (owed \/ (Rearm /\ turn > 0))
  /\ asked' = FALSE
  /\ UNCHANGED <<source, flights, turn, boundAt, early, back>>

Next ==
  \/ Change \/ Bind \/ Ask \/ Skip \/ SendInput \/ Drop \/ Adopt
  \/ \E f \in flights : Land(f)

Spec == Init /\ [][Next]_vars

Witness == TRUE

\* A turn's input reaches the runner only under a policy derived at or after
\* the moment that turn was bound.
InputAfterItsPolicy == ~early

\* On one connection the policy is never replaced by an older reading.
PolicyNeverGoesBack == ~back

=============================================================================
