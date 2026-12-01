---- MODULE NeedsYouViewer ----
\* The Needs you viewer steps through the decisions waiting on the person.
\* The gateway's chat list is the authority on what waits; the window holds a
\* copy that lags it. The viewer owns only which chat is in front, the
\* answers being sent and the asks it saw answered. An answer is the person's
\* own message in the asking chat; its outcome can land after the person
\* moved on, after the chat asked something new, or after the list changed.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxAsk
Chats == {"c1", "c2"}
None == "none"
Asks == 1..MaxAsk

VARIABLES next, waiting, listed, front, decided, unsure, flights, got, twice, stolen
vars == <<next, waiting, listed, front, decided, unsure, flights, got, twice, stolen>>

Shown(l, d, c) == l[c] # 0 /\ l[c] \notin d
AnyShown(l, d) == \E c \in Chats: Shown(l, d, c)
\* The chat in front stays while it is shown; otherwise another shown one.
Keep(l, d, f) ==
  IF f # None /\ Shown(l, d, f) THEN f
  ELSE IF AnyShown(l, d) THEN CHOOSE c \in Chats: Shown(l, d, c) ELSE None
\* After the one in front is answered, the next shown one takes its place.
Advance(l, d, f) ==
  IF \E c \in Chats: c # f /\ Shown(l, d, c)
  THEN CHOOSE c \in Chats: c # f /\ Shown(l, d, c)
  ELSE Keep(l, d, f)
Busy(c) == \E x \in flights: x.c = c

Init ==
  /\ next = 1 /\ waiting = [c \in Chats |-> 0] /\ listed = waiting
  /\ front = None /\ decided = {} /\ unsure = {} /\ flights = {}
  /\ got = {} /\ twice = FALSE /\ stolen = FALSE

\* An agent asks, or replaces what its chat asked. Asks go to the chats in a
\* fixed order (first, second, first again), which keeps the checked space
\* small and still has a question replaced while another chat waits.
Asker == IF next = 2 THEN "c2" ELSE "c1"
Ask ==
  /\ next <= MaxAsk
  /\ waiting' = [waiting EXCEPT ![Asker] = next] /\ next' = next + 1
  /\ UNCHANGED <<listed, front, decided, unsure, flights, got, twice, stolen>>

\* The ask leaves without this viewer: answered in the chat, auto-picked.
Leave(c) ==
  /\ waiting[c] # 0 /\ waiting' = [waiting EXCEPT ![c] = 0]
  /\ UNCHANGED <<next, listed, front, decided, unsure, flights, got, twice, stolen>>

\* The window's list catches up with the gateway.
Sync ==
  /\ listed # waiting
  /\ listed' = waiting
  /\ front' = Keep(listed', decided, front)
  /\ UNCHANGED <<next, waiting, decided, unsure, flights, got, twice, stolen>>

\* The person steps to another shown chat (J, K).
Step(c) ==
  /\ Shown(listed, decided, c) /\ front # c /\ front' = c
  /\ UNCHANGED <<next, waiting, listed, decided, unsure, flights, got, twice, stolen>>

\* The person closes the viewer and opens it again on a shown chat. What was
\* answered, is going or is unsure stays with the window, not the view.
Reopen(c) ==
  /\ Shown(listed, decided, c) /\ front' = c
  /\ UNCHANGED <<decided, unsure, flights, next, waiting, listed, got, twice, stolen>>

\* Send: the ask the list shows for the chat in front, when nothing is
\* already going to that chat.
Send ==
  /\ front # None /\ Shown(listed, decided, front) /\ ~Busy(front)
  /\ listed[front] \notin unsure
  /\ flights' = flights \cup {[c |-> front, a |-> listed[front]]}
  /\ UNCHANGED <<next, waiting, listed, front, decided, unsure, got, twice, stolen>>

\* The outcome comes back to the viewer. Sent: the message reached the chat,
\* and it is decided here at once. Refused: it never left, so the chat is
\* free for another send. Unknown: it may have reached the chat, so the
\* viewer never sends that ask again; the worst case is that it did. A message that reaches the
\* chat while it still asks that ask answers it. The viewer moves on only
\* after a sent answer, and only if the person is still on that ask; after
\* any other outcome it stays, so the person sees why.
Land(x) ==
  /\ twice' = (twice \/ x.a \in got) /\ got' = got \cup {x.a}
  /\ waiting' = IF waiting[x.c] = x.a THEN [waiting EXCEPT ![x.c] = 0] ELSE waiting
Settle(x) ==
  /\ \/ /\ Land(x) /\ decided' = decided \cup {x.a} /\ UNCHANGED unsure
     \/ /\ Land(x) /\ unsure' = unsure \cup {x.a} /\ UNCHANGED decided
     \/ UNCHANGED <<decided, unsure, got, twice, waiting>>
  /\ flights' = flights \ {x}
  /\ LET onIt == x.a \in decided' /\ front # None /\ listed[front] = x.a
     IN /\ front' = IF onIt THEN Advance(listed, decided', front)
                    ELSE Keep(listed, decided', front)
        /\ stolen' = (stolen \/ (~onIt /\ front' # front /\ front # None
                                   /\ Shown(listed, decided', front)))
  /\ UNCHANGED <<next, listed>>

\* Once an ask got two answers a rule is broken, and the model stops there.
Next ==
  /\ ~twice
  /\ \/ \E c \in Chats: Leave(c) \/ Step(c) \/ Reopen(c)
     \/ Ask \/ Sync \/ Send
     \/ \E x \in flights: Settle(x)

\* Something is in front exactly when something waits, and it is shown.
FrontShown ==
  /\ AnyShown(listed, decided) => (front # None /\ Shown(listed, decided, front))
  /\ ~AnyShown(listed, decided) => front = None
\* One answer at a time to a chat.
OneFlightPerChat == \A x, y \in flights: x.c = y.c => x = y
\* No ask gets the person's answer twice from this viewer.
AnsweredOnce == ~twice
\* An outcome never moves the person off a decision they moved to.
NoStaleMove == ~stolen

Spec == Init /\ [][Next]_vars
====
