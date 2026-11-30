---- MODULE GithubSheet ----
\* The issue page's GitHub sheet. Each ask carries the next sequence
\* number, and only the answer to the newest is used. "shown" stands for
\* fresh and stale, and "failed" for unreachable and rate limited: the
\* sheet treats each pair alike apart from the words it shows. The gateway's held
\* read (IssueLinkedWork.tla) only moves forward, and each new read raises
\* issue.githubChanged; the sheet asks again for each, one ask at a time.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxSeq, MaxAt
Max(a, b) == IF a >= b THEN a ELSE b
Closed == [open |-> FALSE, phase |-> "idle", has |-> FALSE, at |-> 0,
           seq |-> 0, inflight |-> FALSE, again |-> FALSE]

VARIABLES srvHas, srvAt, asks, replies, notice, win, peak
vars == <<srvHas, srvAt, asks, replies, notice, win, peak>>

Init ==
  /\ srvHas = TRUE /\ srvAt = 0 /\ asks = {} /\ replies = {} /\ notice = FALSE
  /\ win = Closed /\ peak = 0

\* The gateway made a new read: it is newer than any before, and every
\* open sheet is told.
GatewayReads ==
  /\ srvAt < MaxAt
  /\ srvHas' = TRUE /\ srvAt' = srvAt + 1 /\ notice' = win.open
  /\ UNCHANGED <<asks, replies, win, peak>>

\* The sign-in ended: the gateway holds nothing.
GatewayDrops ==
  /\ srvHas /\ srvHas' = FALSE
  /\ UNCHANGED <<srvAt, asks, replies, notice, win, peak>>

Reply(s, kind) ==
  replies' = replies \cup {[seq |-> s, kind |-> kind, at |-> srvAt]}

Answer(s) ==
  /\ s \in asks /\ asks' = asks \ {s}
  /\ IF srvHas
     THEN Reply(s, "read")
     ELSE \E kind \in {"refused", "failed"}: Reply(s, kind)
  /\ UNCHANGED <<srvHas, srvAt, notice, win, peak>>

Ask ==
  /\ win.seq < MaxSeq
  /\ asks' = asks \cup {win.seq + 1}
  /\ win' = [win EXCEPT !.seq = win.seq + 1, !.inflight = TRUE, !.again = FALSE,
             !.phase = IF win.has THEN "revalidating" ELSE "loading"]

\* One opening: sequence numbers carry on across openings, so an answer
\* from an earlier one is dropped the same way as an older answer here.
Open ==
  /\ win.seq = 0
  /\ win' = [Closed EXCEPT !.open = TRUE, !.phase = "loading", !.seq = win.seq + 1,
             !.inflight = TRUE]
  /\ asks' = asks \cup {win.seq + 1} /\ peak' = 0
  /\ UNCHANGED <<srvHas, srvAt, replies, notice>>

Close ==
  /\ win.open
  /\ win' = [Closed EXCEPT !.seq = win.seq] /\ notice' = FALSE /\ peak' = 0
  /\ UNCHANGED <<srvHas, srvAt, asks, replies>>

\* issue.githubChanged: ask now, or once the ask that is out is answered.
Notice ==
  /\ notice /\ win.open /\ notice' = FALSE
  /\ IF win.inflight
     THEN /\ win' = [win EXCEPT !.again = TRUE] /\ UNCHANGED asks
     ELSE Ask
  /\ UNCHANGED <<srvHas, srvAt, replies, peak>>

\* A poll, or the person pressing refresh: a new ask goes even while one
\* is out, and the earlier one's answer stops counting. The window polls
\* only with nothing out, which this covers.
Refresh ==
  /\ win.open /\ Ask
  /\ UNCHANGED <<srvHas, srvAt, replies, notice, peak>>

Again ==
  /\ win.open /\ win.again /\ ~win.inflight /\ Ask
  /\ UNCHANGED <<srvHas, srvAt, replies, notice, peak>>

Receive(r) ==
  /\ r \in replies /\ replies' = replies \ {r}
  /\ IF ~win.open \/ r.seq # win.seq
     THEN UNCHANGED <<win, peak>>
     ELSE CASE r.kind = "read" ->
                 IF win.has /\ r.at < win.at
                 THEN /\ win' = [win EXCEPT !.inflight = FALSE] /\ UNCHANGED peak
                 ELSE /\ win' = [win EXCEPT !.has = TRUE, !.at = r.at, !.inflight = FALSE,
                                 !.phase = "shown"]
                      /\ peak' = Max(peak, r.at)
            [] r.kind = "refused" ->
                 /\ win' = [win EXCEPT !.has = FALSE, !.at = 0, !.inflight = FALSE,
                            !.phase = "refused"]
                 /\ peak' = 0
            [] OTHER ->
                 /\ win' = [win EXCEPT !.inflight = FALSE,
                            !.phase = IF win.has THEN "shown" ELSE "failed"]
                 /\ UNCHANGED peak
  /\ UNCHANGED <<srvHas, srvAt, asks, notice>>

Next ==
  \/ GatewayReads \/ GatewayDrops \/ Open \/ Close \/ Notice \/ Refresh \/ Again
  \/ \E s \in asks: Answer(s)
  \/ \E r \in replies: Receive(r)

Spec == Init /\ [][Next]_vars

TypeOK == win.phase \in {"idle", "loading", "shown", "revalidating", "refused", "failed"}

RefusalHasNoData == win.phase = "refused" => ~win.has

ReadAtMonotone == win.has => win.at = peak

NoLostInvalidation ==
  (win.open /\ win.has /\ srvHas /\ win.at < srvAt) => (notice \/ win.inflight \/ win.again)
====
