---- MODULE ProviderDiscussion ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSeq, MaxComments, MaxSources

States == {"Closed", "Loading", "Shown", "Empty", "Unavailable", "Revoked"}
Kinds == {"ok", "revoked", "unavailable"}

VARIABLES source, access, comments, seq, sent, view, hidden
vars == <<source, access, comments, seq, sent, view, hidden>>

Closed == [state |-> "Closed", req |-> 0, from |-> 0, src |-> 0, count |-> 0, auth |-> TRUE]

Init ==
  /\ source = 1 /\ access = TRUE /\ comments = 0 /\ seq = 0
  /\ sent = {}
  /\ view = Closed
  /\ hidden = FALSE

Ask(v) ==
  /\ seq < MaxSeq
  /\ seq' = seq + 1
  /\ view' = [state |-> "Loading", req |-> seq + 1, from |-> 0, src |-> source,
              count |-> 0, auth |-> TRUE]

Open ==
  /\ ~hidden
  /\ view.state = "Closed"
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent, hidden>>

Close ==
  /\ view.state # "Closed"
  /\ view' = Closed
  /\ UNCHANGED <<source, access, comments, seq, sent, hidden>>

Answer ==
  /\ ~hidden
  /\ view.state = "Loading"
  /\ sent = {}
  /\ \E kind \in Kinds:
       /\ kind = "ok" => access
       /\ kind = "revoked" => ~access
       /\ sent' = sent \cup {[req |-> view.req, src |-> source, kind |-> kind,
                              count |-> IF kind = "ok" THEN comments ELSE 0,
                              auth |-> kind # "ok" \/ access]}
  /\ UNCHANGED <<source, access, comments, seq, view, hidden>>

Current(m) == m.req = view.req /\ m.src = source /\ view.state = "Loading"

Deliver ==
  \E m \in sent:
    /\ sent' = sent \ {m}
    /\ view' = IF Current(m)
                 THEN [view EXCEPT
                         !.state = CASE m.kind = "ok" /\ m.count = 0 -> "Empty"
                                     [] m.kind = "ok" -> "Shown"
                                     [] m.kind = "revoked" -> "Revoked"
                                     [] OTHER -> "Unavailable",
                         !.count = IF m.kind = "ok" THEN m.count ELSE 0,
                         !.from = m.req,
                         !.auth = m.auth]
                 ELSE view
    /\ UNCHANGED <<source, access, comments, seq, hidden>>

Withdraw ==
  /\ ~hidden
  /\ view.state \in {"Shown", "Empty"}
  /\ (~access \/ comments # view.count)
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent, hidden>>

Retry ==
  /\ ~hidden
  /\ view.state = "Unavailable"
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent, hidden>>

Hide ==
  /\ ~hidden /\ hidden' = TRUE
  /\ IF view.state \in {"Loading", "Shown", "Empty"} THEN Ask(view) ELSE UNCHANGED <<seq, view>>
  /\ UNCHANGED <<source, access, comments, sent>>

Show ==
  /\ hidden /\ hidden' = FALSE
  /\ IF view.state = "Loading" THEN Ask(view) ELSE UNCHANGED <<seq, view>>
  /\ UNCHANGED <<source, access, comments, sent>>

SwitchSource ==
  /\ source < MaxSources
  /\ source' = source + 1
  /\ view' = Closed
  /\ UNCHANGED <<access, comments, seq, sent, hidden>>

Revoke ==
  /\ access /\ access' = FALSE
  /\ UNCHANGED <<source, comments, seq, sent, view, hidden>>

Regrant ==
  /\ ~access /\ access' = TRUE
  /\ UNCHANGED <<source, comments, seq, sent, view, hidden>>

Comment ==
  /\ comments < MaxComments
  /\ comments' = comments + 1
  /\ UNCHANGED <<source, access, seq, sent, view, hidden>>

Next ==
  \/ Open \/ Close \/ Answer \/ Deliver \/ Withdraw \/ Retry
  \/ Hide \/ Show \/ SwitchSource \/ Revoke \/ Regrant \/ Comment

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ view.state \in States
  /\ view.count \in 0..MaxComments
  /\ seq \in 0..MaxSeq

ContentOnlyWhenShown == view.count > 0 => view.state = "Shown"

ShownIsCurrentSource == view.state \in {"Shown", "Empty"} => view.src = source

ShownWasAuthorized == view.state \in {"Shown", "Empty"} => view.auth

LatestRequestOnly == view.state # "Closed" => view.req = seq

EmptyIsDistinct == view.state = "Empty" => view.count = 0

ShownHasComments == view.state = "Shown" => view.count > 0

AnswerMatchesRequest ==
  view.state \in {"Shown", "Empty", "Unavailable", "Revoked"} => view.from = view.req

ClosedHoldsNothing == view.state = "Closed" => view.count = 0

HiddenHoldsNothing == hidden => view.state \notin {"Shown", "Empty"}
====
