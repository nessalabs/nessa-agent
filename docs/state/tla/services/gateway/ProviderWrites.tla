---- MODULE ProviderWrites ----
EXTENDS Naturals

CONSTANTS MaxRetries

VARIABLES receipt, sent, posted, reply, permitted, retries, ledger, posting
vars == <<receipt, sent, posted, reply, permitted, retries, ledger, posting>>
Provider == <<ledger, posting>>

Init ==
  /\ receipt = "none"
  /\ sent = 0
  /\ posted = 0
  /\ reply = FALSE
  /\ permitted = TRUE
  /\ retries = 0
  /\ ledger = "none"
  /\ posting = FALSE

Intend ==
  /\ receipt = "none"
  /\ receipt' = "intended"
  /\ UNCHANGED <<sent, posted, reply, permitted, retries>>
  /\ UNCHANGED Provider

Dispatch ==
  /\ receipt = "intended" /\ sent < 2
  /\ IF permitted
       THEN /\ receipt' = "dispatched"
            /\ sent' = sent + 1
       ELSE /\ receipt' = "denied"
            /\ UNCHANGED sent
  /\ UNCHANGED <<posted, reply, permitted, retries>>
  /\ UNCHANGED Provider

\* The provider keeps its own record of each intent, written before it posts.
\* A call for an intent it has seen is answered from that record: the same
\* comment once posted, uncertain while the post's outcome is not known. A
\* repeated call never posts twice. A provider crash keeps the record and
\* loses the post in progress, which may or may not have reached upstream:
\* the model lets it be lost before posting.
Receive ==
  /\ sent > 0
  /\ sent' = sent - 1
  /\ IF ledger = "none"
       THEN /\ ledger' = "sending" /\ posting' = TRUE
            /\ UNCHANGED reply
       ELSE /\ reply' = (reply \/ (receipt = "dispatched" /\ ledger = "posted"))
            /\ UNCHANGED Provider
  /\ UNCHANGED <<receipt, posted, permitted, retries>>

\* posted < 2 only bounds the checker: a second post already breaks
\* CommentPostedAtMostOnce.
Post ==
  /\ posting /\ posted < 2
  /\ posted' = posted + 1
  /\ ledger' = "posted" /\ posting' = FALSE
  /\ reply' = (receipt = "dispatched")
  /\ UNCHANGED <<receipt, sent, permitted, retries>>

\* The same call arrives twice: a duplicated frame, or a resend nobody meant.
Duplicate ==
  /\ sent = 1
  /\ sent' = 2
  /\ UNCHANGED <<receipt, posted, reply, permitted, retries>>
  /\ UNCHANGED Provider

ProviderCrash ==
  /\ posting
  /\ posting' = FALSE
  /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries, ledger>>

\* The provider's data directory is reset, or the provider replaced: its
\* record of intents is gone. This is why the gateway's own rule, never
\* resend a comment, still matters.
Forget ==
  /\ sent = 0 /\ ~posting /\ ledger # "none"
  /\ ledger' = "none"
  /\ UNCHANGED <<receipt, sent, posted, reply, permitted, retries, posting>>

Lose ==
  /\ sent > 0
  /\ sent' = sent - 1
  /\ UNCHANGED <<receipt, posted, reply, permitted, retries>>
  /\ UNCHANGED Provider

Answer ==
  /\ reply /\ receipt = "dispatched"
  /\ receipt' = "applied"
  /\ reply' = FALSE
  /\ UNCHANGED <<sent, posted, permitted, retries>>
  /\ UNCHANGED Provider

TimeOut ==
  /\ receipt = "dispatched" /\ ~reply /\ retries < MaxRetries
  /\ receipt' = "unknown"
  /\ retries' = retries + 1
  /\ UNCHANGED <<sent, posted, reply, permitted>>
  /\ UNCHANGED Provider

Restart ==
  /\ retries < MaxRetries
  /\ retries' = retries + 1
  /\ receipt' = IF receipt = "dispatched" THEN "unknown" ELSE receipt
  /\ reply' = FALSE
  /\ UNCHANGED <<sent, posted, permitted>>
  /\ UNCHANGED Provider

Revoke ==
  /\ permitted /\ permitted' = FALSE
  /\ UNCHANGED <<receipt, sent, posted, reply, retries>>
  /\ UNCHANGED Provider

Next == Intend \/ Dispatch \/ Receive \/ Post \/ Duplicate \/ ProviderCrash \/ Forget \/ Lose \/ Answer \/ TimeOut \/ Restart \/ Revoke

Spec == Init /\ [][Next]_vars

CommentPostedAtMostOnce == posted <= 1

AppliedIsTrue == receipt = "applied" => posted = 1

DeniedSentNothing == receipt = "denied" => posted = 0 /\ sent = 0

====
