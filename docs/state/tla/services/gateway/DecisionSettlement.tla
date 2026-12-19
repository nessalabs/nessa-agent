---- MODULE DecisionSettlement ----
\* How an agent's ask to its owner ends, for one chat. Every writer goes
\* through decision.settle: a message the person types in the chat, an
\* answer from the decision page (the pill, which names the ask it answers),
\* a spoken answer from a voice call, and auto-pick, which answers with
\* the recommended choice once its wait is over. An answer either decides
\* the ask or, from the pill's Rethink, sends it back to the agent with the
\* person's reason (returned). Settling is two steps under the chat's summary lock: the
\* answer is bound (the ask is pending), then the send to the agent is
\* confirmed (the ask is decided or returned and the decision log row is written) or
\* refused before the agent took it (the ask waits again). The lock is
\* held from the policy check to that result, so no second writer can bind
\* meanwhile. A restart drops the lock with an answer in flight; the next
\* writer, or a repair, reads the saved turn and settles it as delivered
\* or not. A newer ask replaces the waiting one, and losing access to the
\* chat withdraws it; both are one step under the same lock.
\*
\* Not modelled: the agent's turn queue (a confirmed answer is a message
\* the agent will read), screening by a decision helper and the voice
\* session across the queue (later phases), and the window's hold before a
\* send (DecisionAnswerHold).
EXTENDS Naturals, FiniteSets

CONSTANTS Asks, EasyAsks

VARIABLES st, by, kind, lock, holder, newest, due, held, confirmed, bad
vars == <<st, by, kind, lock, holder, newest, due, held, confirmed, bad>>

Ids == 1..Asks
Writers == {"chat", "pill", "voice", "auto"}
Kinds == {"decided", "returned"}
Final == {"decided", "returned", "replaced", "withdrawn"}
Live == {"waiting", "pending"}

Init ==
  /\ st = [a \in Ids |-> "unasked"]
  /\ by = [a \in Ids |-> "none"]
  /\ kind = [a \in Ids |-> "none"]
  /\ lock = FALSE
  /\ holder = 0
  /\ newest = 0
  /\ due = {}
  /\ held = {}
  /\ confirmed = [a \in Ids |-> 0]
  /\ bad = {}

\* The one Cedar action, decision.settle, asked with the writer and the ask
\* as the summary holds them now. A person answers the ask that waits; the
\* pill also names it; auto-pick only an ask whose recommended choice is
\* easy to undo, that is not paused, and whose wait, counted from when it
\* was shown, is over. Only the pill sends an ask back: auto-pick, a chat
\* message and a voice call only decide.
Allowed(w, a, k) ==
  /\ st[a] = "waiting"
  /\ a = newest
  /\ (k = "returned" => w = "pill")
  /\ CASE w = "auto" -> a \in EasyAsks /\ a \in due /\ a \notin held
       [] OTHER -> TRUE

\* The agent asks the next question. Written under the summary lock; a
\* question still live is replaced by it. Asking again shows the agent is
\* at work, so an answer whose fate a restart left unknown can no longer
\* reach it twice.
Ask ==
  /\ ~lock
  /\ newest < Asks
  /\ LET a == newest + 1 IN
     /\ st' = [b \in Ids |-> IF b = a THEN "waiting"
                             ELSE IF st[b] \in Live THEN "replaced" ELSE st[b]]
     /\ newest' = a
  /\ UNCHANGED <<by, kind, lock, holder, due, confirmed, bad, held>>

\* The person pauses auto-pick on the waiting ask, under the summary lock.
\* Letting it go on again is not modelled: it only allows what an unpaused
\* ask already allows.
Pause(a) ==
  /\ ~lock /\ st[a] = "waiting" /\ a \in EasyAsks /\ a \notin held
  /\ held' = held \cup {a}
  /\ UNCHANGED <<st, by, kind, lock, holder, newest, due, confirmed, bad>>

\* Time passes: the wait of a shown ask is over.
WaitOver(a) ==
  /\ st[a] = "waiting" /\ a \notin due
  /\ due' = due \cup {a}
  /\ UNCHANGED <<st, by, kind, lock, holder, newest, confirmed, bad, held>>

