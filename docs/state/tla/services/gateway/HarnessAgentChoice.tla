---- MODULE HarnessAgentChoice ----
EXTENDS Naturals, FiniteSets

CONSTANTS Named, Default

None == "none"
Agents == {"kiro", "other"}
Offerable == Named \cup {Default}

VARIABLES offered, draftAgent, draftPick, created, recordAgent, recordPick,
          session, current, reported, pending, seen, applied

vars == <<offered, draftAgent, draftPick, created, recordAgent, recordPick,
          session, current, reported, pending, seen, applied>>

SessionStates == {"closed", "opening", "configuring", "ready", "refused", "failed"}

TypeOK ==
    /\ offered \subseteq Offerable
    /\ Default \in offered
    /\ draftAgent \in Agents
    /\ draftPick \in Offerable \cup {None}
    /\ created \in BOOLEAN
    /\ recordAgent \in Agents \cup {None}
    /\ recordPick \in Offerable \cup {None}
    /\ session \in SessionStates
    /\ current \in Offerable \cup {None}
    /\ reported \subseteq Offerable
    /\ pending \in Offerable \cup {None}
    /\ seen \in Offerable \cup {None}
    /\ applied \in BOOLEAN

Init ==
    /\ offered = Offerable
    /\ draftAgent = "other"
    /\ draftPick = None
    /\ created = FALSE
    /\ recordAgent = None
    /\ recordPick = None
    /\ session = "closed"
    /\ current = None
    /\ reported = {}
    /\ pending = None
    /\ seen = None
    /\ applied = FALSE

ChooseAgent(a) ==
    /\ ~created
    /\ draftAgent' = a
    /\ draftPick' = IF a = "kiro" THEN draftPick ELSE None
    /\ UNCHANGED <<offered, created, recordAgent, recordPick, session, current, reported, pending, seen, applied>>

PickHarnessAgent(h) ==
    /\ ~created
    /\ draftAgent = "kiro"
    /\ h \in offered
    /\ draftPick' = h
    /\ UNCHANGED <<offered, draftAgent, created, recordAgent, recordPick, session, current, reported, pending, seen, applied>>

Refresh(o) ==
    /\ ~created
    /\ Default \in o
    /\ offered' = o
    /\ draftPick' = IF draftPick \in o THEN draftPick ELSE None
    /\ UNCHANGED <<draftAgent, created, recordAgent, recordPick, session, current, reported, pending, seen, applied>>

CreateAccepts(agent, pick) ==
    IF agent = "kiro" THEN pick = None \/ pick \in offered ELSE pick = None

Create ==
    /\ ~created
    /\ CreateAccepts(draftAgent, draftPick)
    /\ created' = TRUE
    /\ recordAgent' = draftAgent
    /\ recordPick' = IF draftAgent = "kiro"
                        THEN IF draftPick = None THEN Default ELSE draftPick
                        ELSE None
    /\ draftPick' = None
    /\ offered' = Offerable
    /\ UNCHANGED <<draftAgent, session, current, reported, pending, seen, applied>>

Open ==
    /\ created
    /\ session \in {"closed", "refused", "failed"}
    /\ pending = None
    /\ session' = "opening"
    /\ current' = None
    /\ reported' = {}
    /\ seen' = None
    /\ applied' = FALSE
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

SessionNew ==
    \E avail \in SUBSET Offerable :
    \E start \in avail :
        /\ session = "opening"
        /\ reported' = avail
        /\ current' = start
        /\ IF recordAgent # "kiro"
              THEN session' = "ready"
              ELSE IF recordPick \in avail
                      THEN session' = "configuring"
                      ELSE session' = "refused"
        /\ seen' = None
        /\ applied' = FALSE
        /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

Target == IF session = "configuring" THEN recordPick ELSE pending

Selecting == session = "configuring" \/ (session = "ready" /\ pending # None)

KiroApplies ==
    /\ recordAgent = "kiro"
    /\ Selecting
    /\ ~applied
    /\ current' = Target
    /\ applied' = TRUE
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, session, reported, pending, seen>>

HeardSince(target) == seen \in {None, target}

SetModeAcknowledged ==
    /\ session = "configuring"
    /\ applied
    /\ IF HeardSince(recordPick)
          THEN /\ session' = "ready"
               /\ UNCHANGED current
          ELSE /\ session' = "failed"
               /\ current' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported, pending, seen, applied>>

KiroMoves(m) ==
    /\ recordAgent = "kiro"
    /\ session \in {"configuring", "ready"}
    /\ m \in reported
    /\ IF Selecting
          THEN /\ current' = m
               /\ seen' = m
               /\ UNCHANGED session
          ELSE IF m = recordPick
                  THEN /\ current' = m
                       /\ UNCHANGED <<session, seen>>
                  ELSE /\ session' = "failed"
                       /\ current' = None
                       /\ UNCHANGED seen
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported, pending, applied>>

RequestChange(h) ==
    /\ recordAgent = "kiro"
    /\ session = "ready"
    /\ pending = None
    /\ h \in reported \ {recordPick}
    /\ pending' = h
    /\ seen' = None
    /\ applied' = FALSE
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, session, current, reported>>

ChangeAcknowledged ==
    /\ session = "ready"
    /\ pending # None
    /\ applied
    /\ IF HeardSince(pending)
          THEN /\ recordPick' = pending
               /\ UNCHANGED <<session, current>>
          ELSE /\ session' = "failed"
               /\ current' = None
               /\ UNCHANGED recordPick
    /\ pending' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, reported, seen, applied>>

ChangeUncertain ==
    /\ session = "ready"
    /\ pending # None
    /\ session' = "failed"
    /\ current' = None
    /\ pending' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported, seen, applied>>

Park ==
    /\ session \in {"ready", "configuring", "opening"}
    /\ pending = None
    /\ session' = "closed"
    /\ current' = None
    /\ reported' = {}
    /\ seen' = None
    /\ applied' = FALSE
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

Next ==
    \/ \E a \in Agents : ChooseAgent(a)
    \/ \E h \in Offerable : PickHarnessAgent(h)
    \/ \E o \in SUBSET Offerable : Refresh(o)
    \/ Create
    \/ Open
    \/ SessionNew
    \/ KiroApplies
    \/ SetModeAcknowledged
    \/ \E m \in Offerable : KiroMoves(m)
    \/ \E h \in Offerable : RequestChange(h)
    \/ ChangeAcknowledged
    \/ ChangeUncertain
    \/ Park

Spec == Init /\ [][Next]_vars

KiroOnly == recordAgent # "kiro" => recordPick = None

KiroAlwaysNamed == recordAgent = "kiro" => recordPick \in Offerable

DraftOffered == draftPick = None \/ (draftAgent = "kiro" /\ draftPick \in offered)

NeverRunsUnchosen ==
    (session = "ready" /\ recordAgent = "kiro" /\ pending = None) => current = recordPick

RecordFollowsKiro ==
    (session = "ready" /\ recordAgent = "kiro" /\ current \notin {recordPick, pending})
        => (pending # None /\ seen = current)

RefusedIsNotSubstituted ==
    session = "refused" => recordPick \notin reported

AgentFixedForLife ==
    [][created => recordAgent' = recordAgent]_vars

PickMovesOnlyOnAcknowledgement ==
    [][(created /\ recordPick' # recordPick) => (pending # None /\ recordPick' = pending)]_vars
====
