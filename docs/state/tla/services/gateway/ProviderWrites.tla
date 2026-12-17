---- MODULE ProviderWrites ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxRetries, MaxToggles

VARIABLES receipt, sent, posted, reply, permitted, retries,
          desired, believed, actual, flight, known, toggles
vars == <<receipt, sent, posted, reply, permitted, retries,
          desired, believed, actual, flight, known, toggles>>

Reaction == <<desired, believed, actual, flight, known, toggles>>
CommentSide == <<receipt, sent, posted, reply, retries>>

Init ==
  /\ receipt = "none"
  /\ sent = 0
  /\ posted = 0
  /\ reply = FALSE
  /\ permitted = TRUE
  /\ retries = 0
  /\ desired = FALSE
  /\ believed = FALSE
  /\ actual = FALSE
  /\ flight = {}
  /\ known = TRUE
  /\ toggles = 0

Intend ==
  /\ receipt = "none"
  /\ receipt' = "intended"
  /\ UNCHANGED <<sent, posted, reply, permitted, retries>>
  /\ UNCHANGED Reaction

Dispatch ==
  /\ receipt = "intended" /\ sent < 2
  /\ IF permitted
       THEN /\ receipt' = "dispatched"
            /\ sent' = sent + 1
       ELSE /\ receipt' = "denied"
            /\ UNCHANGED sent
  /\ UNCHANGED <<posted, reply, permitted, retries>>
  /\ UNCHANGED Reaction

Land ==
  /\ sent > 0
  /\ posted' = posted + 1
  /\ sent' = sent - 1
  /\ reply' = (receipt = "dispatched")
  /\ UNCHANGED <<receipt, permitted, retries>>
  /\ UNCHANGED Reaction

Lose ==
  /\ sent > 0
  /\ sent' = sent - 1
  /\ UNCHANGED <<receipt, posted, reply, permitted, retries>>
  /\ UNCHANGED Reaction

Answer ==
  /\ reply /\ receipt = "dispatched"
  /\ receipt' = "applied"
  /\ reply' = FALSE
  /\ UNCHANGED <<sent, posted, permitted, retries>>
  /\ UNCHANGED Reaction

TimeOut ==
  /\ receipt = "dispatched" /\ ~reply /\ retries < MaxRetries
  /\ receipt' = "unknown"
  /\ retries' = retries + 1
  /\ UNCHANGED <<sent, posted, reply, permitted>>
  /\ UNCHANGED Reaction

Toggle ==
  /\ toggles < MaxToggles
  /\ desired' = ~desired
  /\ toggles' = toggles + 1
  /\ UNCHANGED <<believed, actual, flight, known>>
  /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Send ==
  /\ permitted /\ known /\ flight = {}
  /\ desired # believed
  /\ flight' = flight \cup {[on |-> desired, landed |-> FALSE]}
  /\ UNCHANGED <<desired, believed, actual, known, toggles>>
  /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Apply ==
  \E m \in flight:
    /\ ~m.landed
    /\ actual' = m.on
    /\ flight' = (flight \ {m}) \cup {[m EXCEPT !.landed = TRUE]}
    /\ UNCHANGED <<desired, believed, known, toggles>>
    /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Reply ==
  \E m \in flight:
    /\ m.landed
    /\ believed' = m.on
    /\ flight' = flight \ {m}
    /\ UNCHANGED <<desired, actual, known, toggles>>
    /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Vanish ==
  \E m \in flight:
    /\ flight' = flight \ {m}
    /\ known' = FALSE
    /\ UNCHANGED <<desired, believed, actual, toggles>>
    /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Restart ==
  /\ retries < MaxRetries
  /\ retries' = retries + 1
  /\ receipt' = IF receipt = "dispatched" THEN "unknown" ELSE receipt
  /\ reply' = FALSE
  /\ flight' = {}
  /\ known' = FALSE
  /\ UNCHANGED <<sent, posted, permitted, desired, believed, actual, toggles>>

Read ==
  /\ ~known /\ flight = {}
  /\ known' = TRUE
  /\ believed' = actual
  /\ UNCHANGED <<desired, actual, flight, toggles>>
  /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries>>

Revoke ==
  /\ permitted /\ permitted' = FALSE
  /\ UNCHANGED <<receipt, sent, posted, reply, retries>>
  /\ UNCHANGED Reaction

Next == Intend \/ Dispatch \/ Land \/ Lose \/ Answer \/ TimeOut
        \/ Toggle \/ Send \/ Apply \/ Reply \/ Vanish \/ Restart \/ Read \/ Revoke

Spec == Init /\ [][Next]_vars

CommentPostedAtMostOnce == posted + sent <= 1

AppliedIsTrue == receipt = "applied" => posted = 1

DeniedSentNothing == receipt = "denied" => posted = 0 /\ sent = 0

UnknownIsFinal == receipt = "unknown" => sent + posted <= 1

OneReactionWriteAtATime == Cardinality(flight) <= 1

KnownIsTrue == (known /\ flight = {}) => believed = actual

====
