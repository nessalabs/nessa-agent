---- MODULE DecisionSettlement ----
\* How an agent's ask to its owner ends, for one chat. Every writer goes
\* through decision.settle: a message the person types in the chat, an
\* answer from the decision page (the pill, which names the ask it answers),
\* auto-pick (once the ask is shown and its wait is over), and the decision
\* helper (which while screening may surface an ask, return it when the person
\* turned returning on, or answer it with an easy choice when they chose that).
\*
\* Normal asks start in screening (unshown) until the helper surfaces them,
\* returns them, or the 20-second gateway clock deadline surfaces them.
\* Access asks and rule questions (DirectAsks) are never screened and are
\* shown immediately. Chat shows the question at once and a typed chat reply
\* settles even while screening; late helper verdicts are dropped because the
\* ask is no longer screening. Neither the pill nor auto-pick acts on an
\* unshown ask. A spoken answer is held to the pill's rule by the same policy
\* and is not modelled apart from it.
\*
\* Settling is two steps under the chat's summary lock: bind (pending), then
\* confirm (decided or returned, log written) or take back (back to waiting
\* or screening). A confirmed decided/returned outcome owes the helper one
\* learn-<askId> turn (never on bind or take-back). Submitting it is
\* idempotent by that id, and it is closed only after it was accepted, so a
\* crash in between submits it again and still runs it once. Each ask's learn
\* turn is independent of the others', so it is followed for LearnAsks only.
EXTENDS Naturals, FiniteSets

CONSTANTS Asks, EasyAsks, DirectAsks, LearnAsks

VARIABLES st, shown, by, kind, lock, holder, newest, due, held, confirmed, learned, closed, bad
vars == <<st, shown, by, kind, lock, holder, newest, due, held, confirmed, learned, closed, bad>>

Ids == 1..Asks
Writers == {"chat", "pill", "auto", "helper"}
Kinds == {"decided", "returned"}
Live == {"screening", "waiting", "pending"}

SkipScreenDirect == TRUE
RequireShownForActor == TRUE
ScreenTimeoutEnabled == TRUE
LearnEnabled == TRUE
LearnOnlyConfirmedFlag == TRUE
SubmitIsIdempotent == TRUE
CloseOnlyAccepted == TRUE
HelperAnswersOnlyEasyChoice == TRUE
HelperSkipsDirect == TRUE
FollowUpNamesItsAsk == TRUE

TypeOK ==
  /\ st \in [Ids -> {"unasked", "screening", "waiting", "pending", "decided", "returned", "replaced", "withdrawn"}]
  /\ shown \subseteq Ids
  /\ by \in [Ids -> {"none", "chat", "pill", "auto", "helper"}]
  /\ kind \in [Ids -> {"none", "decided", "returned"}]
  /\ lock \in BOOLEAN
  /\ holder \in 0..Asks
  /\ newest \in 0..Asks
  /\ due \subseteq EasyAsks
  /\ held \subseteq EasyAsks
  /\ confirmed \in [Ids -> 0..2]
  /\ learned \in [Ids -> 0..2]
  /\ closed \subseteq Ids
  /\ bad \subseteq {"twoWriters", "costlyByHelper", "followUpSettled"}

Init ==
  /\ st = [a \in Ids |-> "unasked"]
  /\ shown = {}
  /\ by = [a \in Ids |-> "none"]
  /\ kind = [a \in Ids |-> "none"]
  /\ lock = FALSE
  /\ holder = 0
  /\ newest = 0
  /\ due = {}
  /\ held = {}
  /\ confirmed = [a \in Ids |-> 0]
  /\ learned = [a \in Ids |-> 0]
  /\ closed = {}
  /\ bad = {}

Allowed(w, a, k, easy) ==
  /\ a = newest
  /\ (k = "returned" => w \in {"pill", "helper"})
  /\ CASE w = "chat" ->
            st[a] \in {"screening", "waiting"} /\ k = "decided"
       [] w = "pill" ->
            /\ st[a] \in (IF RequireShownForActor THEN {"waiting"} ELSE {"screening", "waiting"})
            /\ (RequireShownForActor => a \in shown)
       [] w = "auto" ->
            /\ st[a] \in (IF RequireShownForActor THEN {"waiting"} ELSE {"screening", "waiting"})
            /\ (RequireShownForActor => a \in shown)
            /\ a \in EasyAsks /\ a \in due /\ a \notin held /\ k = "decided"
       [] w = "helper" ->
            /\ st[a] = "screening"
            /\ (HelperSkipsDirect => a \notin DirectAsks)
            /\ (k = "decided" /\ HelperAnswersOnlyEasyChoice => easy)

