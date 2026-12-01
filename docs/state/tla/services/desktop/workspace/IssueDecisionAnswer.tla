---- MODULE IssueDecisionAnswer ----
\* A question a thread asked on an issue is a decision its own conversation
\* owns. The issue page and the Needs you viewer are two places in one window
\* that answer it, and both go through the window's one answers holder, so
\* the model has one sender: the holder.
\* The gateway's chat list says what waits; the window's copy lags it and can
\* skip changes. An answer is the person's own message in the asking chat.
\* An auto-pick can answer first, and a pick that never reached the agent is
\* taken back, so the ask waits again.
\*
\* Row versions are kept only as the equalities the window can see: whether
\* its copy is the current row (fresh), and, while an auto-pick can still be
\* taken back, whether its copy is the row from just before the pick (onPre),
\* which a taken-back pick nobody wrote after puts back.
EXTENDS Naturals, FiniteSets

Asks == {1, 2}

VARIABLES asked, rec, autoUsed, wrote, fresh, onPre, listed,
          flights, held, reread, known, unsure, count, stale
vars == <<asked, rec, autoUsed, wrote, fresh, onPre, listed,
          flights, held, reread, known, unsure, count, stale>>

\* What a read of the chat's decisions says of an ask: an auto-picked one is
\* decided, as for the person.
Said(r) == IF r = "auto" THEN "decided" ELSE r
WaitingAsk == IF \E a \in Asks: rec[a] = "waiting"
              THEN CHOOSE a \in Asks: rec[a] = "waiting" ELSE 0
Shown(a) == listed = a /\ a \notin held
Busy == flights # {}
Pending == \E a \in Asks: rec[a] = "auto" /\ a = asked

Init ==
  /\ asked = 0 /\ rec = [a \in Asks |-> "none"] /\ autoUsed = FALSE
  /\ wrote = FALSE /\ fresh = TRUE /\ onPre = FALSE
  /\ listed = 0 /\ flights = {} /\ held = {} /\ reread = FALSE
  /\ known = [a \in Asks |-> "none"] /\ unsure = {}
  /\ count = [a \in Asks |-> 0] /\ stale = FALSE

\* The thread asks; a second ask replaces the first while it waits. The
\* question reaches the issue's timeline too, and its entry reads the chat's
\* decisions.
Ask ==
  /\ asked < 2 /\ (asked = 1 => rec[1] = "waiting") /\ asked' = asked + 1
  /\ rec' = [a \in Asks |-> IF a = asked + 1 THEN "waiting"
                            ELSE IF rec[a] = "waiting" THEN "replaced" ELSE rec[a]]
  /\ fresh' = FALSE /\ reread' = TRUE /\ onPre' = FALSE /\ wrote' = FALSE
  /\ UNCHANGED <<autoUsed, listed, flights, held, known, unsure, count, stale>>

\* Nobody answered in time: the recommended choice is sent for the person.
Auto ==
  /\ ~autoUsed /\ WaitingAsk # 0
  /\ rec' = [rec EXCEPT ![WaitingAsk] = "auto"] /\ autoUsed' = TRUE
  /\ onPre' = fresh /\ fresh' = FALSE /\ wrote' = FALSE
  /\ UNCHANGED <<asked, listed, flights, held, reread, known, unsure, count, stale>>

\* The pick never reached the agent: the ask waits again, unless something
\* was asked since. A message the window sent meanwhile answered nothing.
\* Untouched since the pick, the chat's list row is put back as it was;
\* after a message it is a new row.
TakeBack(a) ==
  /\ rec[a] = "auto" /\ a = asked
  /\ rec' = [rec EXCEPT ![a] = "waiting"] /\ count' = [count EXCEPT ![a] = 0]
  /\ fresh' = (~wrote /\ onPre) /\ onPre' = FALSE /\ wrote' = FALSE
  /\ UNCHANGED <<asked, autoUsed, listed, flights, held, reread, known, unsure, stale>>

