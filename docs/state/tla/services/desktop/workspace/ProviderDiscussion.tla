---- MODULE ProviderDiscussion ----
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSeq, MaxComments, MaxSources

States == {"Closed", "Loading", "Shown", "Empty", "Unavailable", "Revoked"}
Kinds == {"ok", "revoked", "unavailable"}

VARIABLES source, access, comments, seq, sent, view
vars == <<source, access, comments, seq, sent, view>>

Closed == [state |-> "Closed", req |-> 0, from |-> 0, src |-> 0, count |-> 0, auth |-> TRUE]

Init ==
  /\ source = 1 /\ access = TRUE /\ comments = 0 /\ seq = 0
  /\ sent = {}
  /\ view = Closed

Ask(v) ==
  /\ seq < MaxSeq
  /\ seq' = seq + 1
  /\ view' = [state |-> "Loading", req |-> seq + 1, from |-> 0, src |-> source,
              count |-> 0, auth |-> TRUE]

Open ==
  /\ view.state = "Closed"
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent>>

Close ==
  /\ view.state # "Closed"
  /\ view' = Closed
  /\ UNCHANGED <<source, access, comments, seq, sent>>

Answer ==
  /\ view.state = "Loading"
  /\ sent = {}
  /\ \E kind \in Kinds:
       /\ kind = "ok" => access
       /\ kind = "revoked" => ~access
       /\ sent' = sent \cup {[req |-> view.req, src |-> source, kind |-> kind,
                              count |-> comments, auth |-> access]}
  /\ UNCHANGED <<source, access, comments, seq, view>>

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
    /\ UNCHANGED <<source, access, comments, seq>>

Withdraw ==
  /\ view.state \in {"Shown", "Empty"}
  /\ (~access \/ comments # view.count)
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent>>

Retry ==
  /\ view.state \in {"Unavailable", "Revoked"}
  /\ Ask(view)
  /\ UNCHANGED <<source, access, comments, sent>>

SwitchSource ==
  /\ source < MaxSources
  /\ source' = source + 1
  /\ view' = Closed
  /\ UNCHANGED <<access, comments, seq, sent>>

Revoke ==
  /\ access /\ access' = FALSE
  /\ UNCHANGED <<source, comments, seq, sent, view>>

Regrant ==
  /\ ~access /\ access' = TRUE
  /\ UNCHANGED <<source, comments, seq, sent, view>>

Comment ==
  /\ comments < MaxComments
  /\ comments' = comments + 1
  /\ UNCHANGED <<source, access, seq, sent, view>>

Next ==
  \/ Open \/ Close \/ Answer \/ Deliver \/ Withdraw \/ Retry
  \/ SwitchSource \/ Revoke \/ Regrant \/ Comment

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
====
