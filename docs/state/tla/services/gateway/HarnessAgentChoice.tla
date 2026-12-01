---- MODULE HarnessAgentChoice ----
EXTENDS Naturals, FiniteSets

CONSTANTS Named, Default

None == "none"
Agents == {"kiro", "other"}
Offerable == Named \cup {Default}

VARIABLES offered, draftAgent, draftPick, created, recordAgent, recordPick,
          session, current, reported, pending

vars == <<offered, draftAgent, draftPick, created, recordAgent, recordPick,
          session, current, reported, pending>>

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

Init ==
    /\ offered \in {o \in SUBSET Offerable : Default \in o}
    /\ draftAgent = "other"
    /\ draftPick = None
    /\ created = FALSE
    /\ recordAgent = None
    /\ recordPick = None
    /\ session = "closed"
    /\ current = None
    /\ reported = {}
    /\ pending = None

ChooseAgent(a) ==
    /\ ~created
    /\ draftAgent' = a
    /\ draftPick' = IF a = "kiro" THEN draftPick ELSE None
    /\ UNCHANGED <<offered, created, recordAgent, recordPick, session, current, reported, pending>>

PickHarnessAgent(h) ==
    /\ ~created
    /\ draftAgent = "kiro"
    /\ h \in offered
    /\ draftPick' = h
    /\ UNCHANGED <<offered, draftAgent, created, recordAgent, recordPick, session, current, reported, pending>>

Refresh(o) ==
    /\ Default \in o
    /\ offered' = o
    /\ draftPick' = IF draftPick \in o THEN draftPick ELSE None
    /\ UNCHANGED <<draftAgent, created, recordAgent, recordPick, session, current, reported, pending>>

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
    /\ UNCHANGED <<offered, draftAgent, draftPick, session, current, reported, pending>>

Open ==
    /\ created
    /\ session \in {"closed", "refused", "failed"}
    /\ pending = None
    /\ session' = "opening"
    /\ current' = None
    /\ reported' = {}
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

SessionNew(avail, start) ==
    /\ session = "opening"
    /\ start \in avail
    /\ reported' = avail
    /\ current' = start
    /\ IF recordAgent # "kiro"
          THEN session' = "ready"
          ELSE IF recordPick \in avail
                  THEN session' = "configuring"
                  ELSE session' = "refused"
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

SetModeAcknowledged ==
    /\ session = "configuring"
    /\ current' = recordPick
    /\ session' = "ready"
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported, pending>>

ModeVerified(m) ==
    IF session = "ready" THEN m \in {recordPick, pending} ELSE m \in reported

ModeUpdate(m) ==
    /\ recordAgent = "kiro"
    /\ session \in {"configuring", "ready"}
    /\ m \in reported
    /\ IF ModeVerified(m)
          THEN /\ current' = m
               /\ UNCHANGED session
          ELSE /\ session' = "failed"
               /\ current' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported, pending>>

RequestChange(h) ==
    /\ recordAgent = "kiro"
    /\ session = "ready"
    /\ pending = None
    /\ h \in reported \ {recordPick}
    /\ pending' = h
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, session, current, reported>>

ChangeAcknowledged ==
    /\ session = "ready"
    /\ pending # None
    /\ recordPick' = pending
    /\ current' = pending
    /\ pending' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, session, reported>>

ChangeUncertain ==
    /\ session = "ready"
    /\ pending # None
    /\ session' = "failed"
    /\ current' = None
    /\ pending' = None
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, reported>>

Park ==
    /\ session \in {"ready", "configuring", "opening"}
    /\ pending = None
    /\ session' = "closed"
    /\ current' = None
    /\ reported' = {}
    /\ UNCHANGED <<offered, draftAgent, draftPick, created, recordAgent, recordPick, pending>>

Next ==
    \/ \E a \in Agents : ChooseAgent(a)
    \/ \E h \in Offerable : PickHarnessAgent(h)
    \/ \E o \in SUBSET Offerable : Refresh(o)
    \/ Create
    \/ Open
    \/ \E avail \in SUBSET Offerable, start \in Offerable : SessionNew(avail, start)
    \/ SetModeAcknowledged
    \/ \E m \in Offerable : ModeUpdate(m)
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
    (session = "ready" /\ recordAgent = "kiro") => current \in {recordPick, pending}

RefusedIsNotSubstituted ==
    session = "refused" => recordPick \notin reported

AgentFixedForLife ==
    [][created => recordAgent' = recordAgent]_vars

PickMovesOnlyOnAcknowledgement ==
    [][(created /\ recordPick' # recordPick) => (pending # None /\ recordPick' = pending)]_vars
====
