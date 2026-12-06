---- MODULE TeamProfile --------------------------------------------------------
\* A team chat's agent profile edited while turns run (plan rev 4, contracts
\* 12, 19, 20; owner decisions 2026-12-03 20:23 and 20:26). The chat is
\* owned by team T1 and may be moved to team T2. Its profile is owned by T1
\* or by the org; it names the model the agent runs and the connectors
\* attached. Connectors are owned by T1, by the org, or by person a (a's own
\* sign-in). People edit the profile, start turns, and the leader makes
\* connector calls for a live turn; the agent's MCP server list is fixed
\* when its provider opens, so the agent may ask for a connector that has
\* since been detached. A deposed leader's late call is SandboxTurn's (it
\* carries the credential resolved when it was checked), so this model has
\* one leader.
\*
\* Effect logs: `calls` (connector calls that left the cell, with the
\* credential used and the ghost facts at decision time) and `reqs` (model
\* requests, with the model the agent really used).
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS None, MaxCalls, Scenarios

\* Design choices (scripts/state-docs/probes edit one definition).
AttachTeamOrOrgOnly == TRUE   \* Cedar: a connector attaches only if owned by the profile's team or the org
ResolveAtCall == TRUE         \* the leader resolves the connector set at each call (FALSE: snapshot at turn start)
ModelFixedAtStart == TRUE     \* the turn record fixes the model (FALSE: read from the profile per request)
TransferChecksProfile == TRUE \* moving the chat to another team needs a profile that team may use
StartChecksProfile == TRUE    \* a turn starts only on a profile the chat's owning team may use
FactsFromSession == TRUE      \* the turn record names the agent and model the session runs (FALSE: the profile's)
AlignOnlyIdle == TRUE         \* the chat is moved to the profile's agent and model only with no turn live
PeopleKeepOffSession == TRUE  \* FALSE: a person's setModel or switchAgent changes a team chat's session
OwnersHeldToSave == TRUE      \* the owner is read again, with owner moves held, until the turn record is saved
TeamStandInsOnly == TRUE      \* a team turn opens with its profile's connectors only (FALSE: its members' personal servers too)
PersonalRechecksChat == TRUE  \* a personal server's request first re-reads that the chat is still a person's (FALSE: admitted once at open)

Teams == {"T1", "T2"}
Org == "org"
Conns == {"cT1", "cOrg", "cA"}
ConnOwner(c) == CASE c = "cT1" -> "T1" [] c = "cOrg" -> Org [] c = "cA" -> "person:a"
Models == {"m1", "m2"}
Turns == {1, 2}

VARIABLES
  scenario,
  chatOwner,   \* the team that owns the chat now
  profOwner,   \* the profile's owner: "T1" or the org
  attached,    \* connectors attached to the profile now
  model,       \* the profile's agent and model now
  session,     \* the agent and model the chat's open session runs
  turn,        \* [Turns -> [st, owner, model, conns, savedUnder]]: the turn records
  resolved,    \* the owning team the submission read before it opened the agent, or None
  calls,       \* effect log
  reqs         \* effect log

vars == <<scenario, chatOwner, profOwner, attached, model, session, turn, resolved, calls, reqs>>

Usable(owner, team) == owner \in {team, Org}

TypeOK ==
  /\ chatOwner \in Teams /\ attached \subseteq Conns /\ model \in Models /\ session \in Models
  /\ Cardinality(calls) <= MaxCalls

Init ==
  /\ scenario \in Scenarios
  /\ chatOwner = "T1" /\ profOwner \in {"T1", Org}
  /\ attached = {} /\ model = "m1"
  /\ session \in IF scenario = "model" THEN Models ELSE {"m1"}
  /\ turn = [t \in Turns |-> [st |-> "none", owner |-> None, model |-> None, conns |-> {},
                               savedUnder |-> None]]
  /\ resolved = None
  /\ calls = {} /\ reqs = {}

Live == {t \in Turns : turn[t].st = "live"}

\* Scenarios. "connectors": attach, detach, transfer and connector calls;
\* the model never changes. "model": model edits and model requests; no
\* connector is attached. Each invariant reads only its scenario's log, so
\* the split loses no violation.
Conn == scenario = "connectors"
Mod == scenario = "model"

\* After the last effect nothing an invariant reads can change, so every
\* other step is cut.
Open == IF Conn THEN Cardinality(calls) < MaxCalls ELSE reqs = {}

Attach(c) ==
  /\ Conn /\ Open
  /\ c \notin attached
  /\ AttachTeamOrOrgOnly => Usable(ConnOwner(c), profOwner)
  /\ attached' = attached \cup {c}
  /\ UNCHANGED <<chatOwner, profOwner, model, session, turn, calls, reqs, resolved>>

Detach(c) ==
  /\ Conn /\ Open
  /\ c \in attached
  /\ attached' = attached \ {c}
  /\ UNCHANGED <<chatOwner, profOwner, model, session, turn, calls, reqs, resolved>>

SetModel(m) ==
  /\ Mod /\ Open
  /\ m # model /\ model' = m
  /\ UNCHANGED <<chatOwner, profOwner, attached, session, turn, calls, reqs, resolved>>

Transfer(t2) ==
  /\ Conn /\ Open
  /\ t2 # chatOwner
  /\ TransferChecksProfile => Usable(profOwner, t2)
  /\ chatOwner' = t2
  /\ UNCHANGED <<profOwner, attached, model, session, turn, calls, reqs, resolved>>

