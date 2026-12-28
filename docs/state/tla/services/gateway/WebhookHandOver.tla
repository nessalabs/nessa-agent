---- MODULE WebhookHandOver ----
\* How a computer takes webhooks out of its inbox at Nessa Cloud. It opens each
\* one and starts a turn or sets it aside, saves how far it is, and only then
\* confirms. It can stop between any two steps. A confirmation can arrive late,
\* old webhooks are given up on, and signing out and in again gives the
\* computer a new inbox whose orders begin at 1 again.
EXTENDS Naturals

CONSTANTS MaxOrder

SaveBeforeConfirming == TRUE
HandleBeforeSaving == TRUE
OneTurnForOneWebhook == TRUE
StartAgainInANewInbox == TRUE
ConfirmationsNameTheirInbox == TRUE
TellWhatWasGivenUp == TRUE

VARIABLES
  inbox,    \* the inbox the computer has at the service. The next is a new one
  waiting,  \* orders that wait there
  last,     \* the newest order it gave
  lost,     \* the newest order it gave up on because it was too old
  place,    \* what the computer saved: its inbox and how far it is
  hand,     \* the answer the computer works on, gone after a stop
  begun,    \* the webhook of it that was handled and isn't saved yet, or 0
  handled,  \* how often each webhook began a turn or was set aside
  told,     \* webhooks the person was told are missing
  confirm   \* a confirmation on its way
vars == <<inbox, waiting, last, lost, place, hand, begun, handled, told, confirm>>

Inboxes == 1..2
Orders == 1..MaxOrder
Webhooks == Inboxes \X Orders
Nothing == [inbox |-> 0, webhooks |-> {}, lost |-> 0]
NoConfirm == [inbox |-> 0, through |-> 0]
Smallest(set) == CHOOSE one \in set : \A other \in set : one <= other

TypeOK ==
  /\ inbox \in Inboxes
  /\ waiting \subseteq Orders
  /\ last \in 0..MaxOrder
  /\ lost \in 0..MaxOrder
  /\ place \in [inbox : 0..2, after : 0..MaxOrder]
  /\ hand \in [inbox : 0..2, webhooks : SUBSET Orders, lost : 0..MaxOrder]
  /\ begun \in 0..MaxOrder
  /\ handled \in [Webhooks -> 0..2]
  /\ told \subseteq Webhooks
  /\ confirm \in [inbox : 0..2, through : 0..MaxOrder]

Init ==
  /\ inbox = 1
  /\ waiting = {}
  /\ last = 0
  /\ lost = 0
  /\ place = [inbox |-> 0, after |-> 0]
  /\ hand = Nothing
  /\ begun = 0
  /\ handled = [webhook \in Webhooks |-> 0]
  /\ told = {}
  /\ confirm = NoConfirm

Arrives ==
  /\ last < (IF inbox = 1 THEN MaxOrder ELSE 1)
  /\ last' = last + 1
  /\ waiting' = waiting \cup {last + 1}
  /\ UNCHANGED <<inbox, lost, place, hand, begun, handled, told, confirm>>

GetsTooOld ==
  /\ waiting # {}
  /\ lost' = Smallest(waiting)
  /\ waiting' = waiting \ {Smallest(waiting)}
  /\ UNCHANGED <<inbox, last, place, hand, begun, handled, told, confirm>>

SignsInAgain ==
  /\ inbox = 1
  /\ inbox' = 2
  /\ waiting' = {}
  /\ last' = 0
  /\ lost' = 0
  /\ UNCHANGED <<place, hand, begun, handled, told, confirm>>

Answer ==
  [inbox |-> inbox, webhooks |-> {order \in waiting : order > place.after}, lost |-> lost]

\* An answer that names another inbox only makes the computer ask that one from
\* its beginning.
Takes ==
  /\ hand = Nothing
  /\ IF inbox = place.inbox
     THEN /\ hand' = Answer
          /\ \/ Answer.webhooks # {}
             \/ lost > place.after
          /\ UNCHANGED place
     ELSE /\ place' = [inbox |-> inbox,
                       after |-> IF StartAgainInANewInbox THEN 0 ELSE place.after]
          /\ UNCHANGED hand
  /\ UNCHANGED <<inbox, waiting, last, lost, begun, handled, told, confirm>>

Works == hand # Nothing

