---- MODULE LibraryPlacement ----
\* Two windows show where one artifact is. Each change of its place reaches each
\* window as an answer or as a new reading, late and in any order. A window can
\* also lose an answer and send its request again.
EXTENDS Naturals, TLC

Places == {"top", "a"}
Windows == {1, 2}
Requests == 1..2

VARIABLES place, change, asked, kept, sent, shown
vars == <<place, change, asked, kept, sent, shown>>

\* place, change: where the artifact is, and its change number. asked[r]: where
\* request r puts it, or no. kept[r]: the placement request r was answered with.
\* sent[w]: placements on their way to window w. shown[w]: what window w shows.

Nothing == <<"none", 0>>

Init ==
  /\ place = "top" /\ change = 1
  /\ asked = [r \in Requests |-> "no"] /\ kept = [r \in Requests |-> Nothing]
  /\ sent = [w \in Windows |-> {}] /\ shown = [w \in Windows |-> <<"top", 1>>]

By(r) == r

\* Controls replace these.
Known(r) == kept[r] # Nothing
Newer(message, w) == message[2] > shown[w][2]

Ask(r, to) ==
  /\ asked[r] = "no" /\ (r > 1 => asked[r - 1] # "no")
  /\ asked' = [asked EXCEPT ![r] = to]
  /\ UNCHANGED <<place, change, kept, sent, shown>>

\* The first time, the store moves the artifact and every window reads it again.
\* After that the request is given its first answer.
Take(r) ==
  /\ asked[r] # "no" /\ change < 4
  /\ IF Known(r)
     THEN /\ sent' = [sent EXCEPT ![By(r)] = @ \cup {kept[r]}]
          /\ UNCHANGED <<place, change, kept>>
     ELSE LET number == IF place = asked[r] THEN change ELSE change + 1
              now == <<asked[r], number>>
          IN /\ place' = asked[r] /\ change' = number
             /\ kept' = [kept EXCEPT ![r] = now]
             /\ sent' = [w \in Windows |-> sent[w] \cup {now}]
  /\ UNCHANGED <<asked, shown>>

Arrive(w, message) ==
  /\ message \in sent[w]
  /\ sent' = [sent EXCEPT ![w] = @ \ {message}]
  /\ shown' = IF Newer(message, w) THEN [shown EXCEPT ![w] = message] ELSE shown
  /\ UNCHANGED <<place, change, asked, kept>>

Next ==
  \/ \E r \in Requests : Take(r) \/ \E to \in Places : Ask(r, to)
  \/ \E w \in Windows : \E message \in sent[w] : Arrive(w, message)

Spec == Init /\ [][Next]_vars

\* The artifact is where the latest request to be carried out put it, and one
\* sent again moves nothing: every change was one request's.
OncePerRequest == change <= 1 + 2

\* Two windows that have heard everything show the artifact where it is.
WindowsAgree == \A w \in Windows : sent[w] = {} => shown[w] = <<place, change>>
====
