------------------------------ MODULE AgentView ------------------------------
EXTENDS Naturals, FiniteSets

CONSTANTS Requests, Sending, MaxRevision

VARIABLES
  revision,
  writtenAt,
  status,
  answeredBy,
  answers,
  everEnded,
  sent,
  receipt,
  admittedAt,
  pressedOn,
  turn,
  chat,
  gateway

vars == <<revision, writtenAt, status, answeredBy, answers, everEnded, sent, receipt,
          admittedAt, pressedOn, turn, chat, gateway>>

None == "none"

Init ==
  /\ revision = 1
  /\ writtenAt = 1
  /\ status = "open"
  /\ answeredBy = None
  /\ answers = [r \in Requests |-> 0]
  /\ everEnded = FALSE
  /\ sent = [r \in Requests |-> 0]
  /\ receipt = [r \in Requests |-> None]
  /\ admittedAt = [r \in Requests |-> 0]
  /\ pressedOn = [r \in Requests |-> None]
  /\ turn = [r \in Requests |-> None]
  /\ chat = "live"
  /\ gateway = "up"

PersonPresses(r) ==
  /\ sent[r] = 0
  /\ \E seen \in 1..revision : sent' = [sent EXCEPT ![r] = seen]
  /\ UNCHANGED <<revision, status, answeredBy, answers, everEnded, receipt, admittedAt,
                 pressedOn, turn, chat, gateway>>
  /\ UNCHANGED writtenAt

Admit(r) ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ sent[r] > 0
  /\ receipt[r] = None
  /\ status = "open"
  /\ sent[r] = revision
  /\ answers' = [answers EXCEPT ![r] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ receipt' = [receipt EXCEPT ![r] = "accepted"]
  /\ admittedAt' = [admittedAt EXCEPT ![r] = revision]
  /\ pressedOn' = [pressedOn EXCEPT ![r] = status]
  /\ status' = "answered"
  /\ answeredBy' = r
  /\ turn' = [turn EXCEPT ![r] = "owed"]
  /\ UNCHANGED <<revision, everEnded, sent, chat, gateway>>
  /\ UNCHANGED writtenAt

Refuse(r) ==
  /\ gateway = "up"
  /\ sent[r] > 0
  /\ receipt[r] = None
  /\ \/ chat = "deleted"
     \/ status # "open"
     \/ sent[r] # revision
  /\ answers' = [answers EXCEPT ![r] = IF @ < 2 THEN @ + 1 ELSE @]
  /\ receipt' = [receipt EXCEPT ![r] = "changed"]
  /\ UNCHANGED <<revision, status, answeredBy, everEnded, sent, admittedAt,
                 pressedOn, turn, chat, gateway>>
  /\ UNCHANGED writtenAt

QueueOwedTurn(r) ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ turn[r] = "owed"
  /\ turn' = [turn EXCEPT ![r] = "queued"]
  /\ UNCHANGED <<revision, status, answeredBy, answers, everEnded, sent, receipt,
                 admittedAt, pressedOn, chat, gateway>>
  /\ UNCHANGED writtenAt

AgentChanges ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ status # "ended"
  /\ revision < MaxRevision
  /\ revision' = revision + 1
  /\ writtenAt' = revision'
  /\ status' = "open"
  /\ answeredBy' = None
  /\ UNCHANGED <<answers, everEnded, sent, receipt, admittedAt, pressedOn, turn, chat,
                 gateway>>

AgentEnds ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ status # "ended"
  /\ revision < MaxRevision + Cardinality(Requests)
  /\ revision' = revision + 1
  /\ status' = "ended"
  /\ everEnded' = TRUE
  /\ answeredBy' = None
  /\ UNCHANGED <<answers, sent, receipt, admittedAt, pressedOn, turn, chat,
                 gateway>>
  /\ UNCHANGED writtenAt

TurnEnds(r) ==
  /\ gateway = "up"
  /\ turn[r] = "queued"
  /\ turn' = [turn EXCEPT ![r] = "over"]
  /\ IF answeredBy = r
       THEN /\ status' = IF r \in Sending THEN "sent" ELSE "open"
            /\ revision' = revision + 1
            /\ answeredBy' = None
       ELSE UNCHANGED <<status, revision, answeredBy>>
  /\ UNCHANGED <<answers, everEnded, sent, receipt, admittedAt, pressedOn, chat, gateway>>
  /\ UNCHANGED writtenAt