Ask ==
  /\ ~lock
  /\ newest < Asks
  /\ LET a == newest + 1
         startsShown == SkipScreenDirect /\ a \in DirectAsks
     IN
     /\ st' = [b \in Ids |-> IF b = a THEN (IF startsShown THEN "waiting" ELSE "screening")
                             ELSE IF st[b] \in Live THEN "replaced" ELSE st[b]]
     /\ shown' = IF startsShown THEN shown \cup {a} ELSE shown
     /\ newest' = a
  /\ UNCHANGED <<by, kind, lock, holder, due, held, confirmed, learned, closed, bad>>

ScreenSurface(a) ==
  /\ ~lock /\ st[a] = "screening"
  /\ st' = [st EXCEPT ![a] = "waiting"]
  /\ shown' = shown \cup {a}
  /\ UNCHANGED <<by, kind, lock, holder, newest, due, held, confirmed, learned, closed, bad>>

ScreenTimeout(a) ==
  /\ ScreenTimeoutEnabled
  /\ ~lock /\ st[a] = "screening"
  /\ st' = [st EXCEPT ![a] = "waiting"]
  /\ shown' = shown \cup {a}
  /\ UNCHANGED <<by, kind, lock, holder, newest, due, held, confirmed, learned, closed, bad>>

Pause(a) ==
  /\ ~lock /\ st[a] = "waiting" /\ a \in shown /\ a \in EasyAsks /\ a \notin held
  /\ held' = held \cup {a}
  /\ UNCHANGED <<st, shown, by, kind, lock, holder, newest, due, confirmed, learned, closed, bad>>

WaitOver(a) ==
  /\ st[a] = "waiting" /\ a \in shown /\ a \in EasyAsks /\ a \notin due
  /\ due' = due \cup {a}
  /\ UNCHANGED <<st, shown, by, kind, lock, holder, newest, held, confirmed, learned, closed, bad>>

Bind(w, a, k, easy) ==
  /\ ~lock
  /\ (easy => a \in EasyAsks)
  /\ Allowed(w, a, k, easy)
  /\ st' = [st EXCEPT ![a] = "pending"]
  /\ by' = [by EXCEPT ![a] = w]
  /\ kind' = [kind EXCEPT ![a] = k]
  /\ lock' = TRUE
  /\ holder' = a
  /\ bad' = bad \cup (IF \E b \in Ids : st[b] = "pending" THEN {"twoWriters"} ELSE {})
                 \cup (IF w = "helper" /\ k = "decided" /\ ~easy THEN {"costlyByHelper"} ELSE {})
  /\ UNCHANGED <<shown, newest, due, held, confirmed, learned, closed>>

Confirm ==
  /\ lock /\ st[holder] = "pending"
  /\ st' = [st EXCEPT ![holder] = kind[holder]]
  /\ confirmed' = [confirmed EXCEPT ![holder] = @ + 1]
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<shown, by, kind, newest, due, held, learned, closed, bad>>

TakeBack ==
  /\ lock /\ st[holder] = "pending"
  /\ st' = [st EXCEPT ![holder] = IF holder \in shown THEN "waiting" ELSE "screening"]
  /\ by' = [by EXCEPT ![holder] = "none"]
  /\ kind' = [kind EXCEPT ![holder] = "none"]
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<shown, newest, due, held, confirmed, learned, closed, bad>>

Restart ==
  /\ lock
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<st, shown, by, kind, newest, due, held, confirmed, learned, closed, bad>>

Recover(a, delivered) ==
  /\ ~lock /\ st[a] = "pending"
  /\ IF delivered
     THEN /\ st' = [st EXCEPT ![a] = kind[a]]
          /\ confirmed' = [confirmed EXCEPT ![a] = @ + 1]
          /\ UNCHANGED <<by, kind>>
     ELSE /\ st' = [st EXCEPT ![a] = IF a \in shown THEN "waiting" ELSE "screening"]
          /\ by' = [by EXCEPT ![a] = "none"]
          /\ kind' = [kind EXCEPT ![a] = "none"]
          /\ UNCHANGED confirmed
  /\ UNCHANGED <<shown, lock, holder, newest, due, held, learned, closed, bad>>

Withdraw(a) ==
  /\ ~lock /\ st[a] \in {"screening", "waiting"}
  /\ st' = [st EXCEPT ![a] = "withdrawn"]
  /\ UNCHANGED <<shown, by, kind, lock, holder, newest, due, held, confirmed, learned, closed, bad>>

Learn(a) ==
  /\ LearnEnabled /\ a \in LearnAsks
  /\ a \notin closed
  /\ IF LearnOnlyConfirmedFlag
     THEN st[a] \in {"decided", "returned"}
     ELSE st[a] \in {"pending", "decided", "returned"}
  /\ learned[a] < (IF SubmitIsIdempotent THEN 1 ELSE 2)
  /\ learned' = [learned EXCEPT ![a] = @ + 1]
  /\ UNCHANGED <<st, shown, by, kind, lock, holder, newest, due, held, confirmed, closed, bad>>