\* The window's list catches up with the gateway, skipping any changes
\* between. A new list row has the chat's decisions read again, and an ask
\* the list stops showing is no longer held as answered.
Sync ==
  /\ (listed # WaitingAsk \/ ~fresh)
  /\ listed' = WaitingAsk /\ fresh' = TRUE /\ onPre' = FALSE
  /\ reread' = (reread \/ ~fresh)
  /\ held' = {a \in held: a = WaitingAsk}
  /\ UNCHANGED <<asked, rec, autoUsed, wrote, flights, known, unsure, count, stale>>

\* Either place sends the ask the window's list shows, through the one holder.
Send(a) ==
  /\ ~Busy /\ Shown(a) /\ a \notin unsure
  /\ flights' = flights \cup {[a |-> a, st |-> "going"]}
  /\ stale' = (stale \/ listed # a)
  /\ UNCHANGED <<asked, rec, autoUsed, wrote, fresh, onPre, listed, held, reread, known, unsure, count>>

\* The message reaches the gateway and answers the waiting ask, if any.
Arrive(x) ==
  /\ x.st = "going"
  /\ flights' = (flights \ {x}) \cup {[x EXCEPT !.st = "arrived"]}
  /\ rec' = IF WaitingAsk # 0 THEN [rec EXCEPT ![WaitingAsk] = "decided"] ELSE rec
  /\ count' = [count EXCEPT ![x.a] = IF count[x.a] = 0 THEN 1 ELSE 2]
  /\ fresh' = FALSE /\ wrote' = Pending /\ onPre' = (onPre /\ Pending)
  /\ UNCHANGED <<asked, autoUsed, listed, held, reread, known, unsure, stale>>

\* The reply comes back. Sent: while the list still shows the ask, the window
\* holds it as answered, and reads the chat's decisions again. Unknown: never
\* sent again, checked in its worst case, where the message arrived.
\* Refused: it never left.
Settle(x) ==
  /\ flights' = flights \ {x}
  /\ \/ /\ x.st = "arrived"
        /\ held' = (IF listed = x.a THEN held \cup {x.a} ELSE held)
        /\ reread' = TRUE /\ UNCHANGED unsure
     \/ /\ x.st = "arrived"
        /\ unsure' = unsure \cup {x.a} /\ UNCHANGED <<held, reread>>
     \/ /\ x.st = "going" /\ UNCHANGED <<held, reread, unsure>>
  /\ UNCHANGED <<asked, rec, autoUsed, wrote, fresh, onPre, listed, known, count, stale>>

\* The chat's decisions are read again. A read started after a reply says
\* what the owner holds after that message: an ask it says waits again (a
\* taken-back auto-pick) is let go, so the list shows it again.
Reread ==
  /\ reread /\ reread' = FALSE /\ known' = [a \in Asks |-> Said(rec[a])]
  /\ held' = {a \in held: rec[a] # "waiting"}
  /\ UNCHANGED <<asked, rec, autoUsed, wrote, fresh, onPre, listed, flights, unsure, count, stale>>

Next1 ==
  \/ Ask \/ Auto \/ Sync \/ Reread
  \/ \E a \in Asks: TakeBack(a)
  \/ \E a \in Asks: Send(a)
  \/ \E x \in flights: Arrive(x) \/ Settle(x)

\* Once an ask got two messages, or a send went stale, a rule is broken and
\* the model stops there.
Next ==
  /\ \A a \in Asks: count[a] <= 1
  /\ ~stale
  /\ Next1

\* What the issue's question entry shows: the window's answer while it holds
\* one, the list while it shows the ask, otherwise the owner's record.
View(a) ==
  IF a \in held THEN "decided"
  ELSE IF listed = a THEN "open"
  ELSE CASE known[a] = "decided" -> "decided"
         [] known[a] = "replaced" -> "replaced"
         [] known[a] = "waiting" -> "elsewhere"
         [] OTHER -> "none"
Truth(a) ==
  CASE rec[a] = "waiting" -> "open"
    [] Said(rec[a]) = "decided" -> "decided"
    [] rec[a] = "replaced" -> "replaced"
    [] OTHER -> "none"
CaughtUp == listed = WaitingAsk /\ fresh /\ flights = {} /\ ~reread

\* No ask gets two of the window's messages while it waits once.
AtMostOneAnswer == \A a \in Asks: count[a] <= 1
\* A send only goes for the ask the window's list shows waiting.
NoStaleAnswer == ~stale
\* Once the window has caught up, the entry says what the owner says.
TimelineIsAView == CaughtUp => \A a \in 1..asked: View(a) = Truth(a)

Spec == Init /\ [][Next]_vars
====
