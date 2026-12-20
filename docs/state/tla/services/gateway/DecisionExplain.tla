--------------------------- MODULE DecisionExplain ---------------------------
EXTENDS Naturals

CONSTANTS People, Reasons, ExplainWindow, MaxTime

VARIABLES
  state,
  boundBy,
  settledBy,
  settledAt,
  reason,
  reasonBy,
  reasonAt,
  lastAccepted,
  now

vars == <<state, boundBy, settledBy, settledAt, reason, reasonBy, reasonAt, lastAccepted, now>>

None == "none"

Init ==
  /\ state = "waiting"
  /\ boundBy = None
  /\ settledBy = None
  /\ settledAt = 0
  /\ reason = None
  /\ reasonBy = None
  /\ reasonAt = 0
  /\ lastAccepted = None
  /\ now = 0

Bind(p) ==
  /\ state = "waiting"
  /\ p \in People
  /\ state' = "pending"
  /\ boundBy' = p
  /\ UNCHANGED <<settledBy, settledAt, reason, reasonBy, reasonAt, lastAccepted, now>>

TakeBack ==
  /\ state = "pending"
  /\ state' = "waiting"
  /\ boundBy' = None
  /\ UNCHANGED <<settledBy, settledAt, reason, reasonBy, reasonAt, lastAccepted, now>>

Confirm ==
  /\ state = "pending"
  /\ state' = "confirmed"
  /\ settledBy' = boundBy
  /\ settledAt' = now
  /\ boundBy' = None
  /\ UNCHANGED <<reason, reasonBy, reasonAt, lastAccepted, now>>

Explain(p, r) ==
  /\ p \in People
  /\ r \in Reasons
  /\ state = "confirmed"
  /\ p = settledBy
  /\ now >= settledAt
  /\ now - settledAt <= ExplainWindow
  /\ reason' = r
  /\ reasonBy' = p
  /\ reasonAt' = now
  /\ lastAccepted' = r
  /\ UNCHANGED <<state, boundBy, settledBy, settledAt, now>>

Tick ==
  /\ now < MaxTime
  /\ now' = now + 1
  /\ UNCHANGED <<state, boundBy, settledBy, settledAt, reason, reasonBy, reasonAt, lastAccepted>>

Next ==
  \/ \E p \in People : Bind(p)
  \/ TakeBack
  \/ Confirm
  \/ \E p \in People, r \in Reasons : Explain(p, r)
  \/ Tick

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ state \in {"waiting", "pending", "confirmed"}
  /\ boundBy \in People \cup {None}
  /\ settledBy \in People \cup {None}
  /\ settledAt \in 0..MaxTime
  /\ reason \in Reasons \cup {None}
  /\ reasonBy \in People \cup {None}
  /\ reasonAt \in 0..MaxTime
  /\ lastAccepted \in Reasons \cup {None}
  /\ now \in 0..MaxTime

OnlySettlerExplains ==
  reason /= None => reasonBy = settledBy

OnlyWithinExplainWindow ==
  reason /= None => reasonAt >= settledAt /\ reasonAt - settledAt <= ExplainWindow

NeverExplainUnsettledOrTakenBack ==
  reason /= None => state = "confirmed"

LatestExplainWins ==
  lastAccepted /= None => reason = lastAccepted

=============================================================================
