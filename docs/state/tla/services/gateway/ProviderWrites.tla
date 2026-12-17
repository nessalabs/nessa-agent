---- MODULE ProviderWrites ----
EXTENDS Naturals, FiniteSets

CONSTANTS Ops, MaxRetries

Kinds == [o \in Ops |-> IF o = CHOOSE x \in Ops: TRUE THEN "comment" ELSE "reaction"]

VARIABLES receipt, sent, posted, reacted, reply, permitted, retries
vars == <<receipt, sent, posted, reacted, reply, permitted, retries>>

Init ==
  /\ receipt = [o \in Ops |-> "none"]
  /\ sent = [o \in Ops |-> 0]
  /\ posted = [o \in Ops |-> 0]
  /\ reacted = FALSE
  /\ reply = {}
  /\ permitted = TRUE
  /\ retries = 0

Intend(o) ==
  /\ receipt[o] = "none"
  /\ receipt' = [receipt EXCEPT ![o] = "intended"]
  /\ UNCHANGED <<sent, posted, reacted, reply, permitted, retries>>

Dispatch(o) ==
  /\ receipt[o] = "intended"
  /\ IF permitted
       THEN /\ receipt' = [receipt EXCEPT ![o] = "dispatched"]
            /\ sent' = [sent EXCEPT ![o] = @ + 1]
       ELSE /\ receipt' = [receipt EXCEPT ![o] = "denied"]
            /\ UNCHANGED sent
  /\ UNCHANGED <<posted, reacted, reply, permitted, retries>>

Land(o) ==
  /\ receipt[o] = "dispatched"
  /\ sent[o] > 0
  /\ IF Kinds[o] = "comment"
       THEN /\ posted' = [posted EXCEPT ![o] = @ + 1]
            /\ UNCHANGED reacted
       ELSE /\ reacted' = TRUE
            /\ UNCHANGED posted
  /\ sent' = [sent EXCEPT ![o] = @ - 1]
  /\ reply' = reply \cup {o}
  /\ UNCHANGED <<receipt, permitted, retries>>

Drop(o) ==
  /\ sent[o] > 0
  /\ sent' = [sent EXCEPT ![o] = @ - 1]
  /\ UNCHANGED <<receipt, posted, reacted, reply, permitted, retries>>

Answer(o) ==
  /\ o \in reply
  /\ receipt[o] = "dispatched"
  /\ receipt' = [receipt EXCEPT ![o] = "applied"]
  /\ reply' = reply \ {o}
  /\ UNCHANGED <<sent, posted, reacted, permitted, retries>>

TimeOut(o) ==
  /\ receipt[o] = "dispatched"
  /\ o \notin reply
  /\ receipt' = [receipt EXCEPT ![o] = IF Kinds[o] = "reaction" THEN "intended" ELSE "unknown"]
  /\ retries' = retries + 1
  /\ retries < MaxRetries
  /\ UNCHANGED <<sent, posted, reacted, reply, permitted>>

Restart ==
  /\ receipt' = [o \in Ops |->
                   IF receipt[o] = "dispatched"
                     THEN IF Kinds[o] = "reaction" THEN "intended" ELSE "unknown"
                     ELSE receipt[o]]
  /\ reply' = {}
  /\ receipt' # receipt
  /\ retries < MaxRetries
  /\ retries' = retries + 1
  /\ UNCHANGED <<sent, posted, reacted, permitted>>

Revoke ==
  /\ permitted /\ permitted' = FALSE
  /\ UNCHANGED <<receipt, sent, posted, reacted, reply, retries>>

Next ==
  \/ \E o \in Ops: Intend(o) \/ Dispatch(o) \/ Land(o) \/ Drop(o) \/ Answer(o) \/ TimeOut(o)
  \/ Restart \/ Revoke

Spec == Init /\ [][Next]_vars

CommentPostedAtMostOnce == \A o \in Ops: Kinds[o] = "comment" => posted[o] + sent[o] <= 1

AppliedIsTrue ==
  \A o \in Ops: receipt[o] = "applied" =>
    IF Kinds[o] = "comment" THEN posted[o] = 1 ELSE reacted

DeniedSentNothing ==
  \A o \in Ops: (receipt[o] = "denied" /\ Kinds[o] = "comment") => posted[o] = 0 /\ sent[o] = 0

UnknownIsFinal == \A o \in Ops: receipt[o] = "unknown" => Kinds[o] = "comment"
====
