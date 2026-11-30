---- MODULE IssuesCounts ----
\* The sidebar's issue counts. The gateway's owner-wide issue feed sends
\* issue.counts: every project the person may read with its open count, as a
\* whole list that replaces the last one. The feed sends a list after it
\* opens and again whenever a pass finds it different from the last list it
\* sent. A pass runs on every issue change and on a timer, which is how a
\* change of access reaches the list. The window keeps the list of its
\* current subscription only, keeps the last list while reconnecting, holds
\* a list that arrives before its subscription is answered and applies it with
\* the answer, and clears it when the feed is refused.
EXTENDS Naturals, Sequences

CONSTANTS Projects, MaxOpen, MaxChanges, MaxAccess, MaxDrops

Absent == MaxOpen + 1
\* No list: nothing sent yet, or nothing shown.
None == [p \in Projects |-> MaxOpen + 2]
Counts == [Projects -> 0..Absent]

VARIABLES open, allowed, accessMoved, changes, access, drops, refusals,
          sub, srvUp, told, dirty, chan,
          phase, mine, shown, held, leaked
vars == <<open, allowed, accessMoved, changes, access, drops, refusals,
          sub, srvUp, told, dirty, chan, phase, mine, shown, held, leaked>>

Truth == [p \in Projects |-> IF allowed[p] THEN open[p] ELSE Absent]

\* What one pass of the feed counts: open issues of the projects it may read.
Counted == [p \in Projects |-> IF allowed[p] THEN open[p] ELSE Absent]

Init ==
  /\ open = [p \in Projects |-> 0]
  /\ allowed = [p \in Projects |-> TRUE]
  /\ accessMoved = FALSE /\ changes = 0 /\ access = 0 /\ drops = 0
  /\ refusals = 0
  /\ sub = 1 /\ srvUp = TRUE /\ told = None /\ dirty = TRUE /\ chan = <<>>
  /\ phase = "Live" /\ mine = 1 /\ shown = None /\ held = None
  /\ leaked = FALSE

Change(p, n) ==
  /\ changes < MaxChanges /\ open[p] # n
  /\ open' = [open EXCEPT ![p] = n] /\ changes' = changes + 1
  /\ dirty' = TRUE
  /\ UNCHANGED <<allowed, accessMoved, access, drops, refusals, sub, srvUp,
                 told, chan, phase, mine, shown, held, leaked>>

\* A grant or a policy changes; nothing wakes the feed for it.
Access(p) ==
  /\ access < MaxAccess
  /\ allowed' = [allowed EXCEPT ![p] = ~allowed[p]] /\ access' = access + 1
  /\ accessMoved' = TRUE
  /\ UNCHANGED <<open, changes, drops, refusals, sub, srvUp, told, dirty,
                 chan, phase, mine, shown, held, leaked>>

\* The feed's timer: a pass even when no issue changed.
Tick ==
  /\ srvUp /\ accessMoved
  /\ dirty' = TRUE /\ accessMoved' = FALSE
  /\ UNCHANGED <<open, allowed, changes, access, drops, refusals, sub, srvUp,
                 told, chan, phase, mine, shown, held, leaked>>

Pass ==
  /\ srvUp /\ dirty
  /\ dirty' = FALSE
  /\ LET c == Counted IN
       IF c # told
       THEN /\ chan' = Append(chan, [s |-> sub, c |-> c])
            /\ told' = c
            /\ leaked' = (leaked \/ \E p \in Projects : c[p] # Absent /\ ~allowed[p])
       ELSE UNCHANGED <<chan, told, leaked>>
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, drops, refusals,
                 sub, srvUp, phase, mine, shown, held>>

\* The window applies a list only while its feed is live and only from the
\* subscription it holds. While its open is not answered yet it holds the
\* newest list of the subscription it is opening.
Receive ==
  /\ chan # <<>>
  /\ LET m == Head(chan) IN
       IF phase = "Live" /\ m.s = mine
       THEN shown' = m.c /\ UNCHANGED held
       ELSE IF phase = "Opening" /\ m.s = sub
       THEN held' = m.c /\ UNCHANGED shown
       ELSE UNCHANGED <<shown, held>>
  /\ chan' = Tail(chan)
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, drops, refusals,
                 sub, srvUp, told, dirty, phase, mine, leaked>>

\* The subscription ends and the window will open another. Frames already
\* written may still arrive.
Drop ==
  /\ phase = "Live" /\ drops < MaxDrops
  /\ phase' = "Down" /\ srvUp' = FALSE /\ drops' = drops + 1
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, refusals, sub,
                 told, dirty, chan, mine, shown, held, leaked>>

\* The gateway opens the new subscription and may send on it before the
\* window has its answer.
Resubscribe ==
  /\ phase = "Down"
  /\ sub' = sub + 1 /\ srvUp' = TRUE
  /\ told' = None /\ dirty' = TRUE /\ phase' = "Opening" /\ held' = None
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, drops, refusals,
                 chan, mine, shown, leaked>>

Answered ==
  /\ phase = "Opening"
  /\ mine' = sub /\ phase' = "Live" /\ held' = None
  /\ shown' = IF held # None THEN held ELSE shown
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, drops, refusals,
                 sub, srvUp, told, dirty, chan, leaked>>

Refuse ==
  /\ phase = "Live" /\ refusals < 1
  /\ phase' = "Ended" /\ srvUp' = FALSE /\ shown' = None
  /\ refusals' = 1
  /\ UNCHANGED <<open, allowed, accessMoved, changes, access, drops, sub,
                 told, dirty, chan, mine, held, leaked>>

Next ==
  \/ \E p \in Projects, n \in 0..MaxOpen : Change(p, n)
  \/ \E p \in Projects : Access(p)
  \/ Tick \/ Pass \/ Receive \/ Drop \/ Resubscribe \/ Answered \/ Refuse

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"Live", "Down", "Opening", "Ended"}
  /\ held \in Counts \cup {None}
  /\ shown \in Counts \cup {None}
  /\ told \in Counts \cup {None}

\* No list ever names a project the person could not read when it was sent.
NoLeak == ~leaked
\* A refused feed shows no counts.
EndedShowsNothing == phase = "Ended" => shown = None
\* With nothing on the way and nothing left to pass, the window shows the
\* store's open counts for exactly the projects the person may read.
Quiet ==
  phase = "Live" /\ srvUp /\ ~dirty /\ ~accessMoved /\ chan = <<>>
QuietAgrees == Quiet => shown = Truth
====