DeleteChat ==
  /\ gateway = "up"
  /\ chat = "live"
  /\ chat' = "deleted"
  /\ status' = "ended"
  /\ everEnded' = TRUE
  /\ answeredBy' = None
  /\ turn' = [r \in Requests |-> IF turn[r] = None THEN None ELSE "over"]
  /\ UNCHANGED <<revision, answers, sent, receipt, admittedAt, pressedOn,
                 gateway>>
  /\ UNCHANGED writtenAt

GatewayStops ==
  /\ gateway = "up"
  /\ gateway' = "down"
  /\ UNCHANGED <<revision, status, answeredBy, answers, everEnded, sent, receipt,
                 admittedAt, pressedOn, turn, chat>>
  /\ UNCHANGED writtenAt

GatewayStarts ==
  /\ gateway = "down"
  /\ gateway' = "up"
  /\ UNCHANGED <<revision, status, answeredBy, answers, everEnded, sent, receipt,
                 admittedAt, pressedOn, turn, chat>>
  /\ UNCHANGED writtenAt

Next ==
  \/ AgentChanges
  \/ AgentEnds
  \/ DeleteChat
  \/ GatewayStops
  \/ GatewayStarts
  \/ \E r \in Requests :
       \/ PersonPresses(r)
       \/ Admit(r)
       \/ Refuse(r)
       \/ QueueOwedTurn(r)
       \/ TurnEnds(r)

Fairness ==
  /\ WF_vars(GatewayStarts)
  /\ \A r \in Requests :
       /\ SF_vars(Admit(r) \/ Refuse(r))
       /\ SF_vars(QueueOwedTurn(r))
       /\ SF_vars(TurnEnds(r))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
  /\ writtenAt \in 1..revision
  /\ revision \in 1..(MaxRevision + 2 * Cardinality(Requests))
  /\ status \in {"open", "answered", "sent", "ended"}
  /\ answeredBy \in Requests \cup {None}
  /\ answers \in [Requests -> 0..2]
  /\ everEnded \in BOOLEAN
  /\ sent \in [Requests -> 0..revision]
  /\ receipt \in [Requests -> {None, "accepted", "changed"}]
  /\ admittedAt \in [Requests -> 0..revision]
  /\ pressedOn \in [Requests -> {None, "open", "answered", "ended"}]
  /\ turn \in [Requests -> {None, "owed", "queued", "over"}]
  /\ chat \in {"live", "deleted"}
  /\ gateway \in {"up", "down"}

OnlyWhatWasOnScreen ==
  \A r \in Requests :
    receipt[r] = "accepted" => admittedAt[r] = sent[r] /\ pressedOn[r] = "open"

OnePressPerRevision ==
  \A a, b \in Requests :
    receipt[a] = "accepted" /\ receipt[b] = "accepted" /\ a # b
      => admittedAt[a] # admittedAt[b]

TurnOnlyForAcceptedPress ==
  \A r \in Requests : (turn[r] # None) <=> (receipt[r] = "accepted")

AnsweredNamesItsLiveTurn ==
  status = "answered" =>
    /\ answeredBy \in Requests
    /\ turn[answeredBy] \in {"owed", "queued"}

NothingRunsInADeletedChat ==
  chat = "deleted" =>
    /\ status = "ended"
    /\ \A r \in Requests : turn[r] \in {None, "over"}

OneAnswerPerPress == \A r \in Requests : answers[r] <= 1

SentStaysClosed ==
  \A r \in Sending :
    status = "open" /\ receipt[r] = "accepted" => admittedAt[r] < writtenAt

EndedStaysEnded == everEnded => status = "ended"

OwedTurnCanStart ==
  \A r \in Requests :
    turn[r] = "owed" /\ gateway = "up" => ENABLED QueueOwedTurn(r)

AnsweredCanOpenAgain ==
  status = "answered" /\ gateway = "up" =>
    ENABLED (QueueOwedTurn(answeredBy) \/ TurnEnds(answeredBy))

EveryPressIsAnswered ==
  \A r \in Requests : sent[r] > 0 ~> receipt[r] # None

AcceptedPressIsNeverLost ==
  \A r \in Requests : turn[r] = "owed" ~> turn[r] \in {"queued", "over"}

AnsweredNeverSticks == status = "answered" ~> status # "answered"

=============================================================================