\* The leader starts a turn and writes its record: owning team, model, and
\* the connectors attached now (the snapshot the agent's server list is
\* built from).
\* A submission reads the chat's owning team before it opens the agent; an
\* owner move may land between that read and the save.
Resolve ==
  /\ Conn /\ Open
  /\ resolved = None /\ Live = {} /\ \E t \in Turns : turn[t].st = "none"
  /\ resolved' = chatOwner
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, session, turn, calls, reqs>>

Facts == IF OwnersHeldToSave \/ resolved = None THEN chatOwner ELSE resolved

StartTurn(t) ==
  /\ Open
  /\ turn[t].st = "none" /\ Live = {} /\ (t = 1 \/ turn[1].st # "none")
  /\ Conn => resolved # None
  /\ StartChecksProfile => Usable(profOwner, Facts)
  /\ turn' = [turn EXCEPT ![t] = [st |-> "live", owner |-> Facts,
                                    model |-> IF FactsFromSession THEN session ELSE model,
                                    conns |-> IF TeamStandInsOnly THEN attached
                                              ELSE attached \cup {"cA"},
                                    savedUnder |-> chatOwner]]
  /\ resolved' = None
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, session, calls, reqs>>

EndTurn(t) ==
  /\ Open
  /\ turn[t].st = "live"
  /\ turn' = [turn EXCEPT ![t].st = "ended"]
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, session, calls, reqs, resolved>>

\* Before a person's turn is admitted, the leader moves the chat's session to
\* the profile's agent and model (switchAgent, or setModel on the same
\* agent), under the chat's lock and only while no turn runs. It may not
\* happen (a turn runs, a scheduled send holds the lock), so a turn can start
\* on the session's earlier agent and model, which its record then names.
Align ==
  /\ Mod /\ Open
  /\ session # model
  /\ AlignOnlyIdle => Live = {}
  /\ session' = model
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, turn, calls, reqs, resolved>>

\* A person asks for another agent or model in the team chat.
PersonSets(m) ==
  /\ Mod /\ Open
  /\ ~PeopleKeepOffSession
  /\ m # session /\ session' = m
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, turn, calls, reqs, resolved>>

\* The agent sends a model request; it runs on its session, or, with the
\* control, on the profile read per request.
Request(t) ==
  /\ Mod
  /\ t \in Live /\ Cardinality(reqs) < 1
  /\ reqs' = reqs \cup {[t |-> t, used |-> IF ModelFixedAtStart THEN session ELSE model,
                         fixed |-> turn[t].model]}
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, session, turn, calls, resolved>>

CallSet(t) == IF ResolveAtCall THEN attached ELSE turn[t].conns

\* The agent asks for connector c in turn t (from the server list it was
\* opened with); the leader sends the call when c is in the set it resolves.
\* The leader checks nothing else: who owns c was settled when c was
\* attached and when the profile was bound to this chat's team. A personal
\* server's session asks no profile; it only re-reads that the chat is still
\* a person's, which a team chat never is.
Call(t, c) ==
  /\ Conn
  /\ t \in Live /\ c \in turn[t].conns /\ Cardinality(calls) < MaxCalls
  /\ c \in CallSet(t) \/ (ConnOwner(c) = "person:a" /\ ~PersonalRechecksChat)
  /\ calls' = calls \cup {[t |-> t, c |-> c, owner |-> ConnOwner(c),
                           turnOwner |-> turn[t].owner, attachedNow |-> c \in attached]}
  /\ UNCHANGED <<chatOwner, profOwner, attached, model, session, turn, reqs, resolved>>

NextStep ==
  \/ \E c \in Conns : Attach(c) \/ Detach(c)
  \/ \E m \in Models : SetModel(m) \/ PersonSets(m)
  \/ Align
  \/ Resolve
  \/ \E t2 \in Teams : Transfer(t2)
  \/ \E t \in Turns : StartTurn(t) \/ EndTurn(t) \/ Request(t)
  \/ \E t \in Turns, c \in Conns : Call(t, c)

Next == NextStep /\ UNCHANGED scenario
Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect logs ----

\* A person's own sign-in never reaches a connector from a team chat.
NoPersonCredential == \A x \in calls : x.owner \in Teams \cup {Org}

\* Every call uses a connector owned by the team that owned the chat when
\* its turn started, or by the org.
CallOwnedByTurnTeamOrOrg == \A x \in calls : Usable(x.owner, x.turnOwner)

\* Every call used a connector attached at that moment: a detach stops the
\* next call, even in a running turn.
AttachedAtCall == \A x \in calls : x.attachedNow

\* A turn's model requests use the model fixed in its record: the session
\* runs the profile's model when the turn starts, and nothing moves it
\* while the turn runs.
ModelFixedPerTurn == \A r \in reqs : r.used = r.fixed

\* A turn's record names the team that owned the chat when the record was
\* saved: an owner move between the submission's first read and its save
\* never leaves the turn attributed to, and paid by, the team it left.
FactsNameOwnerAtSave == \A t \in Turns : turn[t].st # "none" => turn[t].owner = turn[t].savedUnder

\* Witnesses.
NoOrgConnectorCall == \A x \in calls : x.owner # Org
NoCallAfterTransfer == \A x \in calls : x.turnOwner = "T1"
NoDetachInTurn == \A t \in Turns : turn[t].st = "live" => turn[t].conns \subseteq attached

Witness == TRUE
ControlScope == TRUE
=============================================================================