\* What is left of an answer. When nothing is, the computer asks again.
Rest(webhooks) == IF webhooks = {} THEN Nothing ELSE [hand EXCEPT !.webhooks = webhooks]

HearsWhatWasGivenUp ==
  /\ Works
  /\ hand.lost > place.after
  /\ place' = [place EXCEPT !.after = hand.lost]
  /\ told' = IF TellWhatWasGivenUp
             THEN told \cup {<<place.inbox, order>> : order \in (place.after + 1)..hand.lost}
             ELSE told
  /\ hand' = Rest(hand.webhooks)
  /\ UNCHANGED <<inbox, waiting, last, lost, begun, handled, confirm>>

\* One step here. WebhookTurn.tla follows how the same webhook again finds the
\* turn it started.
Handles ==
  /\ Works
  /\ hand.lost <= place.after
  /\ begun = 0
  /\ hand.webhooks # {}
  /\ LET order == Smallest(hand.webhooks)
         webhook == <<place.inbox, order>>
     IN /\ begun' = order
        /\ handled' = IF (handled[webhook] = 1 /\ OneTurnForOneWebhook) \/ handled[webhook] = 2
                      THEN handled
                      ELSE [handled EXCEPT ![webhook] = @ + 1]
  /\ UNCHANGED <<inbox, waiting, last, lost, place, hand, told, confirm>>

Saves ==
  /\ Works
  /\ hand.lost <= place.after
  /\ hand.webhooks # {}
  /\ LET order == Smallest(hand.webhooks)
     IN /\ HandleBeforeSaving => begun = order
        /\ place' = [place EXCEPT !.after = order]
        /\ hand' = Rest(hand.webhooks \ {order})
  /\ begun' = 0
  /\ UNCHANGED <<inbox, waiting, last, lost, handled, told, confirm>>

\* The computer also confirms its place when it starts, since the last
\* confirmation may never have left. A new one can go out while the one before
\* it is lost.
Confirms ==
  /\ place.inbox # 0
  /\ LET through == IF ~SaveBeforeConfirming /\ Works /\ hand.webhooks # {}
                    THEN Smallest(hand.webhooks)
                    ELSE place.after
     IN /\ through > 0
        /\ confirm' = [inbox |-> place.inbox, through |-> through]
  /\ UNCHANGED <<inbox, waiting, last, lost, place, hand, begun, handled, told>>

ConfirmationArrives ==
  /\ confirm # NoConfirm
  /\ confirm' = NoConfirm
  /\ waiting' = IF confirm.inbox = inbox \/ ~ConfirmationsNameTheirInbox
                THEN {order \in waiting : order > confirm.through}
                ELSE waiting
  /\ UNCHANGED <<inbox, last, lost, place, hand, begun, handled, told>>

Stops ==
  /\ hand # Nothing
  /\ hand' = Nothing
  /\ begun' = 0
  /\ UNCHANGED <<inbox, waiting, last, lost, place, handled, told, confirm>>

\* Must be reachable: a probe expects each to break.
NeverAllDoneInTheNewInbox == ~(inbox = 2 /\ last = 1 /\ waiting = {} /\ lost = 0)
NeverTold == told = {}

\* A webhook the service kept still waits, was dealt with, or was given up on.
NothingGoesMissing ==
  \A order \in 1..last :
    \/ order \in waiting
    \/ order <= lost
    \/ handled[<<inbox, order>>] > 0

\* What the computer passed, it dealt with, or it told the person it is missing.
ThePlaceIsTrue ==
  \A order \in 1..place.after :
    \/ handled[<<place.inbox, order>>] > 0
    \/ <<place.inbox, order>> \in told

\* One webhook starts one turn, however often it is handed over.
OneTurnEach == \A webhook \in Webhooks : handled[webhook] <= 1

\* A step that already broke a rule isn't followed further, which keeps the
\* controls small. It never holds back a computer that keeps the rules.
Next ==
  /\ NothingGoesMissing
  /\ ThePlaceIsTrue
  /\ \A webhook \in Webhooks : handled[webhook] <= 1
  /\ \/ Arrives
     \/ GetsTooOld
     \/ SignsInAgain
     \/ Takes
     \/ HearsWhatWasGivenUp
     \/ Handles
     \/ Saves
     \/ Confirms
     \/ ConfirmationArrives
     \/ Stops

Spec == Init /\ [][Next]_vars
====