\* settle: check and bind in one step, under the lock.
Bind(w, a, k) ==
  /\ ~lock
  /\ Allowed(w, a, k)
  /\ st' = [st EXCEPT ![a] = "pending"]
  /\ by' = [by EXCEPT ![a] = w]
  /\ kind' = [kind EXCEPT ![a] = k]
  /\ lock' = TRUE
  /\ holder' = a
  /\ bad' = bad \cup (IF \E b \in Ids : st[b] = "pending" THEN {"twoWriters"} ELSE {})
  /\ UNCHANGED <<newest, due, confirmed, held>>

\* The agent has the answer: the outcome it was bound as is confirmed and
\* logged.
Confirm ==
  /\ lock /\ st[holder] = "pending"
  /\ st' = [st EXCEPT ![holder] = kind[holder]]
  /\ confirmed' = [confirmed EXCEPT ![holder] = @ + 1]
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<by, kind, newest, due, bad, held>>

\* Refused before the agent took it: the answer is left undelivered.
TakeBack ==
  /\ lock /\ st[holder] = "pending"
  /\ st' = [st EXCEPT ![holder] = "waiting"]
  /\ by' = [by EXCEPT ![holder] = "none"]
  /\ kind' = [kind EXCEPT ![holder] = "none"]
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<newest, due, confirmed, bad, held>>

\* The gateway restarts with an answer in flight: the lock is gone, the
\* binding stays, and whether the agent got it is in the saved turn.
Restart ==
  /\ lock
  /\ lock' = FALSE /\ holder' = 0
  /\ UNCHANGED <<st, by, kind, newest, due, confirmed, bad, held>>

\* The next writer or a repair reads the saved turn, under the lock.
Recover(a, delivered) ==
  /\ ~lock /\ st[a] = "pending"
  /\ IF delivered
     THEN /\ st' = [st EXCEPT ![a] = kind[a]]
          /\ confirmed' = [confirmed EXCEPT ![a] = @ + 1]
          /\ UNCHANGED <<by, kind>>
     ELSE /\ st' = [st EXCEPT ![a] = "waiting"]
          /\ by' = [by EXCEPT ![a] = "none"]
          /\ kind' = [kind EXCEPT ![a] = "none"]
          /\ UNCHANGED confirmed
  /\ UNCHANGED <<lock, holder, newest, due, bad, held>>

\* The person it was asked of can no longer use the chat.
Withdraw(a) ==
  /\ ~lock /\ st[a] = "waiting"
  /\ st' = [st EXCEPT ![a] = "withdrawn"]
  /\ UNCHANGED <<by, kind, lock, holder, newest, due, confirmed, bad, held>>

Next ==
  \/ Ask
  \/ \E a \in Ids : WaitOver(a) \/ Withdraw(a) \/ Pause(a)
  \/ \E w \in Writers, a \in Ids, k \in Kinds : Bind(w, a, k)
  \/ Confirm \/ TakeBack \/ Restart
  \/ \E a \in Ids, d \in BOOLEAN : Recover(a, d)

Spec == Init /\ [][Next]_vars

\* Each ask has at most one confirmed outcome.
OneConfirmedOutcome == \A a \in Ids : confirmed[a] <= 1
\* A decided ask was confirmed exactly once; a replaced or withdrawn one never.
OutcomeMatchesLog ==
  \A a \in Ids :
    /\ (st[a] \in {"decided", "returned"}) => confirmed[a] = 1
    /\ (st[a] \in {"replaced", "withdrawn", "waiting", "unasked"}) => confirmed[a] = 0
\* Never two answers bound at once.
OneWriterAtATime == "twoWriters" \notin bad
\* At most one ask is live, and it is the newest.
OneLiveAsk == \A a \in Ids : st[a] \in Live => a = newest
\* Auto-pick only settles an easy recommended choice whose wait is over and
\* that the person has not paused.
AutoPickOnlyWhenAllowed ==
  \A a \in Ids : by[a] = "auto" => (a \in EasyAsks /\ a \in due /\ a \notin held)
\* Only the person's Rethink on the pill sends an ask back.
ReturnedOnlyByThePill == \A a \in Ids : (kind[a] = "returned") => by[a] = "pill"
\* A held lock belongs to the one pending ask.
LockNamesThePendingAsk == lock => (holder \in Ids /\ st[holder] = "pending")
====
