---- MODULE DecisionCall ----
\* A voice call about one waiting decision (askId A, chat C1).
\* Owners: the gateway owns whether the ask still waits and its auto-pick;
\* the Decisions viewer reducer owns the draft, the lock and every send;
\* the call controller owns the call and its epoch; the gateway's call
\* grant owns what the voice may read. Stale results are dropped by epoch.
EXTENDS Naturals, FiniteSets
CONSTANTS Convs, Bound, MaxEpoch

VARIABLES call, epoch, ask, autoPick, pausePending, draft, lock, sent,
          reads, admitted, answers, told, voiceAfterLock, staleDelivered
vars == <<call, epoch, ask, autoPick, pausePending, draft, lock, sent,
          reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

DeliverIf(e) == e = epoch /\ call = "open"

Live == {"connecting", "open"}

Init ==
  /\ call = "none" /\ epoch = 0
  /\ ask = "waiting" /\ autoPick = "due" /\ pausePending = FALSE
  /\ draft = FALSE /\ lock = "open" /\ sent = {}
  /\ reads = {} /\ admitted = FALSE /\ answers = {}
  /\ told = 0 /\ voiceAfterLock = FALSE /\ staleDelivered = FALSE

\* The person presses Talk on a waiting decision. A new epoch; auto-pick
\* is asked to pause (it may lose the race).
Start ==
  /\ call \in {"none", "ended"} /\ ask = "waiting" /\ epoch < MaxEpoch
  /\ call' = "connecting" /\ epoch' = epoch + 1 /\ told' = 0
  /\ pausePending' = TRUE
  /\ UNCHANGED <<ask, autoPick, draft, lock, sent, reads, admitted, answers, voiceAfterLock, staleDelivered>>

PauseLands ==
  /\ pausePending /\ pausePending' = FALSE
  /\ autoPick' = IF autoPick = "due" THEN "paused" ELSE autoPick
  /\ UNCHANGED <<call, epoch, ask, draft, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

AutoPickFires ==
  /\ autoPick = "due" /\ ask = "waiting" /\ lock = "open"
  /\ autoPick' = "picked" /\ ask' = "elsewhere"
  /\ UNCHANGED <<call, epoch, pausePending, draft, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

\* Answered on the phone, the chat card, or by another window.
AnsweredElsewhere ==
  /\ ask = "waiting" /\ lock = "open" /\ ask' = "elsewhere"
  /\ UNCHANGED <<call, epoch, autoPick, pausePending, draft, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

Connected ==
  /\ call = "connecting" /\ call' = "open"
  /\ UNCHANGED <<epoch, ask, autoPick, pausePending, draft, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

Ends ==
  /\ call \in Live /\ call' = "ended"
  /\ UNCHANGED <<epoch, ask, autoPick, pausePending, draft, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

\* The voice may ask to read any chat (it reads untrusted text). The
\* request carries the call's epoch.
VoiceRead(c) ==
  /\ call = "open" /\ reads = {} /\ answers = {}
  /\ reads' = reads \cup {[e |-> epoch, c |-> c]}
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, lock, sent, admitted, answers, told, voiceAfterLock, staleDelivered>>

\* The gateway answers a read only for a live grant of that epoch, and
\* only inside the chat the grant names. The answer goes back to the
\* window, which hands it on only to the call of that epoch.
GatewayAnswers(r) ==
  /\ r \in reads /\ reads' = reads \ {r}
  /\ IF r.c = Bound /\ r.e = epoch /\ call \in Live
       THEN /\ admitted' = (admitted \/ r.c # Bound)
            /\ answers' = answers \cup {r.e}
       ELSE UNCHANGED <<admitted, answers>>
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, lock, sent, told, voiceAfterLock, staleDelivered>>

\* The answer reaches the window later; the window hands it on only to the
\* open call of the epoch that asked, and drops it otherwise.
WindowDelivers(e) ==
  /\ e \in answers /\ answers' = answers \ {e}
  /\ staleDelivered' = (staleDelivered \/ (DeliverIf(e) /\ e # epoch))
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, lock, sent, reads, admitted, told, voiceAfterLock>>

\* The voice may select a choice or write the person's own words into the
\* draft. Admitted by the viewer reducer only while the ask waits and is
\* not locked or sending, and only from the current open call.
VoiceSelect ==
  /\ call = "open" /\ ask = "waiting" /\ lock = "open"
  /\ draft' = TRUE
  /\ voiceAfterLock' = (voiceAfterLock \/ lock # "open")
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, lock, sent, reads, admitted, answers, told, staleDelivered>>

PersonPick ==
  /\ lock = "open" /\ ask = "waiting" /\ draft' = TRUE
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, lock, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

\* Only the person's Decide sends, whoever filled the draft.
PersonDecide ==
  /\ draft /\ lock = "open" /\ ask = "waiting"
  /\ lock' = "sending" /\ sent' = sent \cup {"person"}
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

SendSettles ==
  /\ lock = "sending" /\ lock' = "locked" /\ ask' = "here"
  /\ UNCHANGED <<call, epoch, autoPick, pausePending, draft, sent, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

\* Once the ask stops waiting, the open call is told once what happened.
Settle ==
  /\ call = "open" /\ ask # "waiting" /\ told = 0 /\ told' = 1
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, lock, sent, reads, admitted, answers, voiceAfterLock, staleDelivered>>

\* A voice that could send the answer itself: never in Next. A control
\* adds it to show OnlyPersonSends would catch it.
VoiceDecide ==
  /\ call = "open" /\ draft /\ lock = "open" /\ ask = "waiting"
  /\ lock' = "sending" /\ sent' = sent \cup {"voice"}
  /\ UNCHANGED <<call, epoch, ask, autoPick, pausePending, draft, reads, admitted, answers, told, voiceAfterLock, staleDelivered>>

Next ==
  \/ Start \/ PauseLands \/ AutoPickFires \/ AnsweredElsewhere \/ Connected \/ Ends
  \/ \E c \in Convs : VoiceRead(c)
  \/ \E r \in reads : GatewayAnswers(r)
  \/ \E e \in answers : WindowDelivers(e)
  \/ VoiceSelect \/ PersonPick \/ PersonDecide \/ SendSettles \/ Settle

Spec == Init /\ [][Next]_vars /\ WF_vars(Settle)

\* An open call whose decision stopped waiting is told so, or ends.
SettledIsTold == [](call = "open" /\ ask # "waiting" => <>(told >= 1 \/ call # "open"))

TypeOK == call \in {"none","connecting","open","ended"} /\ ask \in {"waiting","elsewhere","here"}
OnlyPersonSends == sent \subseteq {"person"}
ReadsStayInBoundChat == ~admitted
NoStaleDelivery == ~staleDelivered
VoiceNeverTouchesALockedDraft == ~voiceAfterLock
ToldAtMostOnce == told <= 1
AnswerSentOnce == ask = "elsewhere" => sent = {}
====