CloseLearn(a) ==
  /\ a \in LearnAsks /\ a \notin closed
  /\ st[a] \in {"decided", "returned"}
  /\ (CloseOnlyAccepted => learned[a] > 0)
  /\ closed' = closed \cup {a}
  /\ UNCHANGED <<st, shown, by, kind, lock, holder, newest, due, held, confirmed, learned, bad>>

FollowUp(a) ==
  /\ ~lock /\ st[a] = "decided"
  /\ IF FollowUpNamesItsAsk \/ newest = 0 \/ st[newest] \notin {"screening", "waiting"}
     THEN UNCHANGED <<st, by, kind, confirmed, bad>>
     ELSE /\ st' = [st EXCEPT ![newest] = "decided"]
          /\ by' = [by EXCEPT ![newest] = "chat"]
          /\ kind' = [kind EXCEPT ![newest] = "decided"]
          /\ confirmed' = [confirmed EXCEPT ![newest] = @ + 1]
          /\ bad' = bad \cup {"followUpSettled"}
  /\ UNCHANGED <<shown, lock, holder, newest, due, held, learned, closed>>

Next ==
  \/ Ask
  \/ \E a \in Ids : ScreenSurface(a) \/ ScreenTimeout(a) \/ WaitOver(a) \/ Withdraw(a) \/ Pause(a) \/ Learn(a) \/ CloseLearn(a) \/ FollowUp(a)
  \/ \E w \in Writers, a \in Ids, k \in Kinds, easy \in BOOLEAN : Bind(w, a, k, easy)
  \/ Confirm \/ TakeBack \/ Restart
  \/ \E a \in Ids, d \in BOOLEAN : Recover(a, d)

Fairness ==
  /\ \A a \in Ids : WF_vars(ScreenTimeout(a))
  /\ \A a \in Ids : WF_vars(Learn(a))
  /\ \A a \in Ids : WF_vars(CloseLearn(a))

Spec == Init /\ [][Next]_vars /\ Fairness

OneConfirmedOutcome == \A a \in Ids : confirmed[a] <= 1
OutcomeMatchesLog ==
  \A a \in Ids :
    /\ (st[a] \in {"decided", "returned"}) => confirmed[a] = 1
    /\ (st[a] \in {"replaced", "withdrawn", "screening", "waiting", "unasked"}) => confirmed[a] = 0
OneWriterAtATime == "twoWriters" \notin bad
OneLiveAsk == \A a \in Ids : st[a] \in Live => a = newest
AutoPickOnlyWhenAllowed ==
  \A a \in Ids : by[a] = "auto" => (a \in EasyAsks /\ a \in shown /\ a \in due /\ a \notin held)
ReturnedOnlyByPillOrHelper == \A a \in Ids : (kind[a] = "returned") => by[a] \in {"pill", "helper"}
HelperOnlyEasyChoices ==
  /\ "costlyByHelper" \notin bad
  /\ \A a \in Ids : by[a] = "helper" => a \notin DirectAsks
  /\ \A a \in Ids : (by[a] = "helper" /\ kind[a] = "decided") => (a \in EasyAsks /\ a \notin shown)
FollowUpsSettleOnlyTheirAsk ==
  "followUpSettled" \notin bad
LockNamesThePendingAsk == lock => (holder \in Ids /\ st[holder] = "pending")
AccessNeverScreened ==
  \A a \in DirectAsks : st[a] # "screening" /\ (st[a] # "unasked" => a \in shown)
NobodyActsOnAnUnshownAsk ==
  \A a \in Ids : (by[a] \in {"pill", "auto"}) => a \in shown
LearnsOnlyConfirmed ==
  \A a \in Ids : learned[a] > 0 => st[a] \in {"decided", "returned"}
LearnsOnce ==
  \A a \in Ids : learned[a] <= 1
ClosedMeansLearned ==
  \A a \in closed : learned[a] = 1
ScreeningCanFinish ==
  \A a \in Ids : st[a] = "screening" => ENABLED ScreenTimeout(a)
ConfirmedCanLearn ==
  \A a \in LearnAsks : (st[a] \in {"decided", "returned"} /\ learned[a] = 0) => ENABLED Learn(a)

NeverStuckScreening == \A a \in Ids : (st[a] = "screening") ~> (st[a] # "screening")
EveryDecisionLearned == \A a \in LearnAsks : (st[a] \in {"decided", "returned"}) ~> (learned[a] = 1 /\ a \in closed)
====
