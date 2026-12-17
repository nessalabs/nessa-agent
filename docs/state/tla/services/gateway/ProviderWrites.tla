---- MODULE ProviderWrites ----
EXTENDS Naturals

CONSTANTS MaxRetries

VARIABLES receipt, sent, posted, reply, permitted, retries
vars == <<receipt, sent, posted, reply, permitted, retries>>

Init ==
  /\ receipt = "none"
  /\ sent = 0
  /\ posted = 0
  /\ reply = FALSE
  /\ permitted = TRUE
  /\ retries = 0

Intend ==
  /\ receipt = "none"
  /\ receipt' = "intended"
  /\ UNCHANGED <<sent, posted, reply, permitted, retries>>

Dispatch ==
  /\ receipt = "intended" /\ sent < 2
  /\ IF permitted
       THEN /\ receipt' = "dispatched"
            /\ sent' = sent + 1
       ELSE /\ receipt' = "denied"
            /\ UNCHANGED sent
  /\ UNCHANGED <<posted, reply, permitted, retries>>

Land ==
  /\ sent > 0
  /\ posted' = posted + 1
  /\ sent' = sent - 1
  /\ reply' = (receipt = "dispatched")
  /\ UNCHANGED <<receipt, permitted, retries>>

Lose ==
  /\ sent > 0
  /\ sent' = sent - 1
  /\ UNCHANGED <<receipt, posted, reply, permitted, retries>>

Answer ==
  /\ reply /\ receipt = "dispatched"
  /\ receipt' = "applied"
  /\ reply' = FALSE
  /\ UNCHANGED <<sent, posted, permitted, retries>>

TimeOut ==
  /\ receipt = "dispatched" /\ ~reply /\ retries < MaxRetries
  /\ receipt' = "unknown"
  /\ retries' = retries + 1
  /\ UNCHANGED <<sent, posted, reply, permitted>>

Restart ==
  /\ retries < MaxRetries
  /\ retries' = retries + 1
  /\ receipt' = IF receipt = "dispatched" THEN "unknown" ELSE receipt
  /\ reply' = FALSE
  /\ UNCHANGED <<sent, posted, permitted>>

Revoke ==
  /\ permitted /\ permitted' = FALSE
  /\ UNCHANGED <<receipt, sent, posted, reply, retries>>

Next == Intend \/ Dispatch \/ Land \/ Lose \/ Answer \/ TimeOut \/ Restart \/ Revoke

Spec == Init /\ [][Next]_vars

CommentPostedAtMostOnce == posted + sent <= 1

AppliedIsTrue == receipt = "applied" => posted = 1

DeniedSentNothing == receipt = "denied" => posted = 0 /\ sent = 0

====
